use super::{NodeId, ResourceAvailability, TreeFilter, TreeNode};
#[cfg(feature = "native")]
use crate::{
    CommandOutcome, ProjectSession, ReadContext,
    format::{CodecRegistry, transaction::PublicationStatus},
};
use crate::{
    format::{Digest, DocumentCapabilities, Error, Relationship, Resource, ResourceOwner, Result},
    project::{DocumentRepresentation, EngineeringProject, ResourceCapability},
};
#[cfg(feature = "native")]
use std::collections::HashSet;
use std::collections::{BTreeMap, BTreeSet, HashMap};
#[cfg(feature = "native")]
use std::{
    io::Cursor,
    sync::atomic::{AtomicU64, Ordering},
};

/// An immutable registry selection for tree observations. Select a new context when changing codecs.
/// Its capabilities indicate container readability and available owner operations.
/// Payload validity and execution authorization require separate owner decisions.
#[cfg(feature = "native")]
pub struct TreeCodecContext<'a> {
    registry: &'a CodecRegistry,
    pub(super) identity: u64,
}

#[cfg(feature = "native")]
impl<'a> TreeCodecContext<'a> {
    pub fn new(registry: &'a CodecRegistry) -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(1);
        Self {
            registry,
            identity: NEXT.fetch_add(1, Ordering::Relaxed),
        }
    }
}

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
    #[cfg(feature = "native")]
    placement: Placement,
    availability: ResourceAvailability,
    observed: Option<Inspection>,
    content_revision: Option<Digest>,
}

#[derive(Debug)]
struct Inspection {
    capabilities: DocumentCapabilities,
    codec: Option<u64>,
}

#[derive(Debug)]
enum Scope {
    Portable(u64),
    Native {
        session: u64,
        manifest: Digest,
        epoch: u64,
    },
}

impl Scope {
    fn capture(project: &EngineeringProject<'_>) -> Self {
        match (
            project.session(),
            project.snapshot_revision(),
            project.observation_epoch(),
        ) {
            (Some(session), Some(manifest), Some(epoch)) => Self::Native {
                session,
                manifest: manifest.clone(),
                epoch,
            },
            _ => Self::Portable(project.view_id()),
        }
    }

    fn can_follow(&self, project: &EngineeringProject<'_>) -> bool {
        match self {
            Self::Native { session, .. } => project.session() == Some(*session),
            Self::Portable(_) => project.session().is_none(),
        }
    }

    fn is_current(&self, project: &EngineeringProject<'_>) -> bool {
        match self {
            Self::Native {
                manifest, epoch, ..
            } => {
                self.can_follow(project)
                    && project.snapshot_revision() == Some(manifest)
                    && project.observation_epoch() == Some(*epoch)
            }
            Self::Portable(view) => self.can_follow(project) && project.view_id() == *view,
        }
    }
}

