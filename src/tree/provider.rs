use super::{NodeId, ProjectTree};
use crate::{
    format::{DocumentEntry, Error, Resource, Result},
    project::{EngineeringProject, ResourceCapability},
};
use std::collections::HashSet;

/// An owner-provided item in a schematic, model, or other domain-specific tree.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DomainObject {
    /// Stable key allocated by the domain owner, unique within the document.
    pub key: String,
    pub label: String,
    pub has_children: bool,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DomainTreeNode {
    pub id: NodeId,
    pub label: String,
    pub has_children: bool,
}

/// A trusted domain owner's lazy object projection. The provider resolves document data
/// and determines the appropriate editor capability before returning objects.
pub trait DomainTreeProvider {
    fn children(
        &self,
        document: &DocumentEntry,
        parent: Option<&str>,
        limit: usize,
    ) -> Result<Vec<DomainObject>>;
}

impl ProjectTree {
    /// Ask a domain owner for one child level. Object IDs never become project registrations.
    pub fn domain_children(
        &self,
        project: &EngineeringProject<'_>,
        node: &NodeId,
        provider: &dyn DomainTreeProvider,
    ) -> Result<Vec<DomainTreeNode>> {
        let (id, parent) = match node {
            NodeId::Resource(id) => (id, None),
            NodeId::DomainObject { resource, key } => (resource, Some(key.as_str())),
            _ => return Ok(vec![]),
        };
        let Some(resource_node) = self.node(project, &NodeId::Resource(id.clone())) else {
            return Ok(vec![]);
        };
        let Some(Resource::Document(document)) = resource_node.resource else {
            return Ok(vec![]);
        };
        if resource_node.capability == ResourceCapability::Unsupported {
            return Ok(vec![]);
        }

        let limit = project.limits().max_resources;
        let children = provider.children(document, parent, limit)?;
        if children.len() > limit {
            return Err(Error::Limit {
                resource: "domain object children",
                limit: limit as u64,
            });
        }
        let mut keys = HashSet::with_capacity(children.len());
        for item in &children {
            if !domain_text(&item.key)
                || !domain_text(&item.label)
                || parent == Some(&item.key)
                || !keys.insert(&item.key)
            {
                return Err(Error::Validation(
                    "invalid or duplicate domain object".into(),
                ));
            }
        }
        Ok(children
            .into_iter()
            .map(|item| DomainTreeNode {
                id: NodeId::DomainObject {
                    resource: id.clone(),
                    key: item.key,
                },
                label: item.label,
                has_children: item.has_children,
            })
            .collect())
    }
}

fn domain_text(value: &str) -> bool {
    !value.trim().is_empty() && value.len() <= 256 && !value.chars().any(char::is_control)
}
