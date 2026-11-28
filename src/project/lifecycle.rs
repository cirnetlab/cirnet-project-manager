use super::EngineeringProject;
use crate::{
    ArtifactReference, Command, CommandOutcome, ContentRevision, Error, PreparedCommand, Result,
    RevisionRecord, RevisionRef, command,
    format::{
        CodecRegistry, DocumentCapabilities, Limits, Manifest,
        package::{
            self, Compression, PackageDestinationState, PackageProgress, PackagePublishError,
            VerifiedPackage,
        },
        storage::{Project, Snapshot},
        transaction::{
            ChangeSet, PublicationStatus, RecoveryReport, RecoveryState, ValidatedReadSet,
        },
    },
};
use std::{
    collections::VecDeque,
    fs::File,
    io::{Read, Seek, SeekFrom},
    ops::ControlFlow,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);
const HISTORY_LIMIT: usize = 256;

type Cancel = ControlFlow<()>;

/// An opened working project. Only Format Core owns persisted manifest and resource bytes.
pub struct ProjectSession {
    storage: Project,
    revision: RevisionRef,
    history: VecDeque<RevisionRecord>,
}

impl ProjectSession {
    pub fn create(path: impl AsRef<Path>, manifest: Manifest, limits: Limits) -> Result<Self> {
        Ok(Self::from_storage(Project::create(path, manifest, limits)?))
    }

    pub fn open(path: impl AsRef<Path>, limits: Limits) -> Result<Self> {
        Ok(Self::from_storage(Project::open(path, limits)?))
    }

    fn from_storage(storage: Project) -> Self {
        let revision = RevisionRef::new(
            &storage.manifest().project_id,
            NEXT_SESSION.fetch_add(1, Ordering::Relaxed),
        );
        let history = VecDeque::from([RevisionRecord::new(
            revision.clone(),
            storage.revision().clone(),
        )]);
        Self {
            storage,
            revision,
            history,
        }
    }

    pub fn root(&self) -> &Path {
        self.storage.root()
    }
    pub fn manifest(&self) -> &Manifest {
        self.storage.manifest()
    }
    pub fn limits(&self) -> &Limits {
        self.storage.limits()
    }
    pub fn content_revision(&self) -> &ContentRevision {
        self.storage.revision()
    }
    pub fn revision(&self) -> &RevisionRef {
        &self.revision
    }

    /// Returns at most the latest 256 local history records. Reopening starts a new session.
    pub fn history(&self) -> impl DoubleEndedIterator<Item = &RevisionRecord> {
        self.history.iter()
    }

    /// Release the open session and return its final local semantic revision.
    pub fn close(self) -> RevisionRef {
        self.revision
    }

