use crate::format;

#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    #[error(transparent)]
    Format(#[from] format::Error),
    #[cfg(feature = "native")]
    #[error(transparent)]
    PackagePublish(#[from] format::package::PackagePublishError),
    #[cfg(feature = "native")]
    #[error("could not {operation}: {source}")]
    Io {
        operation: &'static str,
        #[source]
        source: std::io::Error,
    },
    #[error("resource {0} is not a registered document")]
    NotDocument(String),
    #[error("resource {0} still has incoming references. Detach them before removing it")]
    Referenced(String),
    #[error("the specified project reference does not exist")]
    MissingReference,
    #[error("the operation requires a captured document snapshot for {0}")]
    MissingSnapshot(String),
    #[error("{0} does not support this document operation")]
    UnsupportedRepresentation(String),
    #[error("the command or read context belongs to a different project session")]
    WrongSession,
    #[error("the project session revision counter is exhausted")]
    RevisionExhausted,
}

pub type Result<T> = std::result::Result<T, Error>;
