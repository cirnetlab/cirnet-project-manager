use cirnet_project_manager::{
    DocumentRepresentation, EngineeringProject, ResourceCapability,
    format::{
        CAD_MANIFEST_FORMAT_VERSION, DocumentCapabilities, DocumentEntry, Limits, Manifest,
        ProjectPath,
    },
    tree::{NodeId, ProjectTree, TreeFilter},
};

fn cad_entry() -> DocumentEntry {
    let mut entry = DocumentEntry {
        id: "housing".into(),
        kind: "cad".into(),
        schema_version: "design.1".into(),
        path: ProjectPath::new("models/housing.circad").unwrap(),
        title: Some("Housing".into()),
        links: vec![],
        extensions: Default::default(),
    };
    entry.declare_cad_container();
    entry
}

#[test]
fn registered_cad_has_a_logical_node_that_requires_byte_inspection() {
    let mut manifest = Manifest::new("cad", "CAD project", vec!["mechanical".into()]);
    manifest.format_version = CAD_MANIFEST_FORMAT_VERSION.into();
    manifest.documents.push(cad_entry());

    let view = EngineeringProject::new(&manifest, &Limits::default()).unwrap();
    let mut tree = ProjectTree::new(&view);
    let housing = NodeId::Resource("housing".into());
    assert_eq!(
        tree.children(&NodeId::Group(vec!["CAD Models".into()])),
        std::slice::from_ref(&housing)
    );
    let node = tree.node(&view, &housing).unwrap();
    assert_eq!(node.capability, ResourceCapability::InspectionRequired);
    assert_eq!(
        node.representation,
        Some(DocumentRepresentation::CadContainer)
    );
    assert_eq!(node.label, "Housing");
    assert_eq!(
        tree.search(
            &view,
            "",
            TreeFilter {
                representation: Some(DocumentRepresentation::CadContainer),
                ..Default::default()
            }
        ),
        std::slice::from_ref(&housing)
    );

    struct UnexpectedProvider;

    impl cirnet_project_manager::tree::DomainTreeProvider for UnexpectedProvider {
        fn children(
            &self,
            _: &DocumentEntry,
            _: Option<&str>,
            _: usize,
        ) -> cirnet_project_manager::format::Result<Vec<cirnet_project_manager::tree::DomainObject>>
        {
            panic!("uninspected CAD must not request domain objects");
        }
    }

    assert!(
        tree.domain_children(&view, &housing, &UnexpectedProvider)
            .unwrap()
            .is_empty()
    );
    assert!(tree.set_inspection(
        &view,
        "housing",
        DocumentCapabilities {
            structural_read: true,
            domain_support: false,
            byte_preservation: true,
            writable: false,
            migratable: false,
        }
    ));
    assert!(
        tree.domain_children(&view, &housing, &UnexpectedProvider)
            .unwrap()
            .is_empty()
    );
}

#[test]
fn legacy_profile_keeps_preexisting_cad_extension_data() {
    let mut manifest = Manifest::new("cad", "Legacy project", vec!["mechanical".into()]);
    manifest.documents.push(cad_entry());
    let view = EngineeringProject::new(&manifest, &Limits::default()).unwrap();
    let resource = view.graph().get("housing").unwrap();
    assert_eq!(
        view.resource_representation(resource),
        DocumentRepresentation::UnsupportedCadContainer
    );
    assert_eq!(
        EngineeringProject::representation(resource),
        DocumentRepresentation::UnsupportedCadContainer
    );
    let tree = ProjectTree::new(&view);
    let node = tree
        .node(&view, &NodeId::Resource("housing".into()))
        .unwrap();
    assert_eq!(node.capability, ResourceCapability::Unsupported);
}

