use cirnet_project_manager::{
    Command, ProjectSession,
    format::{
        AssetEntry, CodecKey, CodecRegistration, CodecRegistry, Document, DocumentEntry,
        DocumentKind, EnvelopeVersion, Limits, Manifest, ProjectPath,
        package::Compression,
        transaction::{PublicationStatus, TransactionOutcome},
    },
    tree::{ProjectTree, TreeFilter},
};
use serde_json::json;
use std::{
    fs::{self, File},
    hint::black_box,
    io::{Cursor, Write},
    path::{Path, PathBuf},
    time::Instant,
};

const SAMPLES: usize = 12;
const LOOKUPS: usize = 100_000;
const TRANSFER_SAMPLES: usize = 4;

fn main() {
    let scratch = tempfile::tempdir().expect("benchmark directory");
    println!(
        "CIRNET Project Manager on {}. {} samples after one warm-up. {} logical CPUs.",
        std::env::consts::OS,
        SAMPLES,
        std::thread::available_parallelism().map_or(1, usize::from),
    );
    println!("Stored export, Save As and snapshots: {TRANSFER_SAMPLES} samples after one warm-up.");
    for (docs, asset_mib) in [(20, 1), (200, 8), (1_000, 32)] {
        run(scratch.path(), docs, asset_mib);
    }
}

fn run(scratch: &Path, docs: usize, asset_mib: usize) {
    let limits = Limits::default();
    let file = fixture(scratch, docs, asset_mib, limits);
    let mut session = ProjectSession::open(&file, limits).unwrap();
    let mut registry = CodecRegistry::new();
    registry
        .register(CodecRegistration {
            key: CodecKey {
                kind: DocumentKind::Schematic,
                envelope_version: EnvelopeVersion::V1,
                schema_version: "bench.1".into(),
            },
            validate: |_, _| Ok(()),
            writable: true,
            migratable: false,
        })
        .unwrap();
    let id = "doc-0";
    let keys: Vec<_> = (0..docs).map(|n| format!("doc-{n}")).collect();
    let entry = session.manifest().documents[0].clone();
    let mut tree = ProjectTree::new(&session.view().unwrap());
    let mut times = Samples::default();

    for trial in 0..=SAMPLES {
        let record = trial > 0;
        measure(&mut times.open, record, || {
            ProjectSession::open(&file, limits).unwrap()
        });
        measure(&mut times.projection, record, || {
            ProjectTree::new(&session.view().unwrap())
        });
        let view = session.view().unwrap();
        measure(&mut times.lookup, record, || {
            for n in 0..LOOKUPS {
                black_box(view.graph().get(black_box(&keys[n % docs])));
            }
        });
        measure(&mut times.document_read, record, || {
            session.read_document(id).unwrap()
        });
        measure(&mut times.search, record, || {
            tree.search(&view, "resource", TreeFilter::default())
        });
        measure(&mut times.buffered_read_set, record, || {
            session.read_set(&[id, "model-data"]).unwrap()
        });
        let saves = session.read_set(&[id]).unwrap();
        let change = Document::new(
            &entry,
            json!({"operation": trial + 1, "fixture": "x".repeat(2048)}),
        )
        .to_bytes(&limits)
        .unwrap();
        let saved = measure(&mut times.document_save, record, || {
            let command = session
                .prepare(
                    Command::SaveDocument {
                        id: id.into(),
                        bytes: Box::new(Cursor::new(change)),
                    },
                    &saves,
                )
                .unwrap();
            let outcome = session.execute(command, &registry).unwrap();
            assert_published(&outcome.storage);
            outcome
        });

        tree.refresh_outcome(&session.view().unwrap(), &saved)
            .unwrap();
        let rename = session.read_set(&[id]).unwrap();
        let title = format!("Updated {trial}");
        let renamed = measure(&mut times.metadata_rename, record, || {
            let command = session
                .prepare(
                    Command::RenameDocument {
                        id: id.into(),
                        title: Some(title),
                    },
                    &rename,
                )
                .unwrap();
            let outcome = session.execute(command, &registry).unwrap();
            assert_published(&outcome.storage);
            outcome
        });
        let start = Instant::now();
        let view = session.view().unwrap();
        measure(&mut times.tree_refresh, record, || {
            tree.refresh_outcome(&view, &renamed).unwrap();
        });
        if record {
            times
                .tree_refresh_total
                .push(start.elapsed().as_secs_f64() * 1000.0);
        }
        if trial <= TRANSFER_SAMPLES {
            let bundle = scratch.join(format!("{docs}-export-{trial}.cirpkg"));
            measure(&mut times.export, record, || {
                session
                    .export_package(&bundle, Compression::Stored)
                    .unwrap();
            });
            let destination = scratch.join(format!("{docs}-copy-{trial}"));
            measure(&mut times.save_as, record, || {
                let copy = session.save_as(&destination, scratch).unwrap();
                assert!(copy.warning.is_none());
                black_box(copy.session)
            });
            let snapshot = measure(&mut times.snapshot_capture, record, || {
                let path = scratch.join(format!("{docs}-snapshot-{trial}.cirpkg"));
                session.capture_snapshot(path).unwrap().snapshot
            });
            let restored = scratch.join(format!("{docs}-restore-{trial}"));
            measure(&mut times.snapshot_restore, record, || {
                snapshot.restore(&restored, scratch).unwrap()
            });
        }
    }

    println!(
        "\n{docs} documents, {asset_mib} MiB native asset, {} bytes final manifest",
        fs::metadata(&file).unwrap().len()
    );
    println!(
        "{:<28} {:>10} {:>10} {:>10}",
        "milliseconds", "min", "median", "p95"
    );
    for (label, values) in [
        ("Manifest-first open", times.open),
        ("Graph and tree projection", times.projection),
        ("Indexed lookup x100000", times.lookup),
        ("Lazy document read", times.document_read),
        ("Single-document save", times.document_save),
        ("Metadata rename commit", times.metadata_rename),
        ("Search logical resource labels", times.search),
        ("Buffered read set", times.buffered_read_set),
        ("Refresh one tree resource", times.tree_refresh),
        ("Graph plus tree refresh", times.tree_refresh_total),
        ("Stored package export", times.export),
        ("Save As", times.save_as),
        ("Snapshot capture", times.snapshot_capture),
        ("Snapshot restore", times.snapshot_restore),
    ] {
        summary(label, values);
    }
}

