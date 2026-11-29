use super::{EngineeringProject, ProjectionContext, ReadContext, model::is_reserved_cad_path};
use crate::{
    ArtifactReference, Command, CommandOutcome, ContentRevision, Error, PreparedCommand, Result,
    RevisionRecord, RevisionRef, command,
    format::{
        CodecRegistry, DocumentCapabilities, DocumentEntry, DocumentRead, Limits, Manifest,
        Relationship, Resource, ResourceOwner, decode_document,
        engineering::{EngineeringIndex, EngineeringSchema},
        package::{
            self, Compression, PackageDestinationState, PackageProgress, PackagePublishError,
            VerifiedPackage,
        },
        storage::{FilePublicationOutcome, Project, Snapshot},
        transaction::{
            ChangeSet, DurabilityStatus, PublicationStatus, RecoveryReport, RecoveryState,
            ValidatedReadSet,
        },
    },
};
use std::{
    collections::{BTreeSet, VecDeque},
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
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
    observation_epoch: AtomicU64,
}

impl ProjectSession {
    pub fn create(path: impl AsRef<Path>, manifest: Manifest, limits: Limits) -> Result<Self> {
        Ok(Self::from_storage(Project::create(path, manifest, limits)?))
    }

    /// Open the newly published project and retain any durability warning.
    pub fn create_with_outcome(
        path: impl AsRef<Path>,
        manifest: Manifest,
        limits: Limits,
    ) -> Result<CreatedProject> {
        let created = Project::create_with_outcome(path, manifest, limits)?;
        Ok(CreatedProject {
            session: Self::from_storage(created.project),
            publication: created.publication,
        })
    }

    /// Report whether create installed the manifest before a durability warning.
    /// Use [Self::create_with_outcome] to keep the session even when warned.
    pub fn create_reported(
        path: impl AsRef<Path>,
        manifest: Manifest,
        limits: Limits,
    ) -> Result<FilePublication<Self>> {
        let created = Self::create_with_outcome(path, manifest, limits)?;
        Ok(FilePublication::from_outcome(
            created.session,
            created.publication,
        ))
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
            observation_epoch: AtomicU64::new(0),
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

    pub fn tree_epoch(&self) -> u64 {
        self.observation_epoch.load(Ordering::Relaxed)
    }

    pub fn view(&self) -> Result<EngineeringProject<'_>> {
        Ok(
            EngineeringProject::new(self.manifest(), self.limits())?.in_session(
                self.revision.session(),
                self.content_revision(),
                &self.observation_epoch,
            ),
        )
    }

    pub fn read_document(&self, id: &str) -> Result<Snapshot> {
        Ok(self.storage.read_document(id)?)
    }

    /// Check a registered document's capabilities with the supplied owner registry.
    /// Native CAD inspection streams required content. Domain validation is an explicit operation.
    pub fn inspect_document(
        &self,
        id: &str,
        registry: &CodecRegistry,
    ) -> Result<DocumentCapabilities> {
        let entry = self.document_entry(id)?;
        if self.manifest().is_cad_document(entry) {
            return Ok(self.storage.inspect_cad_document(id, registry)?);
        }
        if is_reserved_cad_path(&entry.path) {
            return Err(Error::UnsupportedRepresentation(id.into()));
        }
        let snapshot = self.storage.read_document(id)?;
        Ok(registry
            .inspect(entry, &snapshot.bytes, self.limits())?
            .capabilities)
    }

    /// Open a seekable CAD document with Format Core's path and size checks.
    /// Use the Format CAD reader for metadata-first loading and required-content verification.
    pub fn open_cad_document(&self, id: &str) -> Result<File> {
        self.require_cad_document(id)?;
        Ok(self.storage.open_cad_document(id)?)
    }

    /// Verify required CAD content and invoke its explicitly registered owner validator.
    pub fn validate_cad_document(&self, id: &str, registry: &CodecRegistry) -> Result<()> {
        self.require_cad_document(id)?;
        Ok(self.storage.validate_cad_document(id, registry)?)
    }

    fn document_entry(&self, id: &str) -> Result<&DocumentEntry> {
        self.manifest()
            .documents
            .iter()
            .find(|entry| entry.id == id)
            .ok_or_else(|| Error::NotDocument(id.into()))
    }

    fn require_cad_document(&self, id: &str) -> Result<()> {
        if self.manifest().is_cad_document(self.document_entry(id)?) {
            Ok(())
        } else {
            Err(Error::UnsupportedRepresentation(id.into()))
        }
    }

    pub(crate) fn inspect_cad_read_set(
        &self,
        id: &str,
        basis: &ReadContext,
        registry: &CodecRegistry,
    ) -> Result<DocumentCapabilities> {
        self.check_read_context(basis)?;
        Ok(self
            .storage
            .inspect_cad_document_with_read_set(id, registry, basis.tokens())?)
    }

