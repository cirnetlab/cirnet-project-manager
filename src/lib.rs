//! Engineering project lifecycle composed on top of the CIRNET Project Format Core.
#![forbid(unsafe_code)]

pub use cirnet_format_project as format;

mod error;
pub mod project;
pub mod revision;
pub mod tree;

#[cfg(feature = "native")]
pub mod command;
#[cfg(feature = "native")]
mod snapshot;

pub use error::{Error, Result};
pub use project::{DocumentRepresentation, EngineeringProject, ResourceCapability};
pub use revision::{
    ArtifactReference, ContentRevision, ResourceRevisionRecord, RevisionRecord, RevisionRef,
    ServerRevisionRef,
};

#[cfg(feature = "native")]
pub use command::{
    Command, CommandOutcome, DuplicateRequest, DuplicateTransform, LinkOwner, PreparedCommand,
    Registration,
};
#[cfg(feature = "native")]
pub use project::{
    CreatedProject, FilePublication, ImportedProject, PreparedImport, ProjectSession,
    ProjectionContext, ReadContext,
};
#[cfg(feature = "native")]
pub use snapshot::{CapturedSnapshot, ProjectSnapshot};