/// Index of logical node memberships. File paths, titles, and relationship edges are
/// looked up in the supplied project view. Use the matching view for queries and refresh
/// after the view advances. Observations describe captured reads. Independent writers require a
/// fresh read context or explicit invalidation.
#[derive(Debug)]
pub struct ProjectTree {
    project_id: String,
    scope: Scope,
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
            scope: Scope::capture(project),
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
        self.node_for_codec(project, node, None)
    }

    /// Resolve a node with any inspection recorded for this exact codec context.
    #[cfg(feature = "native")]
    pub fn node_with_codec<'a>(
        &'a self,
        project: &'a EngineeringProject<'a>,
        node: &NodeId,
        codec: &TreeCodecContext<'_>,
    ) -> Option<TreeNode<'a>> {
        self.node_for_codec(project, node, Some(codec.identity))
    }

    pub(super) fn node_for_codec<'a>(
        &'a self,
        project: &'a EngineeringProject<'a>,
        node: &NodeId,
        codec: Option<u64>,
    ) -> Option<TreeNode<'a>> {
        if !self.scope.is_current(project) || self.project_id != project.manifest().project_id {
            return None;
        }
        let label = match node {
            NodeId::Project(id) if *id == self.project_id => &project.manifest().name,
            NodeId::Group(path) => self.groups.get_key_value(path)?.0.last()?,
            NodeId::Resource(id) => return self.resource_node(project, id, codec),
            _ => return None,
        };
        Some(TreeNode {
            label,
            resource: None,
            representation: None,
            capability: ResourceCapability::NotApplicable,
            availability: ResourceAvailability::Unchecked,
            content_revision: None,
            dependencies: 0,
            dependents: 0,
        })
    }

    fn resource_node<'a>(
        &'a self,
        project: &'a EngineeringProject<'a>,
        id: &str,
        codec: Option<u64>,
    ) -> Option<TreeNode<'a>> {
        let row = self.rows.get(id)?;
        let resource = project.graph().get(id)?;
        let representation = project.resource_representation(resource);
        let capability = match representation {
            DocumentRepresentation::UnsupportedCadContainer => ResourceCapability::Unsupported,
            DocumentRepresentation::NativeAsset => ResourceCapability::AssetBytes,
            DocumentRepresentation::ExternalLibrary => ResourceCapability::ExternalReference,
            DocumentRepresentation::JsonEnvelope
            | DocumentRepresentation::LegacyCircuitGraph
            | DocumentRepresentation::CadContainer => {
                match row
                    .observed
                    .as_ref()
                    .filter(|reported| reported.codec == codec)
                {
                    None => ResourceCapability::InspectionRequired,
                    Some(known)
                        if !known.capabilities.structural_read
                            && !known.capabilities.domain_support =>
                    {
                        ResourceCapability::Unsupported
                    }
                    Some(known) => ResourceCapability::Inspected(known.capabilities),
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
            content_revision: row.content_revision.as_ref(),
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
        if !self.scope.is_current(project) || self.project_id != project.manifest().project_id {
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
                    representation != project.resource_representation(resource)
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

    /// Add advisory presence metadata to a portable view. Native views need a scoped observation.
    pub fn set_availability(&mut self, id: &str, availability: ResourceAvailability) -> bool {
        if !matches!(self.scope, Scope::Portable(_)) {
            return false;
        }
        let Some(row) = self.rows.get_mut(id) else {
            return false;
        };
        if row.availability == ResourceAvailability::External
            || availability == ResourceAvailability::External
        {
            return false;
        }
        row.availability = availability;
        if availability != ResourceAvailability::Available {
            row.observed = None;
        }
        true
    }

    /// Add advisory capabilities from the caller to the same portable view.
    pub fn set_inspection(
        &mut self,
        project: &EngineeringProject<'_>,
        id: &str,
        capabilities: DocumentCapabilities,
    ) -> bool {
        if !matches!(self.scope, Scope::Portable(_))
            || !self.scope.is_current(project)
            || self.project_id != project.manifest().project_id
            || !project.graph().get(id).is_some_and(|resource| {
                matches!(
                    project.resource_representation(resource),
                    DocumentRepresentation::JsonEnvelope
                        | DocumentRepresentation::LegacyCircuitGraph
                        | DocumentRepresentation::CadContainer
                )
            })
        {
            return false;
        }
        let Some(row) = self.rows.get_mut(id) else {
            return false;
        };
        if row.availability == ResourceAvailability::Missing {
            return false;
        }
        row.observed = Some(Inspection {
            capabilities,
            codec: None,
        });
        true
    }

    /// Record an exact native byte revision from the current session's captured reads.
    #[cfg(feature = "native")]
    pub fn observe_available(
        &mut self,
        project: &EngineeringProject<'_>,
        basis: &ReadContext,
        id: &str,
    ) -> Result<()> {
        let revision = self.current_read(project, basis, id)?;
        let row = self
            .rows
            .get_mut(id)
            .ok_or_else(|| Error::Missing(id.into()))?;
        if row.content_revision.as_ref() != Some(revision) {
            row.observed = None;
        }
        row.availability = ResourceAvailability::Available;
        row.content_revision = Some(revision.clone());
        Ok(())
    }

    /// Record caller-probed absence on the current native snapshot. Absence has no byte token.
    #[cfg(feature = "native")]
    pub fn observe_missing(&mut self, project: &EngineeringProject<'_>, id: &str) -> bool {
        if project.session().is_none()
            || !self.scope.is_current(project)
            || self.project_id != project.manifest().project_id
        {
            return false;
        }
        let Some(row) = self.rows.get_mut(id) else {
            return false;
        };
        if row.availability == ResourceAvailability::External {
            return false;
        }
        row.availability = ResourceAvailability::Missing;
        row.content_revision = None;
        row.observed = None;
        true
    }

    /// Inspect document bytes captured in this snapshot with the selected registry.
    /// Run the owner domain validator separately before acting on the payload.
    #[cfg(feature = "native")]
    pub fn observe_document(
        &mut self,
        project: &EngineeringProject<'_>,
        basis: &ReadContext,
        id: &str,
        codec: &TreeCodecContext<'_>,
    ) -> Result<DocumentCapabilities> {
        let revision = self.current_read(project, basis, id)?;
        let Some(Resource::Document(entry)) = project.graph().get(id).filter(|resource| {
            project.resource_representation(*resource)
                != DocumentRepresentation::UnsupportedCadContainer
        }) else {
            return Err(Error::Validation(
                "resource is not a supported document representation".into(),
            ));
        };
        let snapshot = basis
            .document(id)
            .filter(|snapshot| &snapshot.revision == revision)
            .ok_or_else(|| {
                Error::Validation("a document snapshot is required for inspection".into())
            })?;
        let capabilities = if project.manifest().is_cad_document(entry) {
            codec.registry.inspect_cad(
                entry,
                &mut Cursor::new(snapshot.bytes.as_slice()),
                project.limits(),
            )?
        } else {
            codec
                .registry
                .inspect(entry, &snapshot.bytes, project.limits())?
                .capabilities
        };
        self.record_document_inspection(id, revision, codec, capabilities)?;
        Ok(capabilities)
    }

    /// Observe a CAD container against this session's captured byte revision using bounded reads.
    /// Capture only the resources needed for this observation with [ProjectSession::read_revisions].
    #[cfg(feature = "native")]
    pub fn observe_cad_document(
        &mut self,
        session: &ProjectSession,
        basis: &ReadContext,
        id: &str,
        codec: &TreeCodecContext<'_>,
    ) -> crate::Result<DocumentCapabilities> {
        let project = session.view()?;
        let revision = self.current_read(&project, basis, id)?;
        let capabilities = session.inspect_cad_read_set(id, basis, codec.registry)?;
        // Recovery can also invalidate observations while this session is immutably borrowed.
        self.current_read(&project, basis, id)?;
        self.record_document_inspection(id, revision, codec, capabilities)?;
        Ok(capabilities)
    }

    #[cfg(feature = "native")]
    fn record_document_inspection(
        &mut self,
        id: &str,
        revision: &Digest,
        codec: &TreeCodecContext<'_>,
        capabilities: DocumentCapabilities,
    ) -> Result<()> {
        let row = self
            .rows
            .get_mut(id)
            .ok_or_else(|| Error::Missing(id.into()))?;
        row.observed = Some(Inspection {
            capabilities,
            codec: Some(codec.identity),
        });
        row.availability = ResourceAvailability::Available;
        row.content_revision = Some(revision.clone());
        Ok(())
    }

    #[cfg(feature = "native")]
    fn current_read<'a>(
        &self,
        project: &EngineeringProject<'_>,
        basis: &'a ReadContext,
        id: &str,
    ) -> Result<&'a Digest> {
        if !self.scope.is_current(project)
            || self.project_id != project.manifest().project_id
            || project.session() != Some(basis.session())
            || project.snapshot_revision() != Some(basis.manifest_revision())
            || project.observation_epoch() != Some(basis.observation_epoch())
        {
            return Err(Error::Conflict("logical tree observation snapshot".into()));
        }
        basis
            .resource_revision(id)
            .filter(|_| {
                project
                    .graph()
                    .get(id)
                    .is_some_and(|resource| resource.path().is_some())
            })
            .ok_or_else(|| Error::Missing(id.into()))
    }

    /// Invalidate named observations in the existing snapshot. For a different view without an
    /// authoritative outcome, rebuild membership and discard all observations.
    pub fn refresh(&mut self, project: &EngineeringProject<'_>, changed: &[&str]) -> Result<()> {
        self.validate_refresh(project, changed.len())?;
        if self.scope.is_current(project) {
            self.invalidate_observations(changed.iter().copied());
        } else {
            self.rebuild(project)?;
        }
        Ok(())
    }

    /// Apply the owning session's outcome for the current view.
    /// A missed outcome or recovery invalidates the previous observations and rebuilds the tree.
    #[cfg(feature = "native")]
    pub fn refresh_outcome(
        &mut self,
        project: &EngineeringProject<'_>,
        outcome: &CommandOutcome,
    ) -> Result<()> {
        self.validate_refresh(project, outcome.storage.resources.len())?;
        if project.session() != Some(outcome.revision.session())
            || project.snapshot_revision() != Some(&outcome.storage.manifest_revision)
            || project.observation_epoch() != Some(outcome.observation_epoch())
        {
            return Err(Error::Conflict("logical tree outcome snapshot".into()));
        }
        if self.scope.is_current(project) {
            return Ok(());
        }

        if let Scope::Native {
            epoch, manifest, ..
        } = &self.scope
            && epoch.checked_add(1) == Some(outcome.observation_epoch())
            && outcome.storage.publication == PublicationStatus::Published
            && !outcome.storage.recovery_required
        {
            let affected = outcome
                .storage
                .resources
                .iter()
                .map(|resource| resource.id.as_str());
            if &outcome.storage.manifest_revision == manifest {
                self.invalidate_observations(affected);
            } else {
                self.refresh_memberships(project, affected);
            }
            // Keep the outcome's stamped epoch even if a concurrent recovery has since advanced it.
            self.scope = Scope::Native {
                session: outcome.revision.session(),
                manifest: outcome.storage.manifest_revision.clone(),
                epoch: outcome.observation_epoch(),
            };
        } else {
            self.rebuild(project)?;
        }
        Ok(())
    }

    fn validate_refresh(&self, project: &EngineeringProject<'_>, count: usize) -> Result<()> {
        if !self.scope.can_follow(project) || self.project_id != project.manifest().project_id {
            return Err(Error::Validation(
                "logical tree belongs to a different project session".into(),
            ));
        }
        let limit = project.limits().max_resources.saturating_mul(2);
        if count > limit {
            return Err(Error::Limit {
                resource: "changed logical nodes",
                limit: limit as u64,
            });
        }
        Ok(())
    }

    fn rebuild(&mut self, project: &EngineeringProject<'_>) -> Result<()> {
        if self.hints.placements.len() > project.limits().max_resources {
            return Err(Error::Limit {
                resource: "logical placements",
                limit: project.limits().max_resources as u64,
            });
        }
        *self = Self::build(project, std::mem::take(&mut self.hints));
        Ok(())
    }

    fn invalidate_observations<'a>(&mut self, changed: impl IntoIterator<Item = &'a str>) {
        for id in changed {
            if let Some(row) = self.rows.get_mut(id) {
                if row.availability != ResourceAvailability::External {
                    row.availability = ResourceAvailability::Unchecked;
                }
                row.observed = None;
                row.content_revision = None;
            }
        }
    }

    #[cfg(feature = "native")]
    fn refresh_memberships<'a>(
        &mut self,
        project: &EngineeringProject<'_>,
        changed: impl IntoIterator<Item = &'a str>,
    ) {
        let roles = project_roles(project);
        let mut affected: HashSet<String> = changed.into_iter().map(str::to_owned).collect();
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
                #[cfg(feature = "native")]
                placement,
                availability,
                observed: None,
                content_revision: None,
            },
        );
    }

    #[cfg(feature = "native")]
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