    pub fn view(&self) -> Result<EngineeringProject<'_>> {
        Ok(EngineeringProject::new(self.manifest(), self.limits())?)
    }

    pub fn read_document(&self, id: &str) -> Result<Snapshot> {
        Ok(self.storage.read_document(id)?)
    }

    /// Inspect an authored document on demand with the supplied owner registry.
    /// An asset, or a future CAD container, never receives editing capabilities here.
    pub fn inspect_document(
        &self,
        id: &str,
        registry: &CodecRegistry,
    ) -> Result<DocumentCapabilities> {
        let entry = self
            .manifest()
            .documents
            .iter()
            .find(|entry| entry.id == id)
            .ok_or_else(|| Error::NotDocument(id.into()))?;
        if entry
            .path
            .extension()
            .is_some_and(|extension| extension.eq_ignore_ascii_case("circad"))
        {
            return Err(Error::UnsupportedRepresentation(id.into()));
        }
        let snapshot = self.storage.read_document(id)?;
        Ok(registry
            .inspect(entry, &snapshot.bytes, self.limits())?
            .capabilities)
    }

    pub fn open_asset(&self, id: &str) -> Result<File> {
        Ok(self.storage.open_asset(id)?)
    }

    pub fn read_set(&self, ids: &[&str]) -> Result<ValidatedReadSet> {
        Ok(self.storage.read_set(ids)?)
    }

    pub fn validate_read_set(&self, set: &ValidatedReadSet) -> Result<()> {
        Ok(self.storage.validate_read_set(set)?)
    }

    /// An artifact reference observes an exact byte token and this session's current revision.
    pub fn artifact_reference(&self, id: &str) -> Result<ArtifactReference> {
        let set = self.read_set(&[id])?;
        let content = set
            .resource_revision(id)
            .ok_or_else(|| crate::format::Error::Missing(id.into()))?;
        Ok(ArtifactReference::new(
            self.revision.clone(),
            id,
            content.clone(),
        ))
    }

    pub fn prepare<'a>(
        &self,
        command: Command<'a>,
        basis: &ValidatedReadSet,
    ) -> Result<PreparedCommand<'a>> {
        command::prepare(self, command, basis)
    }

    pub fn execute(
        &mut self,
        command: PreparedCommand<'_>,
        registry: &CodecRegistry,
    ) -> Result<CommandOutcome> {
        if command.session != self.revision.session() {
            return Err(Error::WrongSession);
        }
        self.apply_changes(command.changes, registry)
    }

    /// Execute an externally prepared Format Core batch without bypassing its write policy.
    pub fn apply_changes<R: Read>(
        &mut self,
        changes: ChangeSet<R>,
        registry: &CodecRegistry,
    ) -> Result<CommandOutcome> {
        let next = self.revision.next()?;
        let storage = self.storage.apply_with_outcome(changes, registry)?;
        if storage.publication == PublicationStatus::Published {
            self.revision = next;
            if self.history.len() == HISTORY_LIMIT {
                self.history.pop_front();
            }
            self.history.push_back(RevisionRecord::new(
                self.revision.clone(),
                storage.manifest_revision.clone(),
            ));
        }
        Ok(CommandOutcome {
            revision: self.revision.clone(),
            storage,
        })
    }

    pub fn inspect_recovery(&self) -> Result<RecoveryState> {
        Ok(self.storage.inspect_recovery()?)
    }

    pub fn recover(&self) -> Result<RecoveryReport> {
        Ok(self.storage.recover()?)
    }

    pub fn export_package(&self, path: impl AsRef<Path>, compression: Compression) -> Result<()> {
        Ok(package::export_file(path, &self.storage, compression)?)
    }

    pub fn inspect_package(reader: impl Read + Seek, limits: Limits) -> Result<Manifest> {
        Ok(package::inspect(reader, limits)?)
    }

    pub fn verify_package(reader: impl Read + Seek, limits: Limits) -> Result<Manifest> {
        Ok(package::verify_only(reader, limits)?)
    }

    pub fn verify_import(
        reader: impl Read + Seek,
        scratch_parent: impl AsRef<Path>,
        limits: Limits,
    ) -> Result<PreparedImport> {
        Ok(PreparedImport {
            package: package::verify(reader, scratch_parent, limits)?,
        })
    }

    pub fn inspect_import_destination(
        destination: impl AsRef<Path>,
    ) -> Result<PackageDestinationState> {
        Ok(package::inspect_package_destination(destination)?)
    }

    /// Copy the selected working snapshot into a new directory, using Format Core's
    /// verified package pipeline and its canonical imported manifest filename.
    pub fn save_as(
        &self,
        destination: impl AsRef<Path>,
        scratch_parent: impl AsRef<Path>,
    ) -> Result<ImportedProject> {
        let scratch_parent = scratch_parent.as_ref();
        let file = tempfile::tempfile_in(scratch_parent).map_err(|source| Error::Io {
            operation: "create private Save As scratch",
            source,
        })?;
        let mut archive = package::export(file, &self.storage, Compression::Stored)?;
        archive
            .seek(SeekFrom::Start(0))
            .map_err(|source| Error::Io {
                operation: "rewind Save As package",
                source,
            })?;
        let mut import = Self::verify_import(archive, scratch_parent, *self.limits())?;
        Ok(import.publish(destination, |_| ControlFlow::Continue(()))?)
    }
}

/// Verified package scratch content. A clean cancellation permits another publish attempt.
pub struct PreparedImport {
    package: VerifiedPackage,
}

pub struct ImportedProject {
    pub session: ProjectSession,
    pub warning: Option<crate::format::Error>,
}

impl PreparedImport {
    pub fn manifest(&self) -> &Manifest {
        self.package.manifest()
    }

    pub fn publish(
        &mut self,
        destination: impl AsRef<Path>,
        progress: impl FnMut(PackageProgress<'_>) -> Cancel,
    ) -> std::result::Result<ImportedProject, PackagePublishError> {
        let result = self.package.publish_retryable(destination, progress)?;
        Ok(ImportedProject {
            session: ProjectSession::from_storage(result.project),
            warning: result.warning,
        })
    }
}
