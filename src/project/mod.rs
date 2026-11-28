//! The portable project view and native project session.
pub mod model;
pub use model::{DocumentRepresentation, EngineeringProject, ResourceCapability};

#[cfg(feature = "native")]
mod lifecycle;
#[cfg(feature = "native")]
pub use lifecycle::{ImportedProject, PreparedImport, ProjectSession};
