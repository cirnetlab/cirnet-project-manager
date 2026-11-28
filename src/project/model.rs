use crate::format::{DocumentCapabilities, Limits, Manifest, Resource, ResourceGraph, Result};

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
}

impl<'a> EngineeringProject<'a> {
    pub fn new(manifest: &'a Manifest, limits: &Limits) -> Result<Self> {
        Ok(Self {
            manifest,
            graph: manifest.resource_graph(limits)?,
            limits: *limits,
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

    /// Classify the registered representation. Actual document capabilities require byte inspection.
    pub fn representation(resource: Resource<'_>) -> DocumentRepresentation {
        if resource
            .path()
            .and_then(|path| path.extension())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("circad"))
        {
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

/// The representation implied by a registration. This is independent of editing authority.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum DocumentRepresentation {
    JsonEnvelope,
    LegacyCircuitGraph,
    NativeAsset,
    ExternalLibrary,
    /// The Foundation can retain these bytes as an asset. A CAD owner codec is still required.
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