    pub fn open_asset(&self, id: &str) -> Result<File> {
        Ok(self.storage.open_asset(id)?)
    }

    /// Capture document snapshots and revision tokens within the project limits.
    pub fn read_set(&self, ids: &[&str]) -> Result<ReadContext> {
        self.capture_read_context(|storage| storage.read_set(ids))
    }

    /// Capture exact byte revisions within the project limits without retaining
    /// or decoding document payloads. Use a buffered read for access to bytes.
    pub fn read_revisions(&self, ids: &[&str]) -> Result<ReadContext> {
        self.capture_read_context(|storage| storage.read_revisions(ids))
    }

    /// Capture document snapshots within an additional aggregate buffer budget.
    /// Streamed asset digests count only toward the ordinary project read limits.
    pub fn read_set_with_buffer_limit(
        &self,
        ids: &[&str],
        max_buffered_bytes: u64,
    ) -> Result<ReadContext> {
        self.capture_read_context(|storage| {
            storage.read_set_with_buffer_limit(ids, max_buffered_bytes)
        })
    }

    /// Capture exact engineering documents and the revision tokens of their
    /// dependencies. Asset data is streamed for integrity checks.
    pub fn read_projection_context(
        &self,
        roots: &[&str],
        max_buffered_bytes: u64,
    ) -> Result<ProjectionContext<'_>> {
        let manifest = self.manifest();
        let limits = self.limits();
        if roots.is_empty() || roots.len() > limits.max_resources {
            return Err(crate::format::Error::Validation(
                "invalid engineering projection root count".into(),
            )
            .into());
        }
        let graph = manifest.resource_graph(limits)?;
        let mut selected = BTreeSet::new();
        let mut pending = Vec::new();
        for &id in roots {
            let Some(Resource::Document(entry)) = graph.get(id) else {
                return Err(Error::NotDocument(id.into()));
            };
            if EngineeringSchema::for_entry(entry).is_none() {
                return Err(Error::UnsupportedRepresentation(id.into()));
            }
            if !selected.insert(Resource::Document(entry).id()) {
                return Err(crate::format::Error::Validation(format!(
                    "duplicate engineering projection root {id}"
                ))
                .into());
            }
            pending.push(entry);
        }
        let roots = selected.iter().map(|id| (*id).to_owned()).collect();
        while let Some(entry) = pending.pop() {
            for edge in graph.outgoing(ResourceOwner::Document(&entry.id)) {
                let is_schematic =
                    matches!(edge.target, Resource::Document(doc) if doc.kind == "schematic");
                let relevant = edge.link.relationship.is_hard()
                    || (entry.kind == "assembly"
                        && edge.link.relationship == Relationship::Reference
                        && is_schematic);
                if relevant
                    && selected.insert(edge.target.id())
                    && let Resource::Document(next) = edge.target
                {
                    pending.push(next);
                }
            }
        }
        let ids: Vec<_> = selected.iter().copied().collect();
        let read = self.read_set_with_buffer_limit(&ids, max_buffered_bytes)?;
        let mut scope = manifest.clone();
        scope
            .documents
            .retain(|entry| selected.contains(entry.id.as_str()));
        scope
            .assets
            .retain(|entry| selected.contains(entry.id.as_str()));
        scope
            .libraries
            .retain(|entry| selected.contains(entry.id.as_str()));
        scope
            .links
            .retain(|link| selected.contains(link.target.as_str()));

