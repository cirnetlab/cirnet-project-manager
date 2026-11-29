use crate::format::{
    Digest, DocumentEntry, Limits, Manifest, engineering::EngineeringSchema, storage::Snapshot,
    transaction::ValidatedReadSet,
};

/// Native revision tokens and any buffered document snapshots from one open session.
#[derive(Debug)]
pub struct ReadContext {
    session: u64,
    observation_epoch: u64,
    tokens: ValidatedReadSet,
}
impl ReadContext {
    pub(crate) fn new(session: u64, observation_epoch: u64, tokens: ValidatedReadSet) -> Self {
        Self {
            session,
            observation_epoch,
            tokens,
        }
    }
    pub fn session(&self) -> u64 {
        self.session
    }
    pub fn observation_epoch(&self) -> u64 {
        self.observation_epoch
    }
    pub fn manifest_revision(&self) -> &Digest {
        self.tokens.manifest_revision()
    }
    pub fn resource_revision(&self, id: &str) -> Option<&Digest> {
        self.tokens.resource_revision(id)
    }
    pub fn resource_revisions(&self) -> impl ExactSizeIterator<Item = (&str, &Digest)> {
        self.tokens.resource_revisions()
    }
    /// Access a document snapshot only if the capture buffered its bytes.
    pub fn document(&self, id: &str) -> Option<&Snapshot> {
        self.tokens.document(id)
    }
    pub(crate) fn tokens(&self) -> &ValidatedReadSet {
        &self.tokens
    }
}

/// A validated engineering selection captured from one session revision.
///
/// The full manifest describes the source revision. Only selected documents and
/// dependencies have byte tokens. Use the owning session to revalidate freshness
/// before applying an edit based on this observation.
#[derive(Debug)]
pub struct ProjectionContext<'a> {
    pub(super) manifest: &'a Manifest,
    pub(super) limits: &'a Limits,
    pub(super) roots: Vec<String>,
    pub(super) read: ReadContext,
}

impl ProjectionContext<'_> {
    pub fn manifest(&self) -> &Manifest {
        self.manifest
    }

    pub fn limits(&self) -> &Limits {
        self.limits
    }

    pub fn roots(&self) -> &[String] {
        &self.roots
    }

    pub fn read_context(&self) -> &ReadContext {
        &self.read
    }

    pub fn document(&self, id: &str) -> Option<&Snapshot> {
        self.read.document(id)
    }

    pub fn resource_revisions(&self) -> impl ExactSizeIterator<Item = (&str, &Digest)> {
        self.read.resource_revisions()
    }

    pub fn engineering_documents(&self) -> impl Iterator<Item = (&DocumentEntry, &Snapshot)> {
        self.manifest.documents.iter().filter_map(|entry| {
            EngineeringSchema::for_entry(entry)?;
            Some((entry, self.document(&entry.id)?))
        })
    }
}
