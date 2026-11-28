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
fn maintains_stable_ids_and_only_reprojects_affected_memberships() {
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
fn regrouping_project_roles_and_removals_remain_incremental() {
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