#[cfg(feature = "native")]
mod native {
    use super::*;
    use cirnet_project_manager::{
        Command, Error as ManagerError, ProjectSession, Registration,
        command::CommandOutcome,
        format::{
            AssetEntry, CodecKey, CodecRegistration, CodecRegistry, Digest, Document, DocumentKind,
            EnvelopeVersion, Error, Link, MANIFEST_FORMAT_VERSION, Relationship, Resource,
            cad::{self, BlobRef, BlobSource, CadDesign, CadLimits, CadReader, CadSchema},
            document::{CadCodecKey, CadCodecRegistration, CadMigration, CadReadSeek},
            package::Compression,
            transaction::{
                ChangeSet, PublicationStatus, RecoveryRequirement, RecoveryState, ResourceWrite,
                WriteMode,
            },
        },
        tree::TreeCodecContext,
    };
    use std::{
        fs::{self, File},
        io::{Cursor, SeekFrom},
        ops::ControlFlow,
    };

    const SCHEMA_FORMAT: &str = "fixture.design";
    const DESIGN: &[u8] =
        br#"{"features":[{"id":"base","length":1.12345678901234567890}],"ownerData":{"unknown":true}}"#;

    fn container(limits: &Limits, document: &[u8], blob: &[u8]) -> Vec<u8> {
        versioned_container(limits, &cad_entry().schema_version, document, blob)
    }

    fn versioned_container(
        limits: &Limits,
        version: &str,
        document: &[u8],
        blob: &[u8],
    ) -> Vec<u8> {
        cad::write(
            Cursor::new(Vec::new()),
            CadDesign {
                schema: &CadSchema {
                    format: SCHEMA_FORMAT.into(),
                    version: version.into(),
                },
                document,
                blobs: &mut [BlobSource {
                    reference: BlobRef {
                        sha256: Digest::of(blob),
                        encoding: "brep-v1".into(),
                        bytes: blob.len() as u64,
                    },
                    bytes: &mut Cursor::new(blob),
                }],
                caches: &mut [],
            },
            &CadLimits::from(limits),
        )
        .unwrap()
        .into_inner()
    }

    fn codecs() -> CodecRegistry {
        let mut registry = CodecRegistry::new();
        registry
            .register_cad(CadCodecRegistration {
                key: CadCodecKey {
                    container_version: cad::CONTAINER_VERSION.into(),
                    schema_format: SCHEMA_FORMAT.into(),
                    schema_version: cad_entry().schema_version,
                },
                validate: |entry: &DocumentEntry, source: &mut dyn CadReadSeek| {
                    let reader = CadReader::open(source, &CadLimits::default())?;
                    if entry.kind == "cad" && reader.document_bytes().is_some() {
                        Ok(())
                    } else {
                        Err(Error::Validation(
                            "synthetic CAD fixture representation".into(),
                        ))
                    }
                },
                writable: true,
                migratable: false,
            })
            .unwrap();
        registry
            .register(CodecRegistration {
                key: CodecKey {
                    kind: DocumentKind::from("assembly"),
                    envelope_version: EnvelopeVersion::V1,
                    schema_version: "placements.1".into(),
                },
                validate: |_, _| Ok(()),
                writable: true,
                migratable: false,
            })
            .unwrap();
        registry
    }

    fn perform(
        session: &mut ProjectSession,
        command: Command<'_>,
        ids: &[&str],
        registry: &CodecRegistry,
    ) -> cirnet_project_manager::Result<CommandOutcome> {
        let basis = session.read_revisions(ids)?;
        let prepared = session.prepare(command, &basis)?;
        session.execute(prepared, registry)
    }

