use crate::format::{
    Digest, DocumentCapabilities, Limits, Manifest, ProjectPath, Resource, ResourceGraph, Result,
};
use std::sync::atomic::{AtomicU64, Ordering};
static NEXT_VIEW: AtomicU64 = AtomicU64::new(1);

/// Borrowed project metadata and its validated, Format Core-owned resource graph.
///
/// A view is tied to a particular manifest snapshot and never loads registered files.
///
/// ```
/// use cirnet_project_manager::{format::{Limits, Manifest}, project::EngineeringProject};
///
/// let manifest = Manifest::new("bench", "Bench project", vec!["electronics".into()]);
/// let view = EngineeringProject::new(&manifest, &Limits::default())?;
/// assert_eq!(view.manifest().project_id, "bench");
/// assert!(view.graph().get("unregistered").is_none());
/// # Ok::<(), cirnet_project_manager::format::Error>(())
/// ```
#[derive(Debug)]
pub struct EngineeringProject<'a> {
    manifest: &'a Manifest,
    graph: ResourceGraph<'a>,
    limits: Limits,
    view: u64,
    session_scope: Option<(u64, &'a Digest, &'a AtomicU64)>,
}

impl<'a> EngineeringProject<'a> {
    pub fn new(manifest: &'a Manifest, limits: &Limits) -> Result<Self> {
        Ok(Self {
            manifest,
            graph: manifest.resource_graph(limits)?,
            limits: *limits,
            view: NEXT_VIEW.fetch_add(1, Ordering::Relaxed),
            session_scope: None,
        })
    }

    pub fn manifest(&self) -> &'a Manifest {
        self.manifest
    }

    pub fn graph(&self) -> &ResourceGraph<'a> {
        &self.graph
    }

    pub fn limits(&self) -> &Limits {
        &self.limits
    }

    /// Identifies this portable view independently of the manifest's project ID.
    pub fn view_id(&self) -> u64 {
        self.view
    }
    pub fn session(&self) -> Option<u64> {
        self.session_scope.map(|scope| scope.0)
    }
    pub fn snapshot_revision(&self) -> Option<&Digest> {
        self.session_scope.map(|scope| scope.1)
    }
    pub fn observation_epoch(&self) -> Option<u64> {
        self.session_scope
            .map(|scope| scope.2.load(Ordering::Relaxed))
    }

    #[cfg(feature = "native")]
    pub(crate) fn in_session(
        mut self,
        session: u64,
        revision: &'a Digest,
        epoch: &'a AtomicU64,
    ) -> Self {
        self.session_scope = Some((session, revision, epoch));
        self
    }

    /// Classify a resource using this view's manifest profile.
    /// Actual document capabilities require byte inspection.
    pub fn resource_representation(&self, resource: Resource<'_>) -> DocumentRepresentation {
        if matches!(resource, Resource::Document(entry) if self.manifest.is_cad_document(entry)) {
            DocumentRepresentation::CadContainer
        } else {
            Self::representation(resource)
        }
    }

    /// Classify legacy registrations without a project profile.
    /// Use [Self::resource_representation] for profile-aware classification.
    pub fn representation(resource: Resource<'_>) -> DocumentRepresentation {
        if resource.path().is_some_and(is_reserved_cad_path) {
            return DocumentRepresentation::UnsupportedCadContainer;
        }
        match resource {
            Resource::Document(document) if document.kind == "circuit-graph" => {
                DocumentRepresentation::LegacyCircuitGraph
            }
            Resource::Document(_) => DocumentRepresentation::JsonEnvelope,
            Resource::Asset(_) => DocumentRepresentation::NativeAsset,
            Resource::ExternalLibrary(_) => DocumentRepresentation::ExternalLibrary,
        }
    }
}

pub(crate) fn is_reserved_cad_path(path: &ProjectPath) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("circad"))
}

/// The representation implied by a registration. This is independent of editing authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DocumentRepresentation {
    JsonEnvelope,
    LegacyCircuitGraph,
    NativeAsset,
    ExternalLibrary,
    /// An explicitly registered CAD document. Verify the container to determine capabilities.
    CadContainer,
    /// A legacy opaque CAD path. Its bytes can be retained through the existing asset lifecycle.
    UnsupportedCadContainer,
}

/// Capability information available to a project projection.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResourceCapability {
    NotApplicable,
    InspectionRequired,
    Inspected(DocumentCapabilities),
    AssetBytes,
    ExternalReference,
    Unsupported,
}
