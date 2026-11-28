use cirnet_project_manager::{
    Command, CommandOutcome, Error as ManagerError, LinkOwner, ProjectSession, Registration,
    ResourceCapability,
    format::{
        AssetEntry, CodecKey, CodecRegistration, CodecRegistry, Digest, Document, DocumentEntry,
        DocumentKind, EnvelopeVersion, Error, Limits, Link, Manifest, ProjectPath, Relationship,
        package::{Compression, MANIFEST_ENTRY, PackageDestinationState, PackagePublishError},
        transaction::{ChangeSet, PublicationStatus, RecoveryState, ResourceWrite, WriteMode},
    },
    tree::{NodeId, ProjectTree, TreeFilter},
};
use serde_json::{Value, json};
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Cursor, Read, Write},
    ops::ControlFlow,
    path::{Path, PathBuf},
};

type DemoResult<T> = Result<T, Box<dyn std::error::Error>>;
const SCHEMA: &str = "qualification.1";
const EVIDENCE: &[u8] = b"owner-supplied evidence";
const CAD_FIXTURE: &[u8] = b"opaque fixture bytes; this is not a CAD container";
const UNKNOWN: &[u8] = br#"{"format":"cirnet.document","format_version":"99.0","id":"unavailable","kind":"schematic","schema_version":"future.4","payload":{"keep":[1.200,2]}}"#;

