use cirnet_project_manager::{
    Command, ProjectSession, Registration,
    format::{
        AssetEntry, CodecRegistry, Digest, Document, DocumentEntry, Limits, Link, Manifest,
        ProjectPath, Relationship,
    },
};
use serde_json::{Value, json};
use std::{io::Cursor, path::Path};

pub const GEOMETRY: &[u8] = b"synthetic exact geometry bytes";

pub fn populate(path: &Path) -> ProjectSession {
    let limits = Limits::default();
    let mut session = ProjectSession::create(
        path,
        Manifest::new("fixture", "Authored project", vec!["electronics".into()]),
        limits,
    )
    .unwrap();
    let entry = |id: &str, extension: &str, links| DocumentEntry {
        id: id.into(),
        kind: id.into(),
        schema_version: format!("cirnet-{id}-1.1"),
        path: ProjectPath::new(format!("{id}.{extension}")).unwrap(),
        title: None,
        links,
        extensions: Default::default(),
    };
    let geometry = AssetEntry {
        id: "geometry".into(),
        path: ProjectPath::new("model.glb").unwrap(),
        media_type: "model/gltf-binary".into(),
        extensions: Default::default(),
    };
    let artwork = json!({"resource":"geometry","sha256":Digest::of(GEOMETRY)});
    let use_library = link(Relationship::Library, "library");
    let library = entry(
        "library",
        "cirlib",
        vec![link(Relationship::Dependency, "geometry")],
    );
    let library_bytes = encode(
        &library,
        json!({
            "library":{"namespace":"lab.example","version":"r1","name":"Test library",
                "symbols":[{"id":"part","artwork":artwork,"units":[
                    {"id":"main","pins":[{"id":"left","at_nm":[0,0]},{"id":"right","at_nm":[100,0]},{"id":"sense","at_nm":[200,0]}]},
                    {"id":"secondary","pins":[{"id":"aux","at_nm":[0,0]}]}
                ]}],
                "footprints":[{"id":"radial","pads":[{"id":"1","at_nm":[0,0]}]}],
                "components":[{"id":"part","revision":"r1","name":"Bench part",
                    "pins":[{"id":"io","function":"bidirectional"},{"id":"passive","function":"passive"},{"id":"sense","function":"input"}],
                    "variants":[{"id":"default","units":[
                        {"symbol":"part","unit":"main","pins":[{"symbol_pin":"left","logical_pin":"io"},{"symbol_pin":"right","logical_pin":"passive"},{"symbol_pin":"sense","logical_pin":"sense"}]},
                        {"symbol":"part","unit":"secondary","pins":[{"symbol_pin":"aux","logical_pin":"passive"}]}
                    ],"package":{"footprint":"radial","terminals":[{"id":"lead","logical_pin":"io"}],
                        "pads":[{"pad":"1","terminal":"lead"}]}}]
                }]},
            "ports":[{"component":"part","revision":"r1","ports":[{"pin":"io","direction":"inout","width":1,"domain":"digital"},{"pin":"sense","direction":"input","width":1,"domain":"digital"}]}],
            "controls":[{"component":"part","revision":"r1","controls":[{"id":"enable","width":1}]}],
            "boards":[{"id":"board","revision":"b1","contacts":[{"id":"A1","position_mm":[0,0,0]},
                {"id":"A2","position_mm":[2.54,0,0]},{"id":"B1","position_mm":[0,2.54,0]}],
                "nodes":[{"id":"rail","contacts":["A1","A2"]}]}],
            "packages":[{"id":"radial","revision":"p1","component":"part","component_revision":"r1","variant":"default","geometry":artwork}],
            "mechanics":[{"id":"flex","revision":"m1","component":"part","component_revision":"r1","variant":"default",
                "package":"radial","package_revision":"p1","geometry_revision":"g1","max_controls":2,"geometry":artwork,
                "exits":[{"terminal":"lead","position_mm":[0,0,0],"direction":[0,-1,0]}]}]
        }),
        &limits,
    );
    let library_reference = json!({
        "library":{"resource":"library","sha256":Digest::of(&library_bytes)},
        "version":"r1"
    });
    let component =
        json!({"library":library_reference,"component":"part","revision":"r1","variant":"default"});
    let schematic = entry("schematic", "cirsch", vec![use_library.clone()]);
    let schematic_bytes = encode(
        &schematic,
        json!({
            "schematic":{
                "sheets":[{"id":"root","name":"Main"},{"id":"child","name":"Board","parent":"root"}],
                "instances":[
                    {"id":"source","reference":"U1","component":component,"units":[
                        {"id":"main","sheet":"root","symbol":"part","unit":"main","position_nm":[9007199254740993i64,0],"orientation":"90"},
                        {"id":"aux","sheet":"root","symbol":"part","unit":"secondary","position_nm":[0,0],"orientation":"0"}
                    ]},
                    {"id":"sink","reference":"U2","component":component,"units":[
                        {"id":"main","sheet":"child","symbol":"part","unit":"main","position_nm":[0,100],"orientation":"0"}
                    ]}
                ],
                "points":[
                    {"id":"upstream","sheet":"root","position_nm":[0,0],"kind":"pin",
                        "pin":{"instance":"source","placement":"main","symbol_pin":"left","logical_pin":"io"}},
                    {"id":"branch","sheet":"root","position_nm":[0,0],"kind":"pin",
                        "pin":{"instance":"source","placement":"aux","symbol_pin":"aux","logical_pin":"passive"}},
                    {"id":"downstream","sheet":"child","position_nm":[0,100],"kind":"pin",
                        "pin":{"instance":"sink","placement":"main","symbol_pin":"right","logical_pin":"passive"}},
                    {"id":"parent","sheet":"root","position_nm":[1,0],"kind":"port"},
                    {"id":"child","sheet":"child","position_nm":[1,0],"kind":"port"}
                ],
                "ports":[{"id":"parent","point":"parent","name":"signal"},{"id":"child","point":"child","name":"signal","parent_port":"parent"}],
                "nets":[{"id":"signal","points":["upstream","branch","downstream","parent","child"]}],"wires":[],
                "buses":[{"id":"bundle","members":[{"index":0,"net":"signal"}]}],
                "extensions":{"example.precision":9007199254740993i64}
            },
            "memory":[{"instance":"source","slot":"image","word_bits":64,"depth":2,"words":["0","ffffffffffffffff"]}],
            "initial_inputs":[{"instance":"sink","pin":"sense","value":"high"}],
            "initial_controls":[{"instance":"source","control":"enable","value":"1"}],
            "net_domains":[{"net":"signal","domain":"digital"}]
        }),
        &limits,
    );
    let assembly = entry(
        "assembly",
        "cir3d",
        vec![use_library, link(Relationship::Reference, "schematic")],
    );
    let transform = json!({"translation_mm":[0,0,0],"rotation_xyzw":[0,0,0,1],"scale":[1,1,1]});
    let assembly_bytes = encode(
        &assembly,
        json!({
            "assembly":{"name":"Bench","instances":[{"id":"board","transform":transform},
                {"id":"part","parent":"board","transform":transform,"schematic":{
                    "document":{"resource":"schematic","sha256":Digest::of(&schematic_bytes)},"instance":"source"
                }}]},
            "boards":[{"instance":"board","board":{"library":library_reference,"board":"board","revision":"b1"}}],
            "parts":[{"instance":"part","component":component,"package":"radial","package_revision":"p1",
                "profile":"flex","profile_revision":"m1","geometry_revision":"g1"}],
            "mounts":[{"instance":"part","board":"board","mode":"flexible","contacts":[{"terminal":"lead","contact":"A1"}],
                "leads":[{"terminal":"lead","control_points_mm":[[0,1,0],[0,2,0]]}]}],
            "jumpers":[{"id":"J1","start":{"board":"board","contact":"A2"},"end":{"board":"board","contact":"B1"}}]
        }),
        &limits,
    );
    let empty = session.read_set(&[]).unwrap();
    let mut entries = vec![Registration::Asset {
        entry: geometry,
        bytes: Box::new(Cursor::new(GEOMETRY)),
    }];
    entries.extend(
        [
            (library, library_bytes),
            (schematic, schematic_bytes),
            (assembly, assembly_bytes),
        ]
        .into_iter()
        .map(|(entry, bytes)| Registration::Document {
            entry,
            bytes: Box::new(Cursor::new(bytes)),
        }),
    );
    let setup = session
        .prepare(Command::RegisterBatch { entries }, &empty)
        .unwrap();
    session.execute(setup, &CodecRegistry::new()).unwrap();
    session
}

fn encode(entry: &DocumentEntry, payload: Value, limits: &Limits) -> Vec<u8> {
    Document::new(entry, payload).to_bytes(limits).unwrap()
}

fn link(relationship: Relationship, target: &str) -> Link {
    Link {
        relationship,
        target: target.into(),
    }
}
