//! Command preparation translates lifecycle intent into a checked Format Core change set.

mod duplicate;
pub use duplicate::{DuplicateRequest, DuplicateTransform};

use crate::{
    Error, ProjectSession, ReadContext, Result, RevisionRef,
    format::{
        AssetEntry, CAD_MANIFEST_FORMAT_VERSION, CodecRegistry, DocumentEntry, ExternalLibrary,
        Link, Manifest, ProjectPath, Resource,
        transaction::{ChangeSet, ResourceWrite, TransactionOutcome, WriteMode},
    },
};
use std::io::{Cursor, Read};

type Input<'a> = Box<dyn Read + 'a>;

/// Root project references and document references have distinct owners.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum LinkOwner {
    Project,
    Document(String),
}

/// Import caller-supplied bytes using an explicit role and existing Format Core rules.
pub enum Registration<'a> {
    Document {
        entry: DocumentEntry,
        bytes: Input<'a>,
    },
    Asset {
        entry: AssetEntry,
        bytes: Input<'a>,
    },
}

pub enum Command<'a> {
    /// Validate the captured save inputs without rewriting content.
    Save,
    UpdateMetadata {
        name: String,
        description: Option<String>,
        domains: Vec<String>,
    },
    RegisterDocument {
        entry: DocumentEntry,
        bytes: Input<'a>,
    },
    RegisterAsset {
        entry: AssetEntry,
        bytes: Input<'a>,
    },
    RegisterBatch {
        entries: Vec<Registration<'a>>,
    },
    /// Enable the CAD profile and register an existing verified CAD asset as a document.
    /// Capture the asset revision. The resource ID, path and bytes are retained.
    PromoteCadAsset {
        entry: DocumentEntry,
    },
    RegisterLibrary {
        entry: ExternalLibrary,
    },
    SaveDocument {
        id: String,
        bytes: Input<'a>,
    },
    RenameDocument {
        id: String,
        title: Option<String>,
    },
    Relocate {
        id: String,
        path: ProjectPath,
    },
    /// Create a supported envelope with a new resource ID and the original payload and links.
    DuplicateDocument {
        source: String,
        id: String,
        path: ProjectPath,
        title: Option<String>,
    },
    /// Duplicate using the domain owner's explicit payload transformation.
    DuplicateDocumentWith {
        request: DuplicateRequest,
        registry: &'a CodecRegistry,
        transform: DuplicateTransform,
    },
    /// Unregister a resource. The previous physical file remains available.
    Remove {
        id: String,
    },
    Attach {
        owner: LinkOwner,
        link: Link,
    },
    Detach {
        owner: LinkOwner,
        link: Link,
    },
}

/// Can be executed only against the session that prepared it. Format Core checks the
/// original revision tokens again at publication.
pub struct PreparedCommand<'a> {
    pub(crate) session: u64,
    pub(crate) changes: ChangeSet<Input<'a>>,
}

/// The session state after a completed transaction. A publication with a
/// completion diagnostic still advances the revision and observation epoch.
#[derive(Debug)]
pub struct CommandOutcome {
    pub revision: RevisionRef,
    pub storage: TransactionOutcome,
    pub(crate) observation_epoch: u64,
}

impl CommandOutcome {
    pub fn observation_epoch(&self) -> u64 {
        self.observation_epoch
    }
}