pub fn run(directory: &Path) -> DemoResult<()> {
    fs::create_dir(directory)?;
    let working = directory.join("working");
    fs::create_dir(&working)?;
    let file = working.join("Lab.cirproj");
    let limits = Limits::default();
    let codecs = test_owner()?;

    // Existing opaque files can be opened and relocated through Format Core.
    let unknown = document_entry(
        "unavailable",
        "documents/Future.cirsch",
        "future.4",
        Vec::new(),
    )?;
    fs::create_dir(working.join("documents"))?;
    fs::write(working.join(unknown.path.as_path()), UNKNOWN)?;
    let mut manifest = Manifest::new(
        "qualification",
        "Engineering project",
        vec!["electronics".into()],
    );
    manifest.documents.push(unknown.clone());
    let mut session = ProjectSession::create(&file, manifest, limits)?;

    let evidence = asset_entry("evidence", "assets/results.bin")?;
    let cad = asset_entry("candidate-cad", "assets/model.circad")?;
    let dependency = Link {
        relationship: Relationship::Dependency,
        target: evidence.id.clone(),
    };
    let entry = document_entry(
        "drawing",
        "documents/Main.cirsch",
        SCHEMA,
        vec![dependency.clone()],
    )?;
    let mut authored = Document::new(&entry, json!({"revision": 1}));
    authored
        .extensions
        .insert("qualification.keep".into(), json!(["owner", 21]));
    let first = authored.to_bytes(&limits)?;
    let created = perform(
        &mut session,
        Command::RegisterBatch {
            entries: vec![
                Registration::Asset {
                    entry: evidence.clone(),
                    bytes: Box::new(Cursor::new(EVIDENCE)),
                },
                Registration::Asset {
                    entry: cad.clone(),
                    bytes: Box::new(Cursor::new(CAD_FIXTURE)),
                },
                Registration::Document {
                    entry: entry.clone(),
                    bytes: Box::new(Cursor::new(first.clone())),
                },
            ],
        },
        &[],
        &codecs,
    )?;
    assert_eq!(created.storage.resources.len(), 3);
    assert_eq!(created.storage.publication, PublicationStatus::Published);
    assert_eq!(&created.revision, session.revision());
    assert_eq!(session.history().count(), 2);
    let artifact = session.artifact_reference("evidence")?;
    assert_eq!(artifact.resource_id(), "evidence");
    assert_eq!(artifact.revision(), session.revision());
    assert_eq!(artifact.content_revision(), &Digest::of(EVIDENCE));
    let no_change = perform(&mut session, Command::Save, &[], &codecs)?;
    assert_eq!(no_change.storage.publication, PublicationStatus::Unchanged);
    assert_eq!(no_change.revision, created.revision);
    assert_eq!(session.history().count(), 2);
    assert_eq!(session.close(), created.revision);

    let mut session = ProjectSession::open(&file, limits)?;
    let view = session.view()?;
    assert_eq!(view.manifest().project_id, "qualification");
    assert_eq!(
        view.graph().dependency_closure("drawing")?[0].id(),
        evidence.id
    );
    let mut tree = ProjectTree::new(&view);
    let drawing_node = NodeId::Resource("drawing".into());
    assert!(!tree.children(&tree.root()).is_empty());
    assert!(tree.node(&view, &drawing_node).is_some());
    assert!(
        tree.search(&view, "drawing", TreeFilter::default())
            .contains(&drawing_node)
    );
    let cad_node = NodeId::Resource("candidate-cad".into());
    let cad_projection = tree
        .node(&view, &cad_node)
        .ok_or("missing CAD projection")?;
    assert_eq!(cad_projection.capability, ResourceCapability::Unsupported);
    let known = session.inspect_document("drawing", &codecs)?;
    assert!(known.domain_support && known.writable);
    let unknown_capability = session.inspect_document("unavailable", &codecs)?;
    assert!(unknown_capability.byte_preservation && !unknown_capability.writable);
    let opened = session.read_document("drawing")?;
    assert_eq!(opened.bytes, first);
    assert_eq!(opened.revision, Digest::of(&first));

    let mut stale = ProjectSession::open(&file, limits)?;
    let old = stale.read_set(&["drawing", "evidence"])?;
    let rejected = stale.prepare(
        Command::SaveDocument {
            id: "drawing".into(),
            bytes: Box::new(Cursor::new(first.clone())),
        },
        &old,
    )?;
    authored.payload["revision"] = json!(2);
    let edited = authored.to_bytes(&limits)?;
    let saved = perform(
        &mut session,
        Command::SaveDocument {
            id: "drawing".into(),
            bytes: Box::new(Cursor::new(edited.clone())),
        },
        &["drawing", "evidence"],
        &codecs,
    )?;
    assert_eq!(saved.storage.publication, PublicationStatus::Published);
    assert_eq!(
        saved.storage.resources[0].revision.as_ref(),
        Some(&Digest::of(&edited))
    );
    assert!(matches!(
        stale.validate_read_set(&old),
        Err(ManagerError::Format(Error::Conflict(_)))
    ));
    assert!(matches!(
        stale.execute(rejected, &codecs),
        Err(ManagerError::Format(Error::Conflict(_)))
    ));
    assert_eq!(stale.read_document("drawing")?.bytes, edited);

    perform(
        &mut session,
        Command::RenameDocument {
            id: "drawing".into(),
            title: Some("Updated drawing".into()),
        },
        &["drawing", "evidence"],
        &codecs,
    )?;
    let destination = ProjectPath::new("documents/Relocated.cirsch")?;
    perform(
        &mut session,
        Command::Relocate {
            id: "drawing".into(),
            path: destination.clone(),
        },
        &["drawing", "evidence"],
        &codecs,
    )?;
    let view = session.view()?;
    tree.refresh(&view, &["drawing"])?;
    assert!(
        tree.search(&view, "updated", TreeFilter::default())
            .contains(&drawing_node)
    );
    assert_eq!(
        view.graph().get_by_path(&destination).unwrap().id(),
        "drawing"
    );
    assert_eq!(session.read_document("drawing")?.bytes, edited);
    assert!(working.join(entry.path.as_path()).is_file());

    qualify_duplicate_and_removal(&mut session, &dependency, &codecs)?;
    let future_path = ProjectPath::new("documents/Future-relocated.cirsch")?;
    perform(
        &mut session,
        Command::Relocate {
            id: "unavailable".into(),
            path: future_path,
        },
        &["unavailable"],
        &codecs,
    )?;
    assert_eq!(session.read_document("unavailable")?.bytes, UNKNOWN);
    qualify_recovery(&mut session, &file, &codecs)?;

    let archive = directory.join("Lab.cirpkg");
    session.export_package(&archive, Compression::Deflate)?;
    assert_eq!(
        &ProjectSession::inspect_package(File::open(&archive)?, limits)?,
        session.manifest()
    );
    assert_eq!(
        &ProjectSession::verify_package(File::open(&archive)?, limits)?,
        session.manifest()
    );
    let mut prepared = ProjectSession::verify_import(File::open(&archive)?, directory, limits)?;
    let import = directory.join("imported");
    let cancelled = prepared.publish(&import, |progress| {
        if progress.member == Some(MANIFEST_ENTRY) {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        }
    });
    assert!(matches!(
        cancelled,
        Err(PackagePublishError::Rejected(Error::Cancelled))
    ));
    assert_eq!(
        ProjectSession::inspect_import_destination(&import)?,
        PackageDestinationState::Available
    );
    let result = prepared.publish(&import, |_| ControlFlow::Continue(()))?;
    if let Some(warning) = result.warning {
        return Err(warning.into());
    }
    assert_final(&result.session, &edited, session.manifest())?;

    let copy_path = directory.join("copy");
    let saved_as = session.save_as(&copy_path, directory)?;
    if let Some(warning) = saved_as.warning {
        return Err(warning.into());
    }
    assert_final(&saved_as.session, &edited, session.manifest())?;
    assert!(session.save_as(&copy_path, directory).is_err());
    let reopened = ProjectSession::open(import.join(MANIFEST_ENTRY), limits)?;
    assert_final(&reopened, &edited, session.manifest())?;
    let finished = session.revision().clone();
    assert_eq!(session.close(), finished);
    Ok(())
}

