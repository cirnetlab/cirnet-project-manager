#![cfg(feature = "native")]

use cirnet_project_manager::{
    Command, ProjectSession, ProjectSnapshot,
    format::{AssetEntry, CodecRegistry, Limits, Manifest, ProjectPath},
};
use std::{
    fs,
    io::{Cursor, Read},
};

#[test]
fn retained_snapshot_restores_old_bytes_and_rejects_a_replaced_archive() {
    let scratch = tempfile::tempdir().unwrap();
    let live = scratch.path().join("live");
    fs::create_dir(&live).unwrap();
    let limits = Limits::default();
    let mut session = ProjectSession::create(
        live.join("job.cirproj"),
        Manifest::new("job", "Job", vec!["cad".into()]),
        limits,
    )
    .unwrap();
    let registry = CodecRegistry::new();
    let basis = session.read_set(&[]).unwrap();
    let prepared = session
        .prepare(
            Command::RegisterAsset {
                entry: AssetEntry {
                    id: "model".into(),
                    path: ProjectPath::new("model.bin").unwrap(),
                    media_type: "application/octet-stream".into(),
                    extensions: Default::default(),
                },
                bytes: Box::new(Cursor::new(b"historical model")),
            },
            &basis,
        )
        .unwrap();
    session.execute(prepared, &registry).unwrap();
    let manifest_path = live.join("job.cirproj");
    let mut authored_manifest = b" \n".to_vec();
    authored_manifest.extend(fs::read(&manifest_path).unwrap());
    fs::write(&manifest_path, authored_manifest).unwrap();
    let session = ProjectSession::open(&manifest_path, limits).unwrap();
    let archive = scratch.path().join("revision.cirpkg");
    assert!(matches!(
        session.capture_snapshot_with_progress(&archive, |_| std::ops::ControlFlow::Break(())),
        Err(cirnet_project_manager::Error::Format(
            cirnet_project_manager::format::Error::Cancelled
        ))
    ));
    assert!(!archive.exists());
    let captured = session.capture_snapshot(&archive).unwrap();
    assert_eq!(
        &captured.source_manifest_revision,
        session.content_revision()
    );
    let snapshot =
        ProjectSnapshot::open(&archive, captured.snapshot.revision().clone(), limits).unwrap();
    fs::write(live.join("model.bin"), b"new working model").unwrap();
    let destination = scratch.path().join("restored");
    assert!(matches!(
        snapshot.restore_with_progress(&destination, scratch.path(), |_| {
            std::ops::ControlFlow::Break(())
        }),
        Err(cirnet_project_manager::Error::Format(
            cirnet_project_manager::format::Error::Cancelled
        ))
    ));
    assert!(!destination.exists());
    let restored = snapshot.restore(&destination, scratch.path()).unwrap();
    assert_eq!(restored.session.manifest(), session.manifest());
    assert_ne!(
        restored.session.content_revision(),
        session.content_revision()
    );
    let mut model = String::new();
    restored
        .session
        .open_asset("model")
        .unwrap()
        .read_to_string(&mut model)
        .unwrap();
    assert_eq!(model, "historical model");
    assert!(session.capture_snapshot(&archive).is_err());

    fs::write(&archive, b"replacement").unwrap();
    let rejected = scratch.path().join("rejected");
    assert!(snapshot.restore(&rejected, scratch.path()).is_err());
    assert!(!rejected.exists());
}

