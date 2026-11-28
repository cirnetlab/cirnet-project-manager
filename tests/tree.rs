use cirnet_project_manager::{
    format::{AssetEntry, DocumentEntry, Limits, Link, Manifest, ProjectPath, Relationship},
    project::{DocumentRepresentation, EngineeringProject, ResourceCapability},
    tree::{
        DomainObject, DomainTreeProvider, NodeId, ProjectTree, ResourceAvailability, TreeFilter,
        TreeHints,
    },
};
use std::cell::Cell;

fn path(value: &str) -> ProjectPath {
    ProjectPath::new(value).unwrap()
}

fn manifest() -> Manifest {
    let mut project = Manifest::new("lab", "Vehicle lab", vec!["electronics".into()]);
    project.documents.push(DocumentEntry {
        id: "controller".into(),
        kind: "schematic".into(),
        schema_version: "owner.1".into(),
        path: path("docs/controller.cirsch"),
        title: Some("Controller".into()),
        links: vec![Link {
            relationship: Relationship::Dependency,
            target: "housing".into(),
        }],
        extensions: Default::default(),
    });
    project.assets.push(AssetEntry {
        id: "housing".into(),
        path: path("models/housing.circad"),
        media_type: "application/octet-stream".into(),
        extensions: Default::default(),
    });
    project
}

#[test]
fn projects_real_content_and_exposes_capabilities_without_opening_files() {
    let project = manifest();
    let view = EngineeringProject::new(&project, &Limits::default()).unwrap();
    let mut tree = ProjectTree::new(&view);
    assert_eq!(tree.children(&tree.root()).len(), 2);
    let housing = NodeId::Resource("housing".into());
    let controller = NodeId::Resource("controller".into());
    let model = tree.node(&view, &housing).unwrap();
    assert_eq!(model.capability, ResourceCapability::Unsupported);
    assert_eq!(
        model.representation,
        Some(DocumentRepresentation::UnsupportedCadContainer)
    );
    assert_eq!(model.dependents, 1);
    assert_eq!(model.availability, ResourceAvailability::Unchecked);
    assert_eq!(tree.node(&view, &controller).unwrap().dependencies, 1);
    assert_eq!(
        tree.node(&view, &controller).unwrap().capability,
        ResourceCapability::InspectionRequired
    );
    assert_eq!(
        tree.search(&view, "CONTROLLER", TreeFilter::default()),
        [controller]
    );
    assert!(tree.set_availability("housing", ResourceAvailability::Missing));
    assert_eq!(
        tree.search(
            &view,
            "",
            TreeFilter {
                availability: Some(ResourceAvailability::Missing),
                ..Default::default()
            }
        ),
        [housing]
    );
}

#[test]
fn portable_rebuild_preserves_stable_ids_and_hint_order() {
    let mut project = manifest();
    let mut hints = TreeHints::new();
    hints
        .set("controller", vec!["Vehicle".into(), "Controls".into()], -10)
        .unwrap();
    hints
        .set("housing", vec!["Vehicle".into(), "Controls".into()], 10)
        .unwrap();
    let view = EngineeringProject::new(&project, &Limits::default()).unwrap();
    let mut tree = ProjectTree::with_hints(&view, hints).unwrap();
    let vehicle = NodeId::Group(vec!["Vehicle".into()]);
    let controls = NodeId::Group(vec!["Vehicle".into(), "Controls".into()]);
    let controller = NodeId::Resource("controller".into());
    let housing = NodeId::Resource("housing".into());
    assert_eq!(tree.children(&tree.root()), std::slice::from_ref(&vehicle));
    assert_eq!(tree.children(&vehicle), std::slice::from_ref(&controls));
    assert_eq!(
        tree.children(&controls),
        [controller.clone(), housing.clone()]
    );
    project.documents[0].title = Some("Power stage".into());
    project.documents[0].path = path("electronics/power-stage.cirsch");
    let view = EngineeringProject::new(&project, &Limits::default()).unwrap();
    assert!(tree.set_availability("controller", ResourceAvailability::Missing));
    tree.refresh(&view, &["controller"]).unwrap();
    assert_eq!(tree.node(&view, &controller).unwrap().label, "Power stage");
    assert_eq!(
        tree.node(&view, &controller).unwrap().availability,
        ResourceAvailability::Unchecked
    );
    assert_eq!(tree.children(&controls), [controller, housing]);
}