fn perform(
    session: &mut ProjectSession,
    action: Command<'_>,
    reads: &[&str],
    codecs: &CodecRegistry,
) -> DemoResult<CommandOutcome> {
    let basis = session.read_set(reads)?;
    let prepared = session.prepare(action, &basis)?;
    let mut outcome = session.execute(prepared, codecs)?;
    if let Some(warning) = outcome.storage.completion_error.take() {
        return Err(warning.into());
    }
    assert!(!outcome.storage.recovery_required);
    Ok(outcome)
}

fn document_entry(
    id: &str,
    path: &str,
    schema: &str,
    links: Vec<Link>,
) -> DemoResult<DocumentEntry> {
    Ok(DocumentEntry {
        id: id.into(),
        path: ProjectPath::new(path)?,
        kind: "schematic".into(),
        schema_version: schema.into(),
        title: Some("Qualification drawing".into()),
        links,
        extensions: Default::default(),
    })
}

fn asset_entry(id: &str, path: &str) -> DemoResult<AssetEntry> {
    Ok(AssetEntry {
        id: id.into(),
        path: ProjectPath::new(path)?,
        media_type: "application/octet-stream".into(),
        extensions: Default::default(),
    })
}

fn test_owner() -> cirnet_project_manager::format::Result<CodecRegistry> {
    let mut codecs = CodecRegistry::new();
    codecs.register(CodecRegistration {
        key: CodecKey {
            kind: DocumentKind::Schematic,
            envelope_version: EnvelopeVersion::V1,
            schema_version: SCHEMA.into(),
        },
        validate: |_, bytes| {
            let value: Value = serde_json::from_slice(bytes)?;
            if value["payload"]["revision"].is_i64() {
                Ok(())
            } else {
                Err(Error::Validation(
                    "test-only owner expects integer revision".into(),
                ))
            }
        },
        writable: true,
        migratable: false,
    })?;
    Ok(codecs)
}

