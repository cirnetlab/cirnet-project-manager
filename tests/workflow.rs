#![cfg(feature = "native")]

use cirnet_project_manager::{
    Command, FilePublication, ProjectSession,
    format::{
        AssetEntry, CodecRegistry, Digest, Error, Limits, Manifest, ProjectPath,
        package::Compression,
        transaction::{DurabilityStatus, PublicationStatus, RecoveryState},
    },
    tree::{NodeId, ProjectTree},
};
use std::{
    fs::{self, OpenOptions},
    io::{self, Read, Write},
    ops::ControlFlow,
    path::PathBuf,
};

#[path = "../examples/qualified_consumer/workflow.rs"]
mod workflow;

#[test]
fn qualifies_the_public_project_manager_workflow() {
    let scratch = tempfile::tempdir().unwrap();
    workflow::run(&scratch.path().join("qualification")).unwrap();
}

#[test]
fn legacy_publication_wrappers_keep_success_shapes() {
    let scratch = tempfile::tempdir().unwrap();
    let project = ProjectSession::create_reported(
        scratch.path().join("Lab.cirproj"),
        Manifest::new("legacy", "Legacy publication", vec!["electronics".into()]),
        Limits::default(),
    )
    .unwrap();
    let FilePublication::Published(session) = project else {
        panic!("create reported a durability warning");
    };
    let package = scratch.path().join("Lab.cirpkg");
    let published = session
        .export_package_reported(&package, Compression::Stored, |_| ControlFlow::Continue(()))
        .unwrap();
    assert!(matches!(published, FilePublication::Published(())));
    assert!(package.is_file());
}

#[test]
fn published_cleanup_diagnostic_preserves_revision_and_tree_membership() {
    let scratch = tempfile::tempdir().unwrap();
    let path = scratch.path().join("Lab.cirproj");
    let mut session = ProjectSession::create(
        &path,
        Manifest::new("pair", "Pair", vec!["electronics".into()]),
        Limits::default(),
    )
    .unwrap();
    let mut tree = ProjectTree::new(&session.view().unwrap());
    let entry = AssetEntry {
        id: "model".into(),
        path: ProjectPath::new("model.bin").unwrap(),
        media_type: "application/octet-stream".into(),
        extensions: Default::default(),
    };
    let bytes = b"opaque fixed-size resource";
    // Reproduce Format Core's blocked-cleanup fixture entirely in this temporary project.
    let foreign = scratch.path().join(".cirnet-transaction/foreign-note");
    let basis = session.read_revisions(&[]).unwrap();
    let command = session
        .prepare(
            Command::RegisterAsset {
                entry,
                bytes: Box::new(ForeignStageFile {
                    path: Some(foreign.clone()),
                    bytes,
                }),
            },
            &basis,
        )
        .unwrap();

    let outcome = session
        .execute_report(command, &CodecRegistry::new())
        .unwrap();
    assert_eq!(outcome.storage.publication, PublicationStatus::Published);
    assert!(matches!(
        outcome.storage.durability,
        DurabilityStatus::Confirmed | DurabilityStatus::PlatformLimited
    ));
    assert!(matches!(
        outcome.storage.completion_error.as_ref(),
        Some(Error::PublishedCleanup(_))
    ));
    assert!(outcome.storage.recovery_required);
    assert_eq!(
        outcome.storage.manifest_revision,
        *session.content_revision()
    );
    assert_eq!(&outcome.revision, session.revision());
    assert_eq!(outcome.revision.sequence(), 1);
    assert_eq!(outcome.observation_epoch(), 1);
    assert_eq!(outcome.observation_epoch(), session.tree_epoch());
    assert_eq!(session.history().count(), 2);
    assert_eq!(
        outcome.storage.resources[0].revision,
        Some(Digest::of(bytes))
    );
    let view = session.view().unwrap();
    tree.refresh_outcome(&view, &outcome).unwrap();
    assert!(
        tree.node(&view, &NodeId::Resource("model".into()))
            .is_some()
    );
    assert_eq!(fs::read(scratch.path().join("model.bin")).unwrap(), bytes);

    assert_eq!(session.recover().unwrap().state, RecoveryState::Diverged);
    assert_eq!(fs::read(&foreign).unwrap(), b"foreign");
    fs::remove_file(foreign).unwrap();
    assert_eq!(session.recover().unwrap().state, RecoveryState::Published);
    assert_eq!(session.inspect_recovery().unwrap(), RecoveryState::Clean);
    assert_eq!(session.revision(), &outcome.revision);
}

struct ForeignStageFile {
    path: Option<PathBuf>,
    bytes: &'static [u8],
}

impl Read for ForeignStageFile {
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