#[test]
fn portable_refresh_regroups_project_roles_and_prunes_removed_nodes() {
    let mut project = manifest();
    let view = EngineeringProject::new(&project, &Limits::default()).unwrap();
    let mut tree = ProjectTree::new(&view);
    project.links.push(Link {
        relationship: Relationship::Result,
        target: "housing".into(),
    });
    let view = EngineeringProject::new(&project, &Limits::default()).unwrap();
    tree.refresh(&view, &[]).unwrap();
    assert_eq!(
        tree.children(&NodeId::Group(vec!["Results".into()])),
        [NodeId::Resource("housing".into())]
    );
    project.documents.clear();
    let view = EngineeringProject::new(&project, &Limits::default()).unwrap();
    tree.refresh(&view, &["controller"]).unwrap();
    assert_eq!(
        tree.children(&tree.root()),
        [NodeId::Group(vec!["Results".into()])]
    );
}

struct SchematicObjects(Cell<usize>);

impl DomainTreeProvider for SchematicObjects {
    fn children(
        &self,
        document: &DocumentEntry,
        parent: Option<&str>,
        limit: usize,
    ) -> cirnet_project_manager::format::Result<Vec<DomainObject>> {
        self.0.set(self.0.get() + 1);
        assert_eq!(document.id, "controller");
        assert!(limit > 0);
        Ok(if parent.is_none() {
            vec![DomainObject {
                key: "part1".into(),
                label: "R1".into(),
                has_children: false,
            }]
        } else {
            vec![]
        })
    }
}

#[test]
fn asks_domain_owner_for_objects_only_when_expanded() {
    let project = manifest();
    let view = EngineeringProject::new(&project, &Limits::default()).unwrap();
    let tree = ProjectTree::new(&view);
    let provider = SchematicObjects(Cell::new(0));
    let nodes = tree
        .domain_children(&view, &NodeId::Resource("housing".into()), &provider)
        .unwrap();
    assert!(nodes.is_empty());
    assert_eq!(provider.0.get(), 0);
    let controller = NodeId::Resource("controller".into());
    assert!(tree.children(&controller).is_empty());
    assert_eq!(provider.0.get(), 0);
    let nodes = tree.domain_children(&view, &controller, &provider).unwrap();
    assert_eq!(
        nodes[0].id,
        NodeId::DomainObject {
            resource: "controller".into(),
            key: "part1".into()
        }
    );
    assert_eq!(nodes[0].label, "R1");
    assert_eq!(provider.0.get(), 1);
}

#[test]
fn inspected_opaque_document_has_no_projected_domain_objects() {
    use cirnet_project_manager::format::CodecRegistry;
    let project = manifest();
    let limits = Limits::default();
    let view = EngineeringProject::new(&project, &limits).unwrap();
    let mut tree = ProjectTree::new(&view);
    let bytes = br#"{"format":"cirnet.document","format_version":"9.0","newer":true}"#;
    let inspection = CodecRegistry::new()
        .inspect(&project.documents[0], bytes, &limits)
        .unwrap();
    assert!(tree.set_inspection(&view, "controller", inspection.capabilities));
    let controller = NodeId::Resource("controller".into());
    assert_eq!(
        tree.node(&view, &controller).unwrap().capability,
        ResourceCapability::Unsupported
    );
    let provider = SchematicObjects(Cell::new(0));
    assert!(
        tree.domain_children(&view, &controller, &provider)
            .unwrap()
            .is_empty()
    );
    assert_eq!(provider.0.get(), 0);
}

