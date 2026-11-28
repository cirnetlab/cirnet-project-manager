use super::{NodeId, ResourceAvailability, TreeFilter, TreeNode};
use crate::{
    format::{DocumentCapabilities, Error, Relationship, Resource, ResourceOwner, Result},
    project::{DocumentRepresentation, EngineeringProject, ResourceCapability},
};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};

const CONFIGURATIONS: &str = "Configurations";
const RESULTS: &str = "Results";
const MAX_GROUP_DEPTH: usize = 8;
const MAX_NAME_BYTES: usize = 128;

#[derive(Clone, Debug)]
struct Placement {
    group: Vec<String>,
    order: i32,
}

/// Caller-provided organization. These values are never written to the manifest.
#[derive(Clone, Debug, Default)]
pub struct TreeHints {
    placements: HashMap<String, Placement>,
}

impl TreeHints {
    pub fn new() -> Self {
        Self::default()
    }

    /// Set the logical group path and optional sort rank. Equal ranks sort by stable resource ID.
    /// An empty path places the resource directly under the project.
    pub fn set(
        &mut self,
        resource: impl Into<String>,
        group: Vec<String>,
        order: i32,
    ) -> Result<()> {
        if group.len() > MAX_GROUP_DEPTH || group.iter().any(|name| !valid_name(name)) {
            return Err(Error::Validation("invalid logical group path".into()));
        }
        let resource = resource.into();
        if !valid_name(&resource) {
            return Err(Error::Validation("invalid logical resource ID".into()));
        }
        self.placements.insert(resource, Placement { group, order });
        Ok(())
    }
}

#[derive(Debug, Default)]
struct Group {
    groups: BTreeSet<String>,
    resources: BTreeSet<(i32, String)>,
}

#[derive(Debug)]
struct Row {
    placement: Placement,
    availability: ResourceAvailability,
    observed: Option<DocumentCapabilities>,
}

/// Index of logical node memberships. File paths, titles, and relationship edges are
/// looked up in the supplied project view. Refresh it when that manifest snapshot advances.
#[derive(Debug)]
pub struct ProjectTree {
    project_id: String,
    hints: TreeHints,
    groups: BTreeMap<Vec<String>, Group>,
    rows: HashMap<String, Row>,
    roles: HashMap<String, &'static str>,
}

impl ProjectTree {
    pub fn new(project: &EngineeringProject<'_>) -> Self {
        Self::build(project, TreeHints::new())
    }

    pub fn with_hints(project: &EngineeringProject<'_>, hints: TreeHints) -> Result<Self> {
        if hints.placements.len() > project.limits().max_resources {
            return Err(Error::Limit {
                resource: "logical placements",
                limit: project.limits().max_resources as u64,
            });
        }
        Ok(Self::build(project, hints))
    }

    fn build(project: &EngineeringProject<'_>, hints: TreeHints) -> Self {
        let manifest = project.manifest();
        let mut tree = Self {
            project_id: manifest.project_id.clone(),
            hints,
            groups: BTreeMap::from([(vec![], Group::default())]),
            rows: HashMap::with_capacity(
                manifest.documents.len() + manifest.assets.len() + manifest.libraries.len(),
            ),
            roles: project_roles(project),
        };
        for resource in manifest
            .documents
            .iter()
            .map(Resource::Document)
            .chain(manifest.assets.iter().map(Resource::Asset))
            .chain(manifest.libraries.iter().map(Resource::ExternalLibrary))
        {
            tree.insert(resource);
        }
        tree
    }

    pub fn root(&self) -> NodeId {
        NodeId::Project(self.project_id.clone())
    }

    /// Resolve direct logical children. Use domain_children to ask an owner for object nodes.
    pub fn children(&self, node: &NodeId) -> Vec<NodeId> {
        let path = match node {
            NodeId::Project(id) if *id == self.project_id => &[][..],
            NodeId::Group(path) => path.as_slice(),
            _ => return vec![],
        };
        let Some(group) = self.groups.get(path) else {
            return vec![];
        };
        group
            .groups
            .iter()
            .map(|name| {
                let mut child = path.to_vec();
                child.push(name.clone());
                NodeId::Group(child)
            })
            .chain(
                group
                    .resources
                    .iter()
                    .map(|(_, id)| NodeId::Resource(id.clone())),
            )
            .collect()
    }