        let mut engineering = EngineeringIndex::new();
        for entry in &mut scope.documents {
            entry
                .links
                .retain(|link| selected.contains(link.target.as_str()));
            if EngineeringSchema::for_entry(entry).is_some() {
                let snapshot = read
                    .document(&entry.id)
                    .ok_or_else(|| Error::MissingSnapshot(entry.id.clone()))?;
                if !matches!(
                    decode_document(entry, &snapshot.bytes, limits)?,
                    DocumentRead::Envelope(_)
                ) {
                    return Err(Error::UnsupportedRepresentation(entry.id.clone()));
                }
                engineering.observe(entry, &snapshot.bytes, limits)?;
            }
        }
        engineering.validate(&scope, limits, |resource| {
            read.resource_revision(resource.id())
                .cloned()
                .ok_or_else(|| crate::format::Error::Missing(resource.id().into()))
        })?;
        Ok(ProjectionContext {
            manifest,
            limits,
            roots,
            read,
        })
    }

    fn capture_read_context(
        &self,
        capture: impl FnOnce(&Project) -> crate::format::Result<ValidatedReadSet>,
    ) -> Result<ReadContext> {
        let epoch = self.tree_epoch();
        let tokens = capture(&self.storage)?;
        if epoch != self.tree_epoch() {
            return Err(crate::format::Error::Conflict(
                "session changed during read capture".into(),
            )
            .into());
        }
        Ok(ReadContext::new(self.revision.session(), epoch, tokens))
    }

    pub fn validate_read_set(&self, set: &ReadContext) -> Result<()> {
        self.check_read_context(set)?;
        Ok(self.storage.validate_read_set(set.tokens())?)
    }

    pub(crate) fn check_read_context(&self, set: &ReadContext) -> Result<()> {
        if set.session() != self.revision.session() {
            return Err(Error::WrongSession);
        }
        Ok(())
    }

    /// An artifact reference observes an exact byte token and this session's current revision.
    pub fn artifact_reference(&self, id: &str) -> Result<ArtifactReference> {
        let set = self.read_revisions(&[id])?;
        let content = set
            .resource_revision(id)
            .ok_or_else(|| crate::format::Error::Missing(id.into()))?;
        Ok(ArtifactReference::new(
            self.revision.clone(),
            set.manifest_revision().clone(),
            id,
            content.clone(),
        ))
    }

    pub fn prepare<'a>(
        &self,
        command: Command<'a>,
        basis: &'a ReadContext,
    ) -> Result<PreparedCommand<'a>> {
        command::prepare(self, command, basis)
    }

    pub fn execute(
        &mut self,
        command: PreparedCommand<'_>,
        registry: &CodecRegistry,
    ) -> Result<CommandOutcome> {
        self.execute_report(command, registry)
            .map_err(Error::into_legacy_transaction)
    }

    /// Execute a prepared command and preserve the rejection's recovery requirement.
    pub fn execute_report(
        &mut self,
        command: PreparedCommand<'_>,
        registry: &CodecRegistry,
    ) -> Result<CommandOutcome> {
        if command.session != self.revision.session() {
            return Err(Error::WrongSession);
        }
        self.apply_storage(command.changes, registry)
    }

    /// Apply a Format batch in the originating session and recheck its captured tokens.
    pub fn apply_changes<R: Read>(
        &mut self,
        changes: ChangeSet<R>,
        basis: &ReadContext,
        registry: &CodecRegistry,
    ) -> Result<CommandOutcome> {
        self.apply_changes_report(changes, basis, registry)
            .map_err(Error::into_legacy_transaction)
    }

    /// Apply a Format batch and preserve the rejection's recovery requirement.
    pub fn apply_changes_report<R: Read>(
        &mut self,
        mut changes: ChangeSet<R>,
        basis: &ReadContext,
        registry: &CodecRegistry,
    ) -> Result<CommandOutcome> {
        self.check_read_context(basis)?;
        changes.include_read_set(basis.tokens())?;
        self.apply_storage(changes, registry)
    }

    fn apply_storage<R: Read>(
        &mut self,
        changes: ChangeSet<R>,
        registry: &CodecRegistry,
    ) -> Result<CommandOutcome> {
        let next = self.revision.next()?;
        let storage = self
            .storage
            .apply_report(changes, registry)
            .map_err(Box::new)?;
        if storage.publication == PublicationStatus::Published {
            self.revision = next;
            self.observation_epoch.fetch_add(1, Ordering::Relaxed);
            if self.history.len() == HISTORY_LIMIT {
                self.history.pop_front();
            }
            self.history
                .push_back(RevisionRecord::published(self.revision.clone(), &storage));
        }
        Ok(CommandOutcome {
            revision: self.revision.clone(),
            observation_epoch: self.tree_epoch(),
            storage,
        })
    }

    pub fn inspect_recovery(&self) -> Result<RecoveryState> {
        Ok(self.storage.inspect_recovery()?)
    }

    pub fn recover(&self) -> Result<RecoveryReport> {
        self.observation_epoch.fetch_add(1, Ordering::Relaxed);
        let result = self.storage.recover();
        self.observation_epoch.fetch_add(1, Ordering::Relaxed);
        Ok(result?)
    }

    pub fn export_package(&self, path: impl AsRef<Path>, compression: Compression) -> Result<()> {
        Ok(package::export_file(path, &self.storage, compression)?)
    }

    pub(crate) fn write_snapshot_archive(
        &self,
        sink: impl Write + Seek,
        progress: impl FnMut(PackageProgress<'_>) -> Cancel,
    ) -> Result<()> {
        package::export_with_progress(sink, &self.storage, Compression::Stored, progress)?;
        Ok(())
    }

    /// Publish a new package and preserve the Format Core durability report.
    pub fn export_package_with_outcome(
        &self,
        path: impl AsRef<Path>,
        compression: Compression,
    ) -> Result<FilePublicationOutcome> {
        Ok(package::export_file_with_outcome(
            path,
            &self.storage,
            compression,
        )?)
    }

    /// A durability warning means the output is visible. Inspect it before retrying.
    /// Use [Self::export_package_with_progress_and_outcome] for the original report.
    pub fn export_package_reported(
        &self,
        path: impl AsRef<Path>,
        compression: Compression,
        progress: impl FnMut(PackageProgress<'_>) -> Cancel,
    ) -> Result<FilePublication<()>> {
        let publication =
            self.export_package_with_progress_and_outcome(path, compression, progress)?;
        Ok(FilePublication::from_outcome((), publication))
    }

    /// Publish a new package with cooperative cancellation before installation.
    /// The callback must not start another write or export on this project.
    pub fn export_package_with_progress_and_outcome(
        &self,
        path: impl AsRef<Path>,
        compression: Compression,
        progress: impl FnMut(PackageProgress<'_>) -> Cancel,
    ) -> Result<FilePublicationOutcome> {
        Ok(package::export_file_with_progress_and_outcome(
            path,
            &self.storage,
            compression,
            progress,
        )?)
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

    /// Verify a package with cooperative cancellation before publication.
    pub fn verify_import_with_progress(
        reader: impl Read + Seek,
        scratch_parent: impl AsRef<Path>,
        limits: Limits,
        progress: impl FnMut(PackageProgress<'_>) -> Cancel,
    ) -> Result<PreparedImport> {
        Ok(PreparedImport {
            package: package::verify_with_progress(reader, scratch_parent, limits, progress)?,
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

    /// Publish an independent project with a fresh project ID and the same scoped resource IDs.
    /// The source is untouched. Scratch holds a private, verified working copy during the fork.
    pub fn duplicate_project(
        &self,
        project_id: impl Into<String>,
        destination: impl AsRef<Path>,
        scratch_parent: impl AsRef<Path>,
    ) -> Result<ImportedProject> {
        let mut manifest = self.manifest().clone();
        let project_id = project_id.into();
        if project_id == manifest.project_id {
            return Err(crate::format::Error::Conflict("duplicate project identity".into()).into());
        }
        manifest.project_id = project_id;
        manifest.to_bytes(self.limits())?;
        let scratch_parent = scratch_parent.as_ref();
        let scratch = tempfile::tempdir_in(scratch_parent).map_err(|source| Error::Io {
            operation: "create private project duplication scratch",
            source,
        })?;
        let copy = scratch.path().join("working-copy");
        let _copy = self.save_as(&copy, scratch.path())?;

        // Choose an unused manifest filename in the private copy. Format Core owns the
        // subsequent manifest write and rechecks the referenced files.
        let reservation = tempfile::Builder::new()
            .prefix("cirnet-duplicate-")
            .suffix(".cirproj")
            .tempfile_in(&copy)
            .map_err(|source| Error::Io {
                operation: "reserve duplicate manifest name",
                source,
            })?;
        let manifest_path = reservation.path().to_path_buf();
        reservation.close().map_err(|source| Error::Io {
            operation: "release duplicate manifest name",
            source,
        })?;
        let project =
            Project::create_with_outcome(manifest_path, manifest, *self.limits())?.project;
        Self::from_storage(project).save_as(destination, scratch.path())
    }

    /// Bind a new session to a relocated manifest with the same exact revision.
    /// Domain files remain lazy. Use read contexts to check individual resource revisions.
    pub fn reopen_relocated(&self, manifest: impl AsRef<Path>) -> Result<Self> {
        let relocated = Self::open(manifest, *self.limits())?;
        if relocated.content_revision() != self.content_revision() {
            return Err(
                crate::format::Error::Conflict("relocated manifest revision".into()).into(),
            );
        }
        Ok(relocated)
    }
}

/// A published manifest and its open session, including any durability warning.
pub struct CreatedProject {
    pub session: ProjectSession,
    pub publication: FilePublicationOutcome,
}

/// Compatibility projection of visible file publication.
/// Use the outcome APIs to obtain the full Format Core report.
pub enum FilePublication<T> {
    Published(T),
    /// The destination is visible. Reopen it before retrying.
    DurabilityUncertain(crate::format::Error),
}

impl<T> FilePublication<T> {
    fn from_outcome(value: T, publication: FilePublicationOutcome) -> Self {
        match publication.warning {
            Some(warning) => Self::DurabilityUncertain(warning),
            None => Self::Published(value),
        }
    }

    /// Return the legacy durability classification. The outcome APIs expose the
    /// original status reported by Format Core.
    pub fn durability(&self) -> DurabilityStatus {
        match self {
            Self::DurabilityUncertain(_) => DurabilityStatus::Uncertain,
            Self::Published(_) if cfg!(unix) => DurabilityStatus::Confirmed,
            Self::Published(_) => DurabilityStatus::PlatformLimited,
        }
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