    #[test]
    fn cad_migration_rejects_invalid_source_without_advancing_manager_revision() {
        let temp = tempfile::tempdir().unwrap();
        let limits = Limits::default();
        let source = cad_entry();
        let original = container(&limits, DESIGN, b"geometry fixture");
        let mut manifest = Manifest::new("cad", "Migration fixture", vec!["mechanical".into()]);
        manifest.format_version = CAD_MANIFEST_FORMAT_VERSION.into();
        let mut session =
            ProjectSession::create(temp.path().join("Lab.cirproj"), manifest, limits).unwrap();
        perform(
            &mut session,
            Command::RegisterDocument {
                entry: source.clone(),
                bytes: Box::new(original.as_slice()),
            },
            &[],
            &codecs(),
        )
        .unwrap();
        let basis = session.read_revisions(&[&source.id]).unwrap();
        let revision = session.revision().clone();
        let manifest_revision = session.content_revision().clone();
        let history_count = session.history().count();
        let target = DocumentEntry {
            schema_version: "design.2".into(),
            path: ProjectPath::new("models/migrated.circad").unwrap(),
            ..source.clone()
        };
        let proposed =
            versioned_container(&limits, &target.schema_version, DESIGN, b"geometry fixture");
        let key = |entry: &DocumentEntry| CadCodecKey {
            container_version: cad::CONTAINER_VERSION.into(),
            schema_format: SCHEMA_FORMAT.into(),
            schema_version: entry.schema_version.clone(),
        };
        let mut registry = CodecRegistry::new();
        registry
            .register_cad(CadCodecRegistration {
                key: key(&source),
                validate: |_, input| {
                    let candidate = CadReader::open(input, &CadLimits::default())?;
                    assert_eq!(candidate.document_bytes(), Some(DESIGN));
                    Err(Error::Validation("invalid CAD migration source".into()))
                },
                writable: false,
                migratable: true,
            })
            .unwrap();
        registry
            .register_cad(CadCodecRegistration {
                key: key(&target),
                validate: |_, _| Ok(()),
                writable: true,
                migratable: false,
            })
            .unwrap();
        registry
            .register_cad_migration(CadMigration {
                source: key(&source),
                target: key(&target),
                validate_transition: |_, _, _, _| Ok(()),
            })
            .unwrap();

        let mut next = session.manifest().clone();
        next.documents[0] = target.clone();
        let mut changes = ChangeSet::new(manifest_revision.clone());
        changes.set_manifest(next);
        changes.write(ResourceWrite::new(
            &source.id,
            target.path.clone(),
            WriteMode::Migrate,
            proposed.as_slice(),
        ));
        let error = session
            .apply_changes_report(changes, &basis, &registry)
            .unwrap_err();
        let ManagerError::Transaction(rejected) = error else {
            panic!("expected a transaction rejection, got {error:?}");
        };
        assert!(
            matches!(rejected.cause, Error::Validation(message) if message == "invalid CAD migration source")
        );
        assert_eq!(rejected.recovery, RecoveryRequirement::Clean);
        assert_eq!(session.revision(), &revision);
        assert_eq!(session.content_revision(), &manifest_revision);
        assert_eq!(session.history().count(), history_count);
        assert_eq!(
            session.manifest().documents.as_slice(),
            std::slice::from_ref(&source)
        );
        assert_eq!(session.inspect_recovery().unwrap(), RecoveryState::Clean);
        assert_eq!(
            fs::read(temp.path().join(source.path.as_path())).unwrap(),
            original
        );
        assert!(!temp.path().join(target.path.as_path()).exists());
    }

    #[test]
    fn native_cad_lifecycle_streams_a_large_document_with_stable_assembly_references() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let limits = Limits::default();
        let geometry = vec![0x5a; limits.max_json_bytes as usize + 4096];
        let first = container(&limits, DESIGN, &geometry);
        let revision = Digest::of(&first);
        assert!(first.len() as u64 > limits.max_json_bytes);
        let mut manifest = Manifest::new("cad", "CAD fixture", vec!["mechanical".into()]);
        manifest.format_version = CAD_MANIFEST_FORMAT_VERSION.into();
        let mut session =
            ProjectSession::create(root.join("Lab.cirproj"), manifest, limits).unwrap();
        let mut tree = ProjectTree::new(&session.view().unwrap());
        let cad = cad_entry();
        let opaque = CodecRegistry::new();
        let owner = codecs();
        let owner_context = TreeCodecContext::new(&owner);
        let opaque_context = TreeCodecContext::new(&opaque);

