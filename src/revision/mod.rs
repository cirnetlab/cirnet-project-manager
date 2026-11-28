//! Revision identities have separate authorities and lifetimes.
use crate::format::Digest;
use std::sync::Arc;

/// Exact SHA-256 content revision assigned by Format Core.
pub type ContentRevision = Digest;

/// A semantic revision in one local project session. Reopening starts a new history.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct RevisionRef {
    project_id: Arc<str>,
    session: u64,
    sequence: u64,
}

impl RevisionRef {
    #[cfg(feature = "native")]
    pub(crate) fn new(project_id: &str, session: u64) -> Self {
        Self {
            project_id: project_id.into(),
            session,
            sequence: 0,
        }
    }

    #[cfg(feature = "native")]
    pub(crate) fn next(&self) -> crate::Result<Self> {
        Ok(Self {
            project_id: Arc::clone(&self.project_id),
            session: self.session,
            sequence: self
                .sequence
                .checked_add(1)
                .ok_or(crate::Error::RevisionExhausted)?,
        })
    }

    pub fn project_id(&self) -> &str {
        &self.project_id
    }
    pub fn session(&self) -> u64 {
        self.session
    }
    pub fn sequence(&self) -> u64 {
        self.sequence
    }
}

/// A recorded local publication. The manifest digest may survive a document-only save.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RevisionRecord {
    revision: RevisionRef,
    manifest: ContentRevision,
    resources: Vec<ResourceRevisionRecord>,
    resources_truncated: bool,
}

impl RevisionRecord {
    #[cfg(feature = "native")]
    pub(crate) fn new(revision: RevisionRef, manifest: ContentRevision) -> Self {
        Self {
            revision,
            manifest,
            resources: Vec::new(),
            resources_truncated: false,
        }
    }

    #[cfg(feature = "native")]
    pub(crate) fn published(
        revision: RevisionRef,
        outcome: &crate::format::transaction::TransactionOutcome,
    ) -> Self {
        const MAX_RECORDED_RESOURCES: usize = 32;
        let mut record = Self::new(revision, outcome.manifest_revision.clone());
        record
            .resources
            .extend(
                outcome
                    .resources
                    .iter()
                    .take(MAX_RECORDED_RESOURCES)
                    .map(|resource| ResourceRevisionRecord {
                        id: resource.id.clone(),
                        content: resource.revision.clone(),
                    }),
            );
        record.resources_truncated = outcome.resources.len() > MAX_RECORDED_RESOURCES;
        record
    }

    pub fn revision(&self) -> &RevisionRef {
        &self.revision
    }
    pub fn manifest_content_revision(&self) -> &ContentRevision {
        &self.manifest
    }

    /// At most 32 resource records. The publication outcome supplies the entire result.
    pub fn resource_revisions(&self) -> &[ResourceRevisionRecord] {
        &self.resources
    }
    pub fn resource_revisions_truncated(&self) -> bool {
        self.resources_truncated
    }
}

/// A resource token returned by a local publication. A removal has no resulting token.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ResourceRevisionRecord {
    pub id: String,
    pub content: Option<ContentRevision>,
}

/// An observation of current registered bytes. The session revision identifies the
/// observation point. It does not identify a retained historical project snapshot.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ArtifactReference {
    revision: RevisionRef,
    observed_manifest: ContentRevision,
    resource_id: String,
    content: ContentRevision,
}

impl ArtifactReference {
    #[cfg(feature = "native")]
    pub(crate) fn new(
        revision: RevisionRef,
        observed_manifest: ContentRevision,
        resource_id: &str,
        content: ContentRevision,
    ) -> Self {
        Self {
            revision,
            observed_manifest,
            resource_id: resource_id.into(),
            content,
        }
    }

    pub fn revision(&self) -> &RevisionRef {
        &self.revision
    }
    pub fn observed_manifest_content_revision(&self) -> &ContentRevision {
        &self.observed_manifest
    }
    pub fn resource_id(&self) -> &str {
        &self.resource_id
    }
    pub fn content_revision(&self) -> &ContentRevision {
        &self.content
    }
}

/// An opaque reference supplied by the owning server. Local operations never mint these.
#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct ServerRevisionRef {
    authority: String,
    token: String,
}

impl ServerRevisionRef {
    pub fn new(authority: impl Into<String>, opaque_token: impl Into<String>) -> Self {
        Self {
            authority: authority.into(),
            token: opaque_token.into(),
        }
    }

    pub fn authority(&self) -> &str {
        &self.authority
    }
    pub fn token(&self) -> &str {
        &self.token
    }
}