fn fixture(scratch: &Path, docs: usize, asset_mib: usize, limits: Limits) -> PathBuf {
    let root = scratch.join(docs.to_string());
    fs::create_dir(&root).unwrap();
    fs::create_dir(root.join("documents")).unwrap();
    fs::create_dir(root.join("assets")).unwrap();
    let mut manifest = Manifest::new("bench", "Engineering bench", vec!["electronics".into()]);
    for n in 0..docs {
        let (kind, extension) = if n % 4 == 3 {
            ("assembly", "cir3d")
        } else {
            ("schematic", "cirsch")
        };
        let path = ProjectPath::new(format!("documents/doc-{n}.{extension}")).unwrap();
        let entry = DocumentEntry {
            id: format!("doc-{n}"),
            kind: kind.into(),
            schema_version: "bench.1".into(),
            path,
            title: Some(format!("Resource {n}")),
            links: vec![],
            extensions: Default::default(),
        };
        let content = Document::new(&entry, json!({"operation": 0, "fixture": "x".repeat(2048)}))
            .to_bytes(&limits)
            .unwrap();
        fs::write(root.join(entry.path.as_path()), content).unwrap();
        manifest.documents.push(entry);
    }
    let asset = AssetEntry {
        id: "model-data".into(),
        path: ProjectPath::new("assets/model.bin").unwrap(),
        media_type: "application/octet-stream".into(),
        extensions: Default::default(),
    };
    let mut file = File::create(root.join(asset.path.as_path())).unwrap();
    let block = vec![0x6b; 64 * 1024];
    for _ in 0..asset_mib * 16 {
        file.write_all(&block).unwrap();
    }
    drop(file);
    manifest.assets.push(asset);
    let path = root.join("Lab.cirproj");
    ProjectSession::create(&path, manifest, limits).unwrap();
    path
}

fn assert_published(outcome: &TransactionOutcome) {
    assert_eq!(outcome.publication, PublicationStatus::Published);
    assert!(outcome.completion_error.is_none());
    assert!(!outcome.recovery_required);
}

#[derive(Default)]
struct Samples {
    open: Vec<f64>,
    projection: Vec<f64>,
    lookup: Vec<f64>,
    document_read: Vec<f64>,
    document_save: Vec<f64>,
    metadata_rename: Vec<f64>,
    tree_refresh: Vec<f64>,
    tree_refresh_total: Vec<f64>,
    search: Vec<f64>,
    buffered_read_set: Vec<f64>,
    export: Vec<f64>,
    save_as: Vec<f64>,
    snapshot_capture: Vec<f64>,
    snapshot_restore: Vec<f64>,
}

fn measure<T>(samples: &mut Vec<f64>, record: bool, task: impl FnOnce() -> T) -> T {
    let start = Instant::now();
    let measured = black_box(task());
    let milliseconds = start.elapsed().as_secs_f64() * 1000.0;
    if record {
        samples.push(milliseconds);
    }
    measured
}

fn summary(name: &str, mut samples: Vec<f64>) {
    samples.sort_by(f64::total_cmp);
    let middle = samples.len() / 2;
    let median = (samples[middle - 1] + samples[middle]) / 2.0;
    let p95 = (samples.len() * 95).div_ceil(100) - 1;
    println!(
        "{name:<28} {:>10.3} {:>10.3} {:>10.3}",
        samples[0], median, samples[p95]
    );
}