        assert!(
            perform(
                &mut session,
                Command::RegisterDocument {
                    entry: cad.clone(),
                    bytes: Box::new(Cursor::new(&first)),
                },
                &[],
                &opaque,
            )
            .is_err()
        );
        assert_eq!(session.revision().sequence(), 0);

        let model_link = Link {
            relationship: Relationship::Dependency,
            target: cad.id.clone(),
        };
        let assembly = DocumentEntry {
            id: "assembly".into(),
            kind: "assembly".into(),
            schema_version: "placements.1".into(),
            path: ProjectPath::new("placements.cir3d").unwrap(),
            title: None,
            links: vec![model_link.clone()],
            extensions: Default::default(),
        };
        let assembly_bytes = Document::new(
            &assembly,
            serde_json::json!({"instances":[{"model": cad.id, "transform": [0, 0, 0]}]}),
        )
        .to_bytes(&limits)
        .unwrap();
        let outcome = perform(
            &mut session,
            Command::RegisterBatch {
                entries: vec![
                    Registration::Document {
                        entry: cad.clone(),
                        bytes: Box::new(Cursor::new(&first)),
                    },
                    Registration::Document {
                        entry: assembly.clone(),
                        bytes: Box::new(Cursor::new(assembly_bytes)),
                    },
                ],
            },
            &[],
            &owner,
        )
        .unwrap();
        assert_eq!(outcome.storage.publication, PublicationStatus::Published);
        let view = session.view().unwrap();
        tree.refresh_outcome(&view, &outcome).unwrap();
        assert_eq!(
            view.graph().resolve(&model_link).unwrap(),
            Resource::Document(&cad)
        );
        assert_eq!(
            view.graph().dependency_closure(&assembly.id).unwrap()[0].id(),
            cad.id
        );
        let node = NodeId::Resource(cad.id.clone());
        assert_eq!(tree.node(&view, &node).unwrap().dependents, 1);

        let basis = session.read_revisions(&[&cad.id]).unwrap();
        assert!(basis.document(&cad.id).is_none());
        assert_eq!(basis.resource_revision(&cad.id), Some(&revision));
        assert!(
            session
                .read_set_with_buffer_limit(&[&cad.id], limits.max_json_bytes)
                .is_err()
        );
        assert_eq!(
            session
                .artifact_reference(&cad.id)
                .unwrap()
                .content_revision(),
            &revision
        );
        let capabilities = tree
            .observe_cad_document(&session, &basis, &cad.id, &opaque_context)
            .unwrap();
        assert!(capabilities.structural_read && capabilities.byte_preservation);
        assert!(!capabilities.domain_support && !capabilities.writable);
        assert_eq!(
            session.inspect_document(&cad.id, &opaque).unwrap(),
            capabilities
        );
        assert!(session.validate_cad_document(&cad.id, &opaque).is_err());
        assert_eq!(
            tree.node_with_codec(&view, &node, &owner_context)
                .unwrap()
                .capability,
            ResourceCapability::InspectionRequired
        );
        assert!(
            tree.observe_cad_document(&session, &basis, &cad.id, &owner_context)
                .unwrap()
                .writable
        );
        session.validate_cad_document(&cad.id, &owner).unwrap();

        {
            let file = session.open_cad_document(&cad.id).unwrap();
            let mut reader = CadReader::open(file, &CadLimits::from(&limits)).unwrap();
            assert_eq!(reader.document_bytes(), Some(DESIGN));
            let mut copied = Vec::new();
            reader
                .copy_blob(
                    &BlobRef {
                        sha256: Digest::of(&geometry),
                        encoding: "brep-v1".into(),
                        bytes: geometry.len() as u64,
                    },
                    &mut copied,
                )
                .unwrap();
            assert_eq!(copied, geometry);
        }
        assert!(matches!(
            session.prepare(
                Command::DuplicateDocument {
                    source: cad.id.clone(),
                    id: "copy".into(),
                    path: ProjectPath::new("copy.json").unwrap(),
                    title: None,
                },
                &basis,
            ),
            Err(ManagerError::UnsupportedRepresentation(_))
        ));

