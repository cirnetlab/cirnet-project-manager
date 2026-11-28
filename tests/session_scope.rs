#![cfg(feature = "native")]

use cirnet_project_manager::{
    Command, Error, ProjectSession,
    format::{CodecRegistry, Limits, Manifest},
};

#[test]
fn prepared_command_cannot_mutate_an_equivalent_but_different_working_project() {
    let folder = tempfile::tempdir().unwrap();
    let left = folder.path().join("left");
    let right = folder.path().join("right");
    std::fs::create_dir(&left).unwrap();
    std::fs::create_dir(&right).unwrap();
    let manifest = Manifest::new("same-id", "Before", vec!["electronics".into()]);
    let original = ProjectSession::create(
        left.join("Lab.cirproj"),
        manifest.clone(),
        Limits::default(),
    )
    .unwrap();
    let mut other =
        ProjectSession::create(right.join("Lab.cirproj"), manifest, Limits::default()).unwrap();
    assert_eq!(original.content_revision(), other.content_revision());
    let read = original.read_set(&[]).unwrap();
    let prepare = original
        .prepare(
            Command::UpdateMetadata {
                name: "After".into(),
                description: None,
                domains: vec!["electronics".into()],
            },
            &read,
        )
        .unwrap();
    assert!(matches!(
        other.execute(prepare, &CodecRegistry::new()),
        Err(Error::WrongSession)
    ));
    assert_eq!(other.manifest().name, "Before");
    assert_eq!(other.history().count(), 1);
}

#[test]
fn save_checkpoint_remains_a_noop_without_pending_authored_changes() {
    let folder = tempfile::tempdir().unwrap();
    let mut session = ProjectSession::create(
        folder.path().join("Lab.cirproj"),
        Manifest::new("noop", "No change", vec!["electronics".into()]),
        Limits::default(),
    )
    .unwrap();
    let before = session.revision().clone();
    let read = session.read_set(&[]).unwrap();
    let prepare = session.prepare(Command::Save, &read).unwrap();
    let outcome = session.execute(prepare, &CodecRegistry::new()).unwrap();
    assert_eq!(outcome.revision, before);
    assert_eq!(
        outcome.storage.publication,
        cirnet_project_manager::format::transaction::PublicationStatus::Unchanged
    );
    assert_eq!(session.history().count(), 1);
}

#[test]
fn read_context_cannot_prepare_commands_in_an_identical_save_as_copy() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path().join("original");
    std::fs::create_dir(&root).unwrap();
    let session = ProjectSession::create(
        root.join("Lab.cirproj"),
        Manifest::new("same-id", "Before", vec!["electronics".into()]),
        Limits::default(),
    )
    .unwrap();
    let basis = session.read_set(&[]).unwrap();
    let copy = session
        .save_as(folder.path().join("copy"), folder.path())
        .unwrap()
        .session;
    assert_eq!(session.manifest().project_id, copy.manifest().project_id);
    assert_eq!(session.content_revision(), copy.content_revision());
    assert!(matches!(
        copy.prepare(Command::Save, &basis),
        Err(Error::WrongSession)
    ));
    assert!(matches!(
        copy.validate_read_set(&basis),
        Err(Error::WrongSession)
    ));
    assert!(session.prepare(Command::Save, &basis).is_ok());
}
