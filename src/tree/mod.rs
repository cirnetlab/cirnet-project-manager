//! Logical project organization derived from portable project registrations.

mod projection;
mod provider;

use crate::{
    format::Resource,
    project::{DocumentRepresentation, ResourceCapability},
};
pub use projection::{ProjectTree, TreeHints};
pub use provider::{DomainObject, DomainTreeNode, DomainTreeProvider};

/// Project nodes are scoped to their root project. Domain object keys are scoped to a resource.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum NodeId {
    Project(String),
    Group(Vec<String>),
    Resource(String),
    DomainObject { resource: String, key: String },
}

/// Observed availability of a registered resource. Logical graph members can have missing files.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ResourceAvailability {
    Unchecked,
    Available,
    Missing,
    External,
}

/// Metadata borrowed from the current project view, with no file reads.
#[derive(Clone, Debug)]
pub struct TreeNode<'a> {
    pub label: &'a str,
    pub resource: Option<Resource<'a>>,
    pub representation: Option<DocumentRepresentation>,
    pub capability: ResourceCapability,
    pub availability: ResourceAvailability,
    /// Number of directly referenced local or external hard dependencies.
    pub dependencies: usize,
    /// Number of incoming relationships.
    pub dependents: usize,
}

/// Filters registered content by logical group or observed resource attributes.
#[derive(Clone, Copy, Debug, Default)]
pub struct TreeFilter<'a> {
    pub group: Option<&'a [String]>,
    pub representation: Option<DocumentRepresentation>,
    pub availability: Option<ResourceAvailability>,
}