        let changed = container(
            &limits,
            br#"{"features":[{"id":"base","length":2}]}"#,
            &geometry,
        );
        let saved = perform(
            &mut session,
            Command::SaveDocument {
                id: cad.id.clone(),
                bytes: Box::new(Cursor::new(&changed)),
            },
            &[&cad.id],
            &owner,
        )
        .unwrap();
        let view = session.view().unwrap();
        tree.refresh_outcome(&view, &saved).unwrap();
        assert!(
            tree.observe_cad_document(&session, &basis, &cad.id, &owner_context)
                .is_err()
        );
        let stale = session
            .prepare(
                Command::SaveDocument {
                    id: cad.id.clone(),
                    bytes: Box::new(Cursor::new(&first)),
                },
                &basis,
            )
            .unwrap();
        assert!(matches!(
            session.execute(stale, &owner),
            Err(ManagerError::Format(Error::Conflict(_)))
        ));

        let renamed = perform(
            &mut session,
            Command::RenameDocument {
                id: cad.id.clone(),
                title: Some("Renamed housing".into()),
            },
            &[&cad.id],
            &opaque,
        )
        .unwrap();
        tree.refresh_outcome(&session.view().unwrap(), &renamed)
            .unwrap();
        let destination = ProjectPath::new("moved/enclosure.circad").unwrap();
        let moved = perform(
            &mut session,
            Command::Relocate {
                id: cad.id.clone(),
                path: destination.clone(),
            },
            &[&cad.id],
            &opaque,
        )
        .unwrap();
        let view = session.view().unwrap();
        tree.refresh_outcome(&view, &moved).unwrap();
        assert_eq!(tree.node(&view, &node).unwrap().label, "Renamed housing");
        assert_eq!(
            view.graph().resolve(&model_link).unwrap().path(),
            Some(&destination)
        );
        assert_eq!(fs::read(root.join(destination.as_path())).unwrap(), changed);
        assert_eq!(
            session.read_document(&cad.id).unwrap().revision,
            Digest::of(&changed)
        );