#[test]
fn portable_observations_do_not_follow_an_identical_manifest_view() {
    let project = manifest();
    let limits = Limits::default();
    let view = EngineeringProject::new(&project, &limits).unwrap();
    let mut tree = ProjectTree::new(&view);
    let node = NodeId::Resource("housing".into());
    assert!(tree.set_availability("housing", ResourceAvailability::Missing));
    assert_eq!(
        tree.node(&view, &node).unwrap().availability,
        ResourceAvailability::Missing
    );

    let identical = project.clone();
    let other_view = EngineeringProject::new(&identical, &limits).unwrap();
    assert!(tree.node(&other_view, &node).is_none());
    assert!(
        tree.search(&other_view, "housing", TreeFilter::default())
            .is_empty()
    );
    tree.refresh(&other_view, &[]).unwrap();
    assert_eq!(
        tree.node(&other_view, &node).unwrap().availability,
        ResourceAvailability::Unchecked
    );
}

#[cfg(feature = "native")]
mod native {
    use super::*;
    use cirnet_project_manager::{
        Command, ProjectSession,
        command::CommandOutcome,
        format::{
            CodecKey, CodecRegistration, CodecRegistry, Document, DocumentKind, EnvelopeVersion,
        },
        tree::TreeCodecContext,
    };
    use std::path::Path;

    fn setup(root: &Path) -> (ProjectSession, CodecRegistry) {
        std::fs::create_dir_all(root.join("docs")).unwrap();
        std::fs::create_dir_all(root.join("models")).unwrap();
        let manifest = manifest();
        let content = document(&manifest.documents[0], 1);
        std::fs::write(root.join("docs/controller.cirsch"), content).unwrap();
        std::fs::write(root.join("models/housing.circad"), b"opaque CAD").unwrap();
        let session =
            ProjectSession::create(root.join("Lab.cirproj"), manifest, Limits::default()).unwrap();
        let mut registry = CodecRegistry::new();
        registry
            .register(CodecRegistration {
                key: CodecKey {
                    kind: DocumentKind::from("schematic"),
                    envelope_version: EnvelopeVersion::V1,
                    schema_version: "owner.1".into(),
                },
                validate: |_, _| Ok(()),
                writable: true,
                migratable: false,
            })
            .unwrap();
        (session, registry)
    }

    fn document(entry: &DocumentEntry, seq: u32) -> Vec<u8> {
        Document::new(entry, serde_json::json!({ "seq": seq }))
            .to_bytes(&Limits::default())
            .unwrap()
    }

    fn save(session: &mut ProjectSession, registry: &CodecRegistry, seq: u32) -> CommandOutcome {
        let basis = session.read_set(&["controller", "housing"]).unwrap();
        let bytes = document(&session.manifest().documents[0], seq);
        let prepare = session
            .prepare(
                Command::SaveDocument {
                    id: "controller".into(),
                    bytes: Box::new(std::io::Cursor::new(bytes)),
                },
                &basis,
            )
            .unwrap();
        session.execute(prepare, registry).unwrap()
    }

    fn projection(
        tree: &ProjectTree,
        view: &EngineeringProject<'_>,
    ) -> Vec<(NodeId, String, usize, usize)> {
        fn visit(
            tree: &ProjectTree,
            view: &EngineeringProject<'_>,
            id: NodeId,
            out: &mut Vec<(NodeId, String, usize, usize)>,
        ) {
            let node = tree.node(view, &id).unwrap();
            let children = tree.children(&id);
            out.push((
                id,
                node.label.to_owned(),
                node.dependencies,
                node.dependents,
            ));
            for child in children {
                visit(tree, view, child, out);
            }
        }

        let mut out = vec![];
        visit(tree, view, tree.root(), &mut out);
        out
    }

