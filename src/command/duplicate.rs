use super::{Registration, document, require_envelope_path};
use crate::{
    Error, ProjectSession, ReadContext, Result,
    format::{CodecRegistry, Document, DocumentEntry, DocumentRead, ProjectPath, decode_document},
};
use std::io::Cursor;

/// The owner can transform domain content. Project Manager controls registry identity,
/// representation and preservation of existing extension data.
pub type DuplicateTransform =
    fn(&DocumentEntry, &DocumentEntry, &mut Document) -> crate::format::Result<()>;

pub struct DuplicateRequest {
    pub source: String,
    pub id: String,
    pub path: ProjectPath,
    pub title: Option<String>,
}

pub(super) fn registration<'a>(
    project: &ProjectSession,
    basis: &ReadContext,
    request: DuplicateRequest,
    owner: Option<(&CodecRegistry, DuplicateTransform)>,
) -> Result<Registration<'a>> {
    require_envelope_path(&request.path, &request.id)?;
    let entry = document(project.manifest(), &request.source)?;
    require_envelope_path(&entry.path, &entry.id)?;
    let snapshot = basis
        .document(&entry.id)
        .ok_or_else(|| Error::MissingSnapshot(entry.id.clone()))?;
    let before = match owner {
        None => decode_document(entry, &snapshot.bytes, project.limits())?,
        Some((registry, _)) => {
            registry.validate_domain(entry, &snapshot.bytes, project.limits())?;
            registry
                .inspect(entry, &snapshot.bytes, project.limits())?
                .document
        }
    };
    let DocumentRead::Envelope(mut document) = before else {
        return Err(Error::UnsupportedRepresentation(request.source));
    };
    let mut target = entry.clone();
    target.id = request.id;
    target.path = request.path;
    target.title = request.title;
    document.id.clone_from(&target.id);
    if let Some((_, transform)) = owner {
        let protected_extensions = document.extensions.clone();
        transform(entry, &target, &mut document)?;
        if !protected_extensions
            .iter()
            .all(|(key, value)| document.extensions.get(key) == Some(value))
        {
            return Err(crate::format::Error::Validation(
                "owner duplication changed protected extension data".into(),
            )
            .into());
        }
        if document.id != target.id
            || document.kind != target.kind
            || document.schema_version != target.schema_version
        {
            return Err(crate::format::Error::Validation(
                "owner duplication changed the selected identity or schema".into(),
            )
            .into());
        }
    }
    let bytes = Box::new(Cursor::new(document.to_bytes(project.limits())?));
    Ok(Registration::Document {
        entry: target,
        bytes,
    })
}