        let package = root.join("Lab.cirpkg");
        session
            .export_package(&package, Compression::Stored)
            .unwrap();
        let mut import =
            ProjectSession::verify_import(File::open(package).unwrap(), root, limits).unwrap();
        let imported = import
            .publish(root.join("imported"), |_| ControlFlow::Continue(()))
            .unwrap()
            .session;
        assert_eq!(
            imported.manifest().format_version,
            CAD_MANIFEST_FORMAT_VERSION
        );
        assert_eq!(imported.read_document(&cad.id).unwrap().bytes, changed);
        assert_eq!(
            imported
                .view()
                .unwrap()
                .graph()
                .resolve(&model_link)
                .unwrap()
                .path(),
            Some(&destination)
        );
        let mut file = imported.open_cad_document(&cad.id).unwrap();
        assert_eq!(
            std::io::Seek::seek(&mut file, SeekFrom::End(0)).unwrap(),
            changed.len() as u64
        );
        assert!(matches!(
            perform(
                &mut session,
                Command::Remove { id: cad.id.clone() },
                &[&cad.id],
                &opaque
            ),
            Err(ManagerError::Referenced(_))
        ));
        assert!(
            perform(
                &mut session,
                Command::Remove {
                    id: assembly.id.clone(),
                },
                &[&assembly.id],
                &opaque,
            )
            .is_err()
        );
        perform(
            &mut session,
            Command::Remove {
                id: assembly.id.clone(),
            },
            &[&assembly.id, &cad.id],
            &opaque,
        )
        .unwrap();
        perform(
            &mut session,
            Command::Remove { id: cad.id.clone() },
            &[&cad.id],
            &opaque,
        )
        .unwrap();
        assert!(session.view().unwrap().graph().get(&cad.id).is_none());
        assert_eq!(session.recover().unwrap().state, RecoveryState::Clean);
    }

    #[test]
    fn promotion_is_explicit_and_preserves_the_asset_identity_and_bytes() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path();
        let limits = Limits::default();
        let bytes = container(&limits, DESIGN, b"synthetic owner bytes");
        let entry = cad_entry();
        let asset = AssetEntry {
            id: entry.id.clone(),
            path: entry.path.clone(),
            media_type: "application/octet-stream".into(),
            extensions: [("fixture.source".into(), serde_json::json!("legacy"))].into(),
        };
        let manifest = Manifest::new("legacy", "Legacy models", vec!["mechanical".into()]);
        let mut session =
            ProjectSession::create(root.join("Lab.cirproj"), manifest, limits).unwrap();
        let registry = CodecRegistry::new();
        let empty_basis = session.read_revisions(&[]).unwrap();
        assert!(matches!(
            session.prepare(
                Command::RegisterDocument {
                    entry: entry.clone(),
                    bytes: Box::new(Cursor::new(&bytes)),
                },
                &empty_basis,
            ),
            Err(ManagerError::UnsupportedRepresentation(_))
        ));
        perform(
            &mut session,
            Command::RegisterAsset {
                entry: asset.clone(),
                bytes: Box::new(Cursor::new(&bytes)),
            },
            &[],
            &registry,
        )
        .unwrap();
        assert_eq!(session.manifest().format_version, MANIFEST_FORMAT_VERSION);
        let mut tree = ProjectTree::new(&session.view().unwrap());
        let node = NodeId::Resource(asset.id.clone());
        assert_eq!(
            tree.node(&session.view().unwrap(), &node)
                .unwrap()
                .capability,
            ResourceCapability::Unsupported
        );
        assert!(matches!(
            session.open_cad_document(&asset.id),
            Err(ManagerError::NotDocument(_))
        ));
        assert!(
            perform(
                &mut session,
                Command::PromoteCadAsset {
                    entry: entry.clone()
                },
                &[],
                &registry,
            )
            .is_err()
        );

        let mut wrong = entry.clone();
        wrong.path = ProjectPath::new("wrong.circad").unwrap();
        assert!(
            perform(
                &mut session,
                Command::PromoteCadAsset { entry: wrong },
                &[&entry.id],
                &registry,
            )
            .is_err()
        );
        assert_eq!(session.manifest().format_version, MANIFEST_FORMAT_VERSION);

        let outcome = perform(
            &mut session,
            Command::PromoteCadAsset {
                entry: entry.clone(),
            },
            &[&entry.id],
            &registry,
        )
        .unwrap();
        let view = session.view().unwrap();
        tree.refresh_outcome(&view, &outcome).unwrap();
        assert_eq!(view.manifest().format_version, CAD_MANIFEST_FORMAT_VERSION);
        assert!(view.manifest().assets.is_empty());
        let Resource::Document(promoted) = view.graph().get(&entry.id).unwrap() else {
            panic!("promotion must change the registered role");
        };
        assert_eq!(promoted.path, asset.path);
        assert_eq!(
            promoted.extensions.get("fixture.source"),
            asset.extensions.get("fixture.source")
        );
        let basis = session.read_set(&[&entry.id]).unwrap();
        assert_eq!(basis.document(&entry.id).unwrap().bytes, bytes);
        let context = TreeCodecContext::new(&registry);
        let capabilities = tree
            .observe_document(&view, &basis, &entry.id, &context)
            .unwrap();
        assert!(capabilities.structural_read && !capabilities.writable);
        assert_eq!(
            tree.node_with_codec(&view, &node, &context)
                .unwrap()
                .capability,
            ResourceCapability::Inspected(capabilities)
        );
    }
}