    #[test]
    fn successful_write_invalidates_only_changed_snapshots_and_codec_context_is_required() {
        let temp = tempfile::tempdir().unwrap();
        let (mut session, registry) = setup(temp.path());
        let controller = NodeId::Resource("controller".into());
        let housing = NodeId::Resource("housing".into());
        let context = TreeCodecContext::new(&registry);
        let different = TreeCodecContext::new(&registry);
        let basis = session.read_set(&["controller", "housing"]).unwrap();
        let view = session.view().unwrap();
        let mut tree = ProjectTree::new(&view);
        assert!(!tree.set_availability("housing", ResourceAvailability::Missing));
        tree.observe_available(&view, &basis, "housing").unwrap();
        let exact = tree
            .observe_document(&view, &basis, "controller", &context)
            .unwrap();
        assert!(exact.domain_support && exact.writable);
        assert_eq!(
            tree.node_with_codec(&view, &controller, &context)
                .unwrap()
                .capability,
            ResourceCapability::Inspected(exact)
        );
        assert_eq!(
            tree.node_with_codec(&view, &controller, &different)
                .unwrap()
                .capability,
            ResourceCapability::InspectionRequired
        );
        assert_eq!(
            tree.node(&view, &controller).unwrap().capability,
            ResourceCapability::InspectionRequired
        );
        assert_eq!(
            tree.node(&view, &controller).unwrap().content_revision,
            basis.resource_revision("controller")
        );

        let outcome = save(&mut session, &registry, 2);
        let view = session.view().unwrap();
        assert_eq!(view.snapshot_revision(), Some(basis.manifest_revision()));
        assert!(tree.node_with_codec(&view, &controller, &context).is_none());
        tree.refresh_outcome(&view, &outcome).unwrap();
        assert!(
            tree.observe_document(&view, &basis, "controller", &context)
                .is_err()
        );
        let node = tree.node_with_codec(&view, &controller, &context).unwrap();
        assert_eq!(node.capability, ResourceCapability::InspectionRequired);
        assert_eq!(node.availability, ResourceAvailability::Unchecked);
        assert_eq!(node.content_revision, None);
        let node = tree.node(&view, &housing).unwrap();
        assert_eq!(node.availability, ResourceAvailability::Available);
        assert_eq!(node.content_revision, basis.resource_revision("housing"));
        assert_eq!(
            projection(&tree, &view),
            projection(&ProjectTree::new(&view), &view)
        );

        let basis = session.read_set(&["controller"]).unwrap();
        tree.observe_document(&view, &basis, "controller", &context)
            .unwrap();
        let provider = SchematicObjects(Cell::new(0));
        assert!(
            tree.domain_children(&view, &controller, &provider)
                .unwrap()
                .is_empty()
        );
        assert_eq!(provider.0.get(), 0);
        assert_eq!(
            tree.domain_children_with_codec(&view, &controller, &context, &provider)
                .unwrap()
                .len(),
            1
        );
        assert!(
            tree.domain_children_with_codec(&view, &controller, &different, &provider)
                .unwrap()
                .is_empty()
        );
        assert_eq!(provider.0.get(), 1);
    }

    #[test]
    fn replayed_outcomes_missed_changes_and_recovery_cannot_reuse_observations() {
        let temp = tempfile::tempdir().unwrap();
        let (mut session, registry) = setup(temp.path());
        let housing = NodeId::Resource("housing".into());
        let view = session.view().unwrap();
        let mut tree = ProjectTree::new(&view);
        let basis = session.read_set(&["housing"]).unwrap();
        tree.observe_available(&view, &basis, "housing").unwrap();
        let missed = save(&mut session, &registry, 2);
        let latest = save(&mut session, &registry, 3);
        let view = session.view().unwrap();
        assert!(tree.refresh_outcome(&view, &missed).is_err());
        tree.refresh_outcome(&view, &latest).unwrap();
        assert_eq!(
            tree.node(&view, &housing).unwrap().availability,
            ResourceAvailability::Unchecked
        );

        let basis = session.read_set(&["housing"]).unwrap();
        tree.observe_available(&view, &basis, "housing").unwrap();
        session.recover().unwrap();
        assert!(tree.node(&view, &housing).is_none());
        tree.refresh(&view, &[]).unwrap();
        assert_eq!(
            tree.node(&view, &housing).unwrap().availability,
            ResourceAvailability::Unchecked
        );
        assert!(tree.observe_available(&view, &basis, "housing").is_err());
        assert!(tree.refresh_outcome(&view, &latest).is_err());
    }