#[test]
fn duplicate_project_publishes_a_new_identity_and_keeps_local_resource_ids() {
    let scratch = tempfile::tempdir().unwrap();
    let live = scratch.path().join("live");
    fs::create_dir(&live).unwrap();
    let limits = Limits::default();
    let mut session = ProjectSession::create(
        live.join("job.cirproj"),
        Manifest::new("original", "Job", vec!["electronics".into()]),
        limits,
    )
    .unwrap();
    let basis = session.read_set(&[]).unwrap();
    let change = session
        .prepare(
            Command::RegisterAsset {
                entry: AssetEntry {
                    id: "asset".into(),
                    path: ProjectPath::new("asset.bin").unwrap(),
                    media_type: "application/octet-stream".into(),
                    extensions: Default::default(),
                },
                bytes: Box::new(Cursor::new(b"project bytes")),
            },
            &basis,
        )
        .unwrap();
    session.execute(change, &CodecRegistry::new()).unwrap();
    let duplicate = scratch.path().join("duplicate");
    let result = session
        .duplicate_project("copy", &duplicate, scratch.path())
        .unwrap();
    assert_eq!(session.manifest().project_id, "original");
    assert_eq!(result.session.manifest().project_id, "copy");
    assert_eq!(result.session.manifest().assets[0].id, "asset");
    assert_eq!(
        fs::read(duplicate.join("asset.bin")).unwrap(),
        b"project bytes"
    );
    assert!(
        session
            .reopen_relocated(duplicate.join("project.cirproj"))
            .is_err()
    );
    let relocated = scratch.path().join("relocated");
    fs::rename(&live, &relocated).unwrap();
    let reopened = session
        .reopen_relocated(relocated.join("job.cirproj"))
        .unwrap();
    assert_eq!(reopened.manifest().project_id, "original");
    assert_ne!(reopened.revision().session(), session.revision().session());
}

#[test]
fn candidate_format_schematic_round_trips_through_manager_snapshot() {
    use cirnet_project_manager::format::{Document, DocumentEntry};
    use serde_json::json;

    let scratch = tempfile::tempdir().unwrap();
    let live = scratch.path().join("live");
    fs::create_dir(&live).unwrap();
    let limits = Limits::default();
    let mut session = ProjectSession::create(
        live.join("job.cirproj"),
        Manifest::new("snapshot", "Job", vec!["electronics".into()]),
        limits,
    )
    .unwrap();
    let registry = CodecRegistry::new();
    let entry = DocumentEntry {
        id: "drawing".into(),
        kind: "schematic".into(),
        schema_version: "cirnet-schematic-1.0".into(),
        path: ProjectPath::new("drawings/main.cirsch").unwrap(),
        title: Some("Drawing".into()),
        links: vec![],
        extensions: Default::default(),
    };
    let bytes = Document::new(
        &entry,
        json!({
            "sheets":[{"id":"root","name":"Main"}],"instances":[],"points":[],
            "nets":[],"wires":[],"extensions":{"example.marker":"round-trip"}
        }),
    )
    .to_bytes(&limits)
    .unwrap();
    let basis = session.read_set(&[]).unwrap();
    let command = session
        .prepare(
            Command::RegisterDocument {
                entry,
                bytes: Box::new(Cursor::new(bytes.clone())),
            },
            &basis,
        )
        .unwrap();
    session.execute(command, &registry).unwrap();
    assert!(
        session
            .inspect_document("drawing", &registry)
            .unwrap()
            .writable
    );
    {
        let context = session
            .read_projection_context(&["drawing"], 16384)
            .unwrap();
        assert_eq!(context.manifest(), session.manifest());
        assert_eq!(context.roots(), ["drawing"]);
        assert_eq!(context.document("drawing").unwrap().bytes, bytes);
        assert_eq!(context.resource_revisions().len(), 1);
        assert!(session.read_projection_context(&["drawing"], 0).is_err());
    }
    let drawing_path = live.join("drawings/main.cirsch");
    let mut future = serde_json::from_slice::<serde_json::Value>(&bytes).unwrap();
    future["format_version"] = json!("99.0");
    fs::write(&drawing_path, serde_json::to_vec(&future).unwrap()).unwrap();
    assert!(matches!(
        session.read_projection_context(&["drawing"], 16384),
        Err(cirnet_project_manager::Error::UnsupportedRepresentation(id)) if id == "drawing"
    ));
    fs::write(&drawing_path, &bytes).unwrap();
    let retained = session
        .capture_snapshot(scratch.path().join("revision.cirpkg"))
        .unwrap();
    let imported = retained
        .snapshot
        .restore(scratch.path().join("restored"), scratch.path())
        .unwrap();
    assert_eq!(
        imported.session.read_document("drawing").unwrap().bytes,
        bytes
    );
}
