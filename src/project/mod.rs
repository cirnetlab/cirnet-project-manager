//! The portable project view and native project session.
pub mod model;
pub use model::{DocumentRepresentation, EngineeringProject, ResourceCapability};

#[cfg(feature = "native")]
mod lifecycle;
#[cfg(feature = "native")]
mod read_context;
#[cfg(feature = "native")]
pub use lifecycle::{
    CreatedProject, FilePublication, ImportedProject, PreparedImport, ProjectSession,
};
#[cfg(feature = "native")]
pub use read_context::{ProjectionContext, ReadContext};