pub(crate) fn prepare<'a>(
    project: &ProjectSession,
    command: Command<'a>,
    basis: &'a ReadContext,
) -> Result<PreparedCommand<'a>> {
    project.check_read_context(basis)?;
    let revision = basis.manifest_revision().clone();
    if &revision != project.content_revision() {
        return Err(crate::format::Error::Conflict("manifest revision".into()).into());
    }
    let mut changes = ChangeSet::new(revision);
    changes.include_read_set(basis.tokens())?;
    let current = project.manifest();
    match command {
        Command::Save => {}
        Command::UpdateMetadata {
            name,
            description,
            domains,
        } => {
            let mut next = current.clone();
            next.name = name;
            next.description = description;
            next.domains = domains;
            changes.set_manifest(next);
        }
        Command::RegisterDocument { entry, bytes } => {
            register(
                &mut changes,
                current,
                [Registration::Document { entry, bytes }],
            )?;
        }
        Command::RegisterAsset { entry, bytes } => {
            register(
                &mut changes,
                current,
                [Registration::Asset { entry, bytes }],
            )?;
        }
        Command::RegisterBatch { entries } => register(&mut changes, current, entries)?,
        Command::PromoteCadAsset { mut entry } => {
            if !entry.is_cad_container() {
                return Err(Error::UnsupportedRepresentation(entry.id));
            }
            let index = current
                .assets
                .iter()
                .position(|asset| asset.id == entry.id)
                .ok_or_else(|| crate::format::Error::Missing(entry.id.clone()))?;
            let mut next = current.clone();
            let asset = next.assets.remove(index);
            for (key, value) in asset.extensions {
                entry.extensions.entry(key).or_insert(value);
            }
            next.format_version = CAD_MANIFEST_FORMAT_VERSION.into();
            next.documents.push(entry);
            changes.set_manifest(next);
        }
        Command::RegisterLibrary { entry } => {
            let mut next = current.clone();
            next.libraries.push(entry);
            changes.set_manifest(next);
        }
        Command::SaveDocument { id, bytes } => {
            let entry = document(current, &id)?;
            require_supported_document_path(current, entry)?;
            changes.write(ResourceWrite::new(
                id,
                entry.path.clone(),
                WriteMode::Replace,
                bytes,
            ));
        }
        Command::RenameDocument { id, title } => {
            let mut next = current.clone();
            document_index(&next, &id).map(|index| next.documents[index].title = title)?;
            changes.set_manifest(next);
        }
        Command::Relocate { id, path } => {
            let view = project.view()?;
            let resource = view
                .graph()
                .get(&id)
                .ok_or_else(|| crate::format::Error::Missing(id.clone()))?;
            let mut next = current.clone();
            let bytes: Input<'a> = match resource {
                Resource::Document(entry) => {
                    let index = document_index(&next, &id)?;
                    next.documents[index].path = path.clone();
                    if current.is_cad_document(entry) {
                        Box::new(project.open_cad_document(&id)?)
                    } else {
                        let snapshot = basis
                            .document(&id)
                            .ok_or_else(|| Error::MissingSnapshot(id.clone()))?;
                        Box::new(Cursor::new(snapshot.bytes.as_slice()))
                    }
                }
                Resource::Asset(_) => {
                    let asset = next
                        .assets
                        .iter_mut()
                        .find(|entry| entry.id == id)
                        .ok_or_else(|| crate::format::Error::Missing(id.clone()))?;
                    asset.path = path.clone();
                    Box::new(project.open_asset(&id)?)
                }
                Resource::ExternalLibrary(_) => return Err(Error::UnsupportedRepresentation(id)),
            };
            changes.write(ResourceWrite::new(id, path, WriteMode::Relocate, bytes));
            changes.set_manifest(next);
        }
        Command::DuplicateDocument {
            source,
            id,
            path,
            title,
        } => {
            let request = DuplicateRequest {
                source,
                id,
                path,
                title,
            };
            let entry = duplicate::registration(project, basis, request, None)?;
            register(&mut changes, current, [entry])?;
        }
        Command::DuplicateDocumentWith {
            request,
            registry,
            transform,
        } => {
            let entry =
                duplicate::registration(project, basis, request, Some((registry, transform)))?;
            register(&mut changes, current, [entry])?;
        }
        Command::Remove { id } => {
            let view = project.view()?;
            let graph = view.graph();
            let resource = graph
                .get(&id)
                .ok_or_else(|| crate::format::Error::Missing(id.clone()))?;
            if !graph.incoming(&id).is_empty() {
                return Err(Error::Referenced(id));
            }
            let mut next = current.clone();
            match resource {
                Resource::Document(_) => next.documents.retain(|entry| entry.id != id),
                Resource::Asset(_) => next.assets.retain(|entry| entry.id != id),
                Resource::ExternalLibrary(_) => next.libraries.retain(|entry| entry.id != id),
            }
            changes.remove(id);
            changes.set_manifest(next);
        }
        Command::Attach { owner, link } => {
            let mut next = current.clone();
            links(&mut next, owner)?.push(link);
            changes.set_manifest(next);
        }
        Command::Detach { owner, link } => {
            let mut next = current.clone();
            let links = links(&mut next, owner)?;
            let position = links
                .iter()
                .position(|existing| *existing == link)
                .ok_or(Error::MissingReference)?;
            links.remove(position);
            changes.set_manifest(next);
        }
    }
    Ok(PreparedCommand {
        session: project.revision().session(),
        changes,
    })
}

fn register<'a>(
    changes: &mut ChangeSet<Input<'a>>,
    current: &Manifest,
    entries: impl IntoIterator<Item = Registration<'a>>,
) -> Result<()> {
    let mut next = current.clone();
    for entry in entries {
        match entry {
            Registration::Document { entry, bytes } => {
                require_supported_document_path(current, &entry)?;
                changes.write(ResourceWrite::new(
                    &entry.id,
                    entry.path.clone(),
                    WriteMode::Create,
                    bytes,
                ));
                next.documents.push(entry);
            }
            Registration::Asset { entry, bytes } => {
                changes.write(ResourceWrite::new(
                    &entry.id,
                    entry.path.clone(),
                    WriteMode::Create,
                    bytes,
                ));
                next.assets.push(entry);
            }
        }
    }
    changes.set_manifest(next);
    Ok(())
}

fn document_index(manifest: &Manifest, id: &str) -> Result<usize> {
    manifest
        .documents
        .iter()
        .position(|entry| entry.id == id)
        .ok_or_else(|| Error::NotDocument(id.into()))
}

fn document<'a>(manifest: &'a Manifest, id: &str) -> Result<&'a DocumentEntry> {
    Ok(&manifest.documents[document_index(manifest, id)?])
}

fn links(manifest: &mut Manifest, owner: LinkOwner) -> Result<&mut Vec<Link>> {
    match owner {
        LinkOwner::Project => Ok(&mut manifest.links),
        LinkOwner::Document(id) => {
            let index = document_index(manifest, &id)?;
            Ok(&mut manifest.documents[index].links)
        }
    }
}

fn require_supported_document_path(manifest: &Manifest, entry: &DocumentEntry) -> Result<()> {
    if manifest.is_cad_document(entry) {
        Ok(())
    } else {
        require_envelope_path(&entry.path, &entry.id)
    }
}

fn require_envelope_path(path: &ProjectPath, id: &str) -> Result<()> {
    if crate::project::model::is_reserved_cad_path(path) {
        return Err(Error::UnsupportedRepresentation(id.into()));
    }
    Ok(())
}