fn qualify_duplicate_and_removal(
    session: &mut ProjectSession,
    dependency: &Link,
    codecs: &CodecRegistry,
) -> DemoResult<()> {
    let blocked = session.read_set(&["evidence"])?;
    assert!(matches!(
        session.prepare(Command::Remove { id: "evidence".into() }, &blocked),
        Err(ManagerError::Referenced(id)) if id == "evidence"
    ));
    let duplicate_path = ProjectPath::new("documents/Copy.cirsch")?;
    perform(
        session,
        Command::DuplicateDocument {
            source: "drawing".into(),
            id: "copy".into(),
            path: duplicate_path.clone(),
            title: Some("Duplicate drawing".into()),
        },
        &["drawing", "evidence"],
        codecs,
    )?;
    let copy = session.read_document("copy")?;
    let document: Value = serde_json::from_slice(&copy.bytes)?;
    assert_eq!(document["id"], "copy");
    assert_eq!(document["payload"]["revision"], 2);
    assert_eq!(
        document["extensions"]["qualification.keep"],
        json!(["owner", 21])
    );
    perform(
        session,
        Command::Detach {
            owner: LinkOwner::Document("copy".into()),
            link: dependency.clone(),
        },
        &["copy", "evidence"],
        codecs,
    )?;
    assert!(
        session
            .view()?
            .graph()
            .dependency_closure("copy")?
            .is_empty()
    );
    perform(
        session,
        Command::Remove { id: "copy".into() },
        &["copy"],
        codecs,
    )?;
    assert!(session.view()?.graph().get("copy").is_none());
    assert!(session.root().join(duplicate_path.as_path()).is_file());
    Ok(())
}

fn qualify_recovery(
    session: &mut ProjectSession,
    manifest_path: &Path,
    codecs: &CodecRegistry,
) -> DemoResult<()> {
    let first = asset_entry("during-import", "interruption/first.bin")?;
    let second = asset_entry("stale-target", "interruption/external.bin")?;
    fs::create_dir(session.root().join("interruption"))?;
    let occupied = session.root().join(second.path.as_path());
    let mut manifest = session.manifest().clone();
    manifest.assets.extend([first.clone(), second.clone()]);
    let basis = session.read_set(&[])?;
    let mut batch: ChangeSet<Box<dyn Read>> = ChangeSet::new(basis.manifest_revision().clone());
    batch.write(ResourceWrite::new(
        first.id,
        first.path,
        WriteMode::Create,
        Box::new(Cursor::new(b"staged")),
    ));
    batch.write(ResourceWrite::new(
        second.id,
        second.path,
        WriteMode::Create,
        Box::new(CompetingFile {
            path: Some(occupied.clone()),
            bytes: Cursor::new(b"ours"),
        }),
    ));
    batch.set_manifest(manifest);
    assert!(matches!(
        session.apply_changes(batch, codecs),
        Err(ManagerError::Format(Error::Conflict(_)))
    ));

    let reopened = ProjectSession::open(manifest_path, Limits::default())?;
    assert_eq!(
        reopened.inspect_recovery()?,
        RecoveryState::BeforePublication
    );
    let report = reopened.recover()?;
    assert!(
        report.retained.iter().any(|entry| {
            entry.path.as_str() == "interruption/first.bin" && entry.matches_staged
        })
    );
    assert!(report.retained.iter().any(|entry| {
        entry.path.as_str() == "interruption/external.bin" && !entry.matches_staged
    }));
    assert_eq!(fs::read(occupied)?, b"foreign");
    assert_eq!(reopened.inspect_recovery()?, RecoveryState::Clean);
    assert_eq!(reopened.manifest(), session.manifest());
    Ok(())
}

struct CompetingFile {
    path: Option<PathBuf>,
    bytes: Cursor<&'static [u8]>,
}

impl Read for CompetingFile {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if let Some(path) = self.path.take() {
            OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(path)?
                .write_all(b"foreign")?;
        }
        self.bytes.read(buffer)
    }
}

fn assert_final(candidate: &ProjectSession, edited: &[u8], expected: &Manifest) -> DemoResult<()> {
    assert_eq!(candidate.manifest(), expected);
    let snapshot = candidate.read_document("drawing")?;
    assert_eq!(snapshot.bytes, edited);
    assert_eq!(snapshot.revision, Digest::of(edited));
    assert_eq!(candidate.read_document("unavailable")?.bytes, UNKNOWN);
    let revisions = candidate.read_set(&["evidence", "candidate-cad"])?;
    assert_eq!(
        revisions.resource_revision("evidence"),
        Some(&Digest::of(EVIDENCE))
    );
    assert_eq!(
        revisions.resource_revision("candidate-cad"),
        Some(&Digest::of(CAD_FIXTURE))
    );
    let view = candidate.view()?;
    assert_eq!(
        view.graph().dependency_closure("drawing")?[0].id(),
        "evidence"
    );
    Ok(())
}
