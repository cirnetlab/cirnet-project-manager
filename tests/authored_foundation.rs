#![cfg(feature = "native")]

#[path = "support/authored_project.rs"]
mod authored_project;

use cirnet_project_manager::{
    Command, ProjectSession,
    format::{
        CodecRegistry, Digest, DocumentRead, Error, Limits, ProjectPath, decode_document,
        engineering::EngineeringDocument,
        package::Compression,
        transaction::{ChangeSet, ResourceWrite, WriteMode},
    },
    tree::{NodeId, ProjectTree, TreeFilter},
};
use serde_json::json;
use std::{fs, io::Cursor, ops::ControlFlow};

#[test]
fn coordinates_revisions_and_preserves_a_five_format_project() {
    let scratch = tempfile::tempdir().unwrap();
    let live = scratch.path().join("working");
    fs::create_dir(&live).unwrap();
    let manifest_path = live.join("fixture.cirproj");
    let mut session = authored_project::populate(&manifest_path);
    let codecs = CodecRegistry::new();
    let mut tree = ProjectTree::new(&session.view().unwrap());
    let old = session
        .read_set(&["library", "schematic", "assembly", "geometry"])
        .unwrap();
    let archive = scratch.path().join("historical.cirpkg");
    let snapshot = session.capture_snapshot(&archive).unwrap();
    let before = session.revision().clone();

    let (entries, mut documents) = {
        let selected = session
            .read_projection_context(&["assembly"], 32 * 1024)
            .unwrap();
        assert_eq!(selected.resource_revisions().len(), 4);
        assert!(selected.document("geometry").is_none());
        assert_eq!(selected.roots(), ["assembly"]);
        let mut entries = Vec::new();
        let mut documents = Vec::new();
        for id in ["library", "schematic", "assembly"] {
            let (entry, snapshot) = selected
                .engineering_documents()
                .find(|(entry, _)| entry.id == id)
                .unwrap();
            entries.push(entry.clone());
            assert!(session.inspect_document(id, &codecs).unwrap().writable);
            let DocumentRead::Envelope(document) =
                decode_document(entry, &snapshot.bytes, session.limits()).unwrap()
            else {
                panic!("engineering envelope");
            };
            documents.push(document);
        }
        let drawing = selected.document("schematic").unwrap();
        let (typed, _) =
            EngineeringDocument::decode(&entries[1], &drawing.bytes, session.limits()).unwrap();
        let EngineeringDocument::AuthoredSchematic(typed) = typed else {
            panic!("authored schematic");
        };
        assert_eq!(
            typed
                .schematic
                .netlist()
                .unwrap()
                .values()
                .next()
                .unwrap()
                .len(),
            3
        );
        (entries, documents)
    };

    documents[0].payload["library"]["version"] = json!("r2");
    let library = documents[0].to_bytes(session.limits()).unwrap();
    let library_sha = json!(Digest::of(&library));
    let mut uncoordinated = ChangeSet::new(session.content_revision().clone());
    uncoordinated.write(ResourceWrite::new(
        "library",
        entries[0].path.clone(),
        WriteMode::Replace,
        Cursor::new(&library),
    ));
    assert!(session.apply_changes(uncoordinated, &old, &codecs).is_err());
    assert_eq!(session.revision(), &before);
    for instance in documents[1].payload["schematic"]["instances"]
        .as_array_mut()
        .unwrap()
    {
        instance["component"]["library"]["library"]["sha256"] = library_sha.clone();
        instance["component"]["library"]["version"] = json!("r2");
    }
    let schematic = documents[1].to_bytes(session.limits()).unwrap();
    documents[2].payload["assembly"]["instances"][1]["schematic"]["document"]["sha256"] =
        json!(Digest::of(&schematic));
    for pointer in ["/boards/0/board/library", "/parts/0/component/library"] {
        let reference = documents[2].payload.pointer_mut(pointer).unwrap();
        reference["library"]["sha256"] = library_sha.clone();
        reference["version"] = json!("r2");
    }
    let assembly = documents[2].to_bytes(session.limits()).unwrap();
    documents[2].payload["mounts"][0]["contacts"][0]["contact"] = json!("missing");
    let invalid = documents[2].to_bytes(session.limits()).unwrap();
    let previous_manifest = session.manifest().clone();
    let build_change = |assembly| {
        let mut change = ChangeSet::new(old.manifest_revision().clone());
        let mut next = previous_manifest.clone();
        for (entry, bytes) in entries.iter().zip([&library, &schematic, assembly]) {
            let registered = next
                .documents
                .iter_mut()
                .find(|row| row.id == entry.id)
                .unwrap();
            registered.path = ProjectPath::new(format!("r2-{}", entry.path)).unwrap();
            change.write(ResourceWrite::new(
                entry.id.as_str(),
                registered.path.clone(),
                WriteMode::Replace,
                Cursor::new(bytes),
            ));
        }
        change.set_manifest(next);
        change
    };
    assert!(
        session
            .apply_changes(build_change(&invalid), &old, &codecs)
            .is_err()
    );
    assert_eq!(session.revision(), &before);
    let outcome = session
        .apply_changes(build_change(&assembly), &old, &codecs)
        .unwrap();
    tree.refresh_outcome(&session.view().unwrap(), &outcome)
        .unwrap();
    assert!(session.validate_read_set(&old).is_err());

    for command in [
        Command::RenameDocument {
            id: "assembly".into(),
            title: Some("Bench placement".into()),
        },
        Command::Relocate {
            id: "assembly".into(),
            path: ProjectPath::new("bench.cir3d").unwrap(),
        },
        Command::DuplicateDocument {
            source: "assembly".into(),
            id: "alternate".into(),
            path: ProjectPath::new("alternate.cir3d").unwrap(),
            title: None,
        },
    ] {
        let basis = session
            .read_set(&["assembly", "schematic", "library", "geometry"])
            .unwrap();
        let prepared = session.prepare(command, &basis).unwrap();
        let outcome = session.execute(prepared, &codecs).unwrap();
        let view = session.view().unwrap();
        tree.refresh_outcome(&view, &outcome).unwrap();
        let full = ProjectTree::new(&view);
        for query in ["assembly", "bench", "alternate"] {
            assert_eq!(
                tree.search(&view, query, TreeFilter::default()),
                full.search(&view, query, TreeFilter::default())
            );
        }
        assert!(
            tree.node(&view, &NodeId::Resource("assembly".into()))
                .is_some()
        );
    }

    let catalog = session
        .manifest()
        .documents
        .iter()
        .find(|entry| entry.id == "library")
        .unwrap();
    let catalog_path = live.join(catalog.path.as_path());
    fs::write(&catalog_path, b"wrong revision").unwrap();
    assert!(
        session
            .read_projection_context(&["assembly"], 32768)
            .is_err()
    );
    fs::write(catalog_path, library).unwrap();
    let geometry = live.join("model.glb");
    fs::rename(&geometry, live.join("missing")).unwrap();
    assert!(
        session
            .read_projection_context(&["assembly"], 32768)
            .is_err()
    );
    fs::rename(live.join("missing"), &geometry).unwrap();

    let output = scratch.path().join("working.cirpkg");
    session
        .export_package(&output, Compression::Stored)
        .unwrap();
    let archive_bytes = fs::read(output).unwrap();
    assert!(ProjectSession::verify_package(Cursor::new(&archive_bytes), Limits::default()).is_ok());
    let mut import = ProjectSession::verify_import(
        Cursor::new(&archive_bytes),
        scratch.path(),
        Limits::default(),
    )
    .unwrap();
    let destination = scratch.path().join("imported");
    import
        .publish(&destination, |_| ControlFlow::Continue(()))
        .unwrap();
    let opened =
        ProjectSession::open(destination.join("project.cirproj"), Limits::default()).unwrap();
    assert_eq!(opened.read_document("assembly").unwrap().bytes, assembly);
    assert_eq!(
        fs::read(destination.join("model.glb")).unwrap(),
        authored_project::GEOMETRY
    );
    assert_eq!(opened.read_document("schematic").unwrap().bytes, schematic);
    assert!(
        opened
            .read_projection_context(&["alternate"], 32768)
            .is_ok()
    );
    let restored = snapshot
        .snapshot
        .restore(scratch.path().join("restored"), scratch.path())
        .unwrap();
    assert_eq!(
        restored.session.read_document("schematic").unwrap().bytes,
        old.document("schematic").unwrap().bytes
    );
    fs::write(archive, b"corrupt").unwrap();
    assert!(matches!(
        snapshot
            .snapshot
            .restore(scratch.path().join("rejected"), scratch.path()),
        Err(cirnet_project_manager::Error::Format(Error::Integrity(_)))
    ));
}
