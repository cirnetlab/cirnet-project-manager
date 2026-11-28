use crate::format::{Digest, storage::Snapshot, transaction::ValidatedReadSet};

/// Native revision tokens and snapshots captured by one open working session.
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
    pub fn document(&self, id: &str) -> Option<&Snapshot> {
        self.tokens.document(id)
    }
    pub(crate) fn tokens(&self) -> &ValidatedReadSet {
        &self.tokens
    }
}
