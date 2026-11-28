#![cfg(feature = "native")]

use cirnet_project_manager::{
    Command, Error, ProjectSession,
    format::{self, CodecRegistry, Digest, DocumentEntry, Limits, Manifest, ProjectPath},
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
    let basis = session.read_revisions(&[]).unwrap();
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

#[test]
fn read_contexts_distinguish_exact_revisions_and_buffered_documents() {
    let folder = tempfile::tempdir().unwrap();
    let root = folder.path();
    let mut manifest = Manifest::new("capture", "Capture", vec!["electronics".into()]);
    let bytes = br#"{"format":"cirnet.document","format_version":"9.0","future":true}"#;
    for id in ["left", "right"] {
        let path = ProjectPath::new(format!("{id}.cirsch")).unwrap();
        std::fs::write(root.join(path.as_path()), bytes).unwrap();
        manifest.documents.push(DocumentEntry {
            id: id.into(),
            kind: "schematic".into(),
            schema_version: "owner.1".into(),
            path,
            title: None,
            links: vec![],
            extensions: Default::default(),
        });
    }
    let session =
        ProjectSession::create(root.join("Lab.cirproj"), manifest, Limits::default()).unwrap();
    let ids = ["left", "right"];
    let tokens = session.read_revisions(&ids).unwrap();
    assert_eq!(tokens.session(), session.revision().session());
    assert_eq!(tokens.observation_epoch(), session.tree_epoch());
    assert_eq!(tokens.manifest_revision(), session.content_revision());
    for id in ids {
        assert_eq!(tokens.resource_revision(id), Some(&Digest::of(bytes)));
        assert!(tokens.document(id).is_none());
    }

    let budget = 2 * bytes.len() as u64;
    let captured = session.read_set_with_buffer_limit(&ids, budget).unwrap();
    for id in ids {
        assert_eq!(captured.document(id).unwrap().bytes, bytes);
        assert_eq!(captured.resource_revision(id), tokens.resource_revision(id));
    }
    assert!(matches!(
        session.read_set_with_buffer_limit(&ids, budget - 1),
        Err(Error::Format(format::Error::Limit { .. }))
    ));
    let reopened = ProjectSession::open(root.join("Lab.cirproj"), Limits::default()).unwrap();
    assert!(matches!(
        reopened.validate_read_set(&captured),
        Err(Error::WrongSession)
    ));

    for command in [
        Command::DuplicateDocument {
            source: "left".into(),
            id: "copy".into(),
            path: ProjectPath::new("copy.cirsch").unwrap(),
            title: None,
        },
        Command::Relocate {
            id: "left".into(),
            path: ProjectPath::new("moved.cirsch").unwrap(),
        },
    ] {
        assert!(matches!(
            session.prepare(command, &tokens),
            Err(Error::MissingSnapshot(id)) if id == "left"
        ));
    }
    session.validate_read_set(&tokens).unwrap();
    let changed = b"changed bytes outside the working session";
    std::fs::write(root.join("left.cirsch"), changed).unwrap();
    assert!(matches!(
        session.validate_read_set(&tokens),
        Err(Error::Format(format::Error::Conflict(_)))
    ));
    assert!(session.read_document("left").is_err());
    assert_eq!(
        session
            .artifact_reference("left")
            .unwrap()
            .content_revision(),
        &Digest::of(changed)
    );
}