    /// Resolve one visible project or resource node against the current project snapshot.
    pub fn node<'a>(
        &'a self,
        project: &'a EngineeringProject<'a>,
        node: &NodeId,
    ) -> Option<TreeNode<'a>> {
        if self.project_id != project.manifest().project_id {
            return None;
        }
        let label = match node {
            NodeId::Project(id) if *id == self.project_id => &project.manifest().name,
            NodeId::Group(path) => self.groups.get_key_value(path)?.0.last()?,
            NodeId::Resource(id) => return self.resource_node(project, id),
            _ => return None,
        };
        Some(TreeNode {
            label,
            resource: None,
            representation: None,
            capability: ResourceCapability::NotApplicable,
            availability: ResourceAvailability::Unchecked,
            dependencies: 0,
            dependents: 0,
        })
    }

    fn resource_node<'a>(
        &'a self,
        project: &'a EngineeringProject<'a>,
        id: &str,
    ) -> Option<TreeNode<'a>> {
        let row = self.rows.get(id)?;
        let resource = project.graph().get(id)?;
        let representation = EngineeringProject::representation(resource);
        let capability = match representation {
            DocumentRepresentation::UnsupportedCadContainer => ResourceCapability::Unsupported,
            DocumentRepresentation::NativeAsset => ResourceCapability::AssetBytes,
            DocumentRepresentation::ExternalLibrary => ResourceCapability::ExternalReference,
            DocumentRepresentation::JsonEnvelope | DocumentRepresentation::LegacyCircuitGraph => {
                match row.observed {
                    None => ResourceCapability::InspectionRequired,
                    Some(known) if !known.structural_read && !known.domain_support => {
                        ResourceCapability::Unsupported
                    }
                    Some(known) => ResourceCapability::Inspected(known),
                }
            }
        };
        let dependencies = project
            .graph()
            .outgoing(ResourceOwner::Document(id))
            .iter()
            .filter(|edge| edge.link.relationship.is_hard())
            .count();
        Some(TreeNode {
            label: resource_label(resource),
            resource: Some(resource),
            representation: Some(representation),
            capability,
            availability: row.availability,
            dependencies,
            dependents: project.graph().incoming(id).len(),
        })
    }

    /// Find matching resources by ID, title, path or registered kind, in deterministic group order.
    pub fn search(
        &self,
        project: &EngineeringProject<'_>,
        query: &str,
        filter: TreeFilter<'_>,
    ) -> Vec<NodeId> {
        if self.project_id != project.manifest().project_id {
            return vec![];
        }
        let query = query.trim().to_lowercase();
        self.groups
            .iter()
            .filter(|(path, _)| filter.group.is_none_or(|group| path.starts_with(group)))
            .flat_map(|(_, group)| group.resources.iter())
            .filter_map(|(_, id)| {
                if filter
                    .availability
                    .is_some_and(|status| status != self.rows[id].availability)
                {
                    return None;
                }
                let resource = project.graph().get(id)?;
                if filter.representation.is_some_and(|representation| {
                    representation != EngineeringProject::representation(resource)
                }) {
                    return None;
                }
                let kind = match resource {
                    Resource::Document(document) => document.kind.as_str(),
                    Resource::Asset(asset) => asset.media_type.as_str(),
                    Resource::ExternalLibrary(library) => library.version.as_str(),
                };
                let matches = |value: &str| value.to_lowercase().contains(&query);
                (query.is_empty()
                    || matches(id)
                    || matches(resource_label(resource))
                    || matches(kind)
                    || resource.path().is_some_and(|path| matches(path.as_str())))
                .then(|| NodeId::Resource(id.clone()))
            })
            .collect()
    }

    /// Incorporate presence information obtained by the caller without consulting the filesystem.
    pub fn set_availability(&mut self, id: &str, availability: ResourceAvailability) -> bool {
        let Some(row) = self.rows.get_mut(id) else {
            return false;
        };
        if row.availability == ResourceAvailability::External
            || availability == ResourceAvailability::External
        {
            return false;
        }
        row.availability = availability;
        true
    }

    /// Update capability information after examining document bytes with the owner codec.
    pub fn set_inspection(
        &mut self,
        project: &EngineeringProject<'_>,
        id: &str,
        capabilities: DocumentCapabilities,
    ) -> bool {
        if self.project_id != project.manifest().project_id
            || !project.graph().get(id).is_some_and(|resource| {
                matches!(
                    EngineeringProject::representation(resource),
                    DocumentRepresentation::JsonEnvelope
                        | DocumentRepresentation::LegacyCircuitGraph
                )
            })
        {
            return false;
        }
        let Some(row) = self.rows.get_mut(id) else {
            return false;
        };
        row.observed = Some(capabilities);
        true
    }

    /// Refresh changed resource IDs after a successful command. The supplied IDs must include all
    /// changed registrations and document writes. Project configuration and result roles update
    /// independently. Presence and codec observations for changed resources are invalidated.
    pub fn refresh(&mut self, project: &EngineeringProject<'_>, changed: &[&str]) -> Result<()> {
        if self.project_id != project.manifest().project_id {
            return Err(Error::Validation(
                "logical tree belongs to a different project".into(),
            ));
        }
        let limit = project.limits().max_resources.saturating_mul(2);
        if changed.len() > limit {
            return Err(Error::Limit {
                resource: "changed logical nodes",
                limit: limit as u64,
            });
        }
        let roles = project_roles(project);
        let mut affected: HashSet<String> = changed.iter().map(|id| (*id).to_owned()).collect();
        for id in self.roles.keys().chain(roles.keys()) {
            if self.roles.get(id) != roles.get(id) {
                affected.insert(id.clone());
            }
        }
        self.roles = roles;
        for id in affected {
            self.remove(&id);
            if let Some(resource) = project.graph().get(&id) {
                self.insert(resource);
            }
        }
        Ok(())
    }

    fn insert(&mut self, resource: Resource<'_>) {
        let id = resource.id();
        let placement = self.hints.placements.get(id).cloned().unwrap_or_else(|| {
            let segments = self
                .roles
                .get(id)
                .map_or_else(|| default_group(resource).to_vec(), |&role| vec![role]);
            Placement {
                group: segments.into_iter().map(str::to_owned).collect(),
                order: 0,
            }
        });
        let mut path = vec![];
        for segment in &placement.group {
            self.groups
                .entry(path.clone())
                .or_default()
                .groups
                .insert(segment.clone());
            path.push(segment.clone());
        }
        self.groups
            .entry(path)
            .or_default()
            .resources
            .insert((placement.order, id.to_owned()));
        let availability = if matches!(resource, Resource::ExternalLibrary(_)) {
            ResourceAvailability::External
        } else {
            ResourceAvailability::Unchecked
        };
        self.rows.insert(
            id.to_owned(),
            Row {
                placement,
                availability,
                observed: None,
            },
        );
    }

    fn remove(&mut self, id: &str) {
        let Some(row) = self.rows.remove(id) else {
            return;
        };
        let Placement { mut group, order } = row.placement;
        self.groups
            .get_mut(&group)
            .expect("indexed logical group")
            .resources
            .remove(&(order, id.to_owned()));
        while !group.is_empty() {
            let group_info = &self.groups[&group];
            if !group_info.resources.is_empty() || !group_info.groups.is_empty() {
                break;
            }
            self.groups.remove(&group);
            let segment = group.pop().expect("nonempty logical group");
            self.groups
                .get_mut(&group)
                .expect("parent logical group")
                .groups
                .remove(&segment);
        }
    }
}