    #[test]
    fn outcome_refresh_updates_actual_registrations_and_project_roles() {
        use cirnet_project_manager::LinkOwner;
        let temp = tempfile::tempdir().unwrap();
        let (mut session, registry) = setup(temp.path());
        let view = session.view().unwrap();
        let mut tree = ProjectTree::new(&view);
        let housing = NodeId::Resource("housing".into());
        let basis = session.read_set(&["housing"]).unwrap();
        tree.observe_available(&view, &basis, "housing").unwrap();
        let prepared = session
            .prepare(
                Command::Attach {
                    owner: LinkOwner::Project,
                    link: Link {
                        relationship: Relationship::Result,
                        target: "housing".into(),
                    },
                },
                &basis,
            )
            .unwrap();
        let attach = session.execute(prepared, &registry).unwrap();
        let view = session.view().unwrap();
        tree.refresh_outcome(&view, &attach).unwrap();
        assert_eq!(
            tree.children(&NodeId::Group(vec!["Results".into()])),
            std::slice::from_ref(&housing)
        );
        assert_eq!(
            tree.node(&view, &housing).unwrap().availability,
            ResourceAvailability::Unchecked
        );
        assert_eq!(
            projection(&tree, &view),
            projection(&ProjectTree::new(&view), &view)
        );

        let basis = session.read_set(&["controller", "housing"]).unwrap();
        let prepared = session
            .prepare(
                Command::RenameDocument {
                    id: "controller".into(),
                    title: Some("Control unit".into()),
                },
                &basis,
            )
            .unwrap();
        let rename = session.execute(prepared, &registry).unwrap();
        let view = session.view().unwrap();
        tree.refresh_outcome(&view, &rename).unwrap();
        std::fs::remove_file(temp.path().join("models/housing.circad")).unwrap();
        assert!(session.read_set(&["housing"]).is_err());
        assert!(tree.observe_missing(&view, "housing"));
        assert_eq!(
            tree.node(&view, &housing).unwrap().availability,
            ResourceAvailability::Missing
        );
        assert_eq!(
            projection(&tree, &view),
            projection(&ProjectTree::new(&view), &view)
        );
    }

    #[test]
    fn reopening_and_save_as_do_not_reuse_an_old_tree_or_read_context() {
        let temp = tempfile::tempdir().unwrap();
        let root = temp.path().join("working");
        let (session, _) = setup(&root);
        let node = NodeId::Resource("housing".into());
        let view = session.view().unwrap();
        let mut tree = ProjectTree::new(&view);
        let basis = session.read_set(&["housing"]).unwrap();
        tree.observe_available(&view, &basis, "housing").unwrap();

        let reopened = ProjectSession::open(root.join("Lab.cirproj"), Limits::default()).unwrap();
        let copied = session
            .save_as(temp.path().join("copy"), temp.path())
            .unwrap()
            .session;
        for other in [&reopened, &copied] {
            assert_eq!(other.content_revision(), session.content_revision());
            let other_view = other.view().unwrap();
            assert!(tree.node(&other_view, &node).is_none());
            assert!(tree.refresh(&other_view, &[]).is_err());
            let mut new_tree = ProjectTree::new(&other_view);
            assert!(
                new_tree
                    .observe_available(&other_view, &basis, "housing")
                    .is_err()
            );
        }
    }
}