fn valid_name(name: &str) -> bool {
    !name.trim().is_empty() && name.len() <= MAX_NAME_BYTES && !name.chars().any(char::is_control)
}

fn project_roles(project: &EngineeringProject<'_>) -> HashMap<String, &'static str> {
    let mut roles = HashMap::new();
    for edge in project.graph().outgoing(ResourceOwner::Project) {
        let group = match edge.link.relationship {
            Relationship::Configuration => CONFIGURATIONS,
            Relationship::Result => RESULTS,
            _ => continue,
        };
        let role = roles.entry(edge.target.id().to_owned()).or_insert(group);
        if group == CONFIGURATIONS {
            *role = group;
        }
    }
    roles
}

fn resource_label(resource: Resource<'_>) -> &str {
    match resource {
        Resource::Document(document) => document.title.as_deref().unwrap_or(&document.id),
        Resource::Asset(asset) => &asset.id,
        Resource::ExternalLibrary(library) => &library.coordinate,
    }
}

fn default_group(resource: Resource<'_>) -> &'static [&'static str] {
    if EngineeringProject::representation(resource)
        == DocumentRepresentation::UnsupportedCadContainer
    {
        return &["CAD Models"];
    }
    match resource {
        Resource::Document(document) => match document.kind.as_str() {
            "schematic" => &["Electronics", "Schematics"],
            "circuit-graph" => &["Electronics", "CircuitGraph"],
            "pcb" => &["Electronics", "PCB"],
            "assembly" => &["3D Assembly"],
            "library" => &["Libraries"],
            _ => &["Documents"],
        },
        Resource::Asset(_) => &["Assets"],
        Resource::ExternalLibrary(_) => &["Libraries"],
    }
}
