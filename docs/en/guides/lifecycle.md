# Working project lifecycle

Open the manifest before requesting document bodies. Inspect registry data,
use the resource graph for incoming and outgoing links and build the logical
tree from metadata. Domain providers can supply child objects on demand.
Keep editor selection and expanded branches in the application.

Capture a validated read set for each resource whose bytes inform a write.
Include the existing local targets and their hard dependencies when adding
or removing a project-level hard link. Call `ProjectSession::prepare` with
the typed `Command` and its `ReadContext`, then call `execute_report` with
the prepared command and owner `CodecRegistry`. For an explicit Format
batch, call `apply_changes_report` with the same session's context.
Reopen or recapture after a conflict.

| Operation | Meaning |
| --- | --- |
| Save | Use a typed metadata or document write for authored changes. The standalone `Save` command validates captured revisions without rewriting files. |
| Save As | Produce a separate working copy at a new destination with the canonical `project.cirproj` name. Preserve project and resource identities. The new working copy has its own session. |
| Rename | Update display metadata while retaining identity and physical path. |
| Relocate | Publish the same bytes at a new path under the same resource ID. |
| Duplicate | Register a new resource ID and path for a built-in JSON envelope, retaining payload, extensions and links. The owner validates the new bytes. Use an owner-prepared registration for other supported representations. |
| Detach | Remove the selected relationship while keeping both resources. |
| Remove | Unregister a resource after checking incoming references. The old file remains available for caller-reviewed cleanup. |
| Close | End the local session. Project Manager tracks commands applied to storage. The application retains editor drafts. |

Create and import operations need valid registry metadata. Authored documents
require the owner codec. Native assets can be streamed without interpretation.
Check unfamiliar document capability before opening an editor. Keep an
unsupported document byte-exact during a relocation or portability workflow.
Use a new directory when publishing a package import. `PreparedImport` holds
verified staging before destination publication. Follow Format Core's
recovery states for an incomplete transaction or import.

Undo belongs to the project or domain commands that model the intended
semantics. Files left by an unregister operation or interrupted publication
require review of ownership and current references before cleanup.

## Revision capture and document snapshots

A `ReadContext` wraps the original Format tokens and belongs to the
session that captured it. Prepare commands, revalidate reads and apply
explicit Format batches in that session. Opening or making a Save As copy
starts a different session even when the manifest and bytes are identical.

Use `ProjectSession::read_revisions` for digest-only observations such as
revision checks and artifact references. It captures exact byte revisions
without decoding documents or retaining payloads. Use
`ProjectSession::read_set_with_buffer_limit` when an operation needs document
bytes, such as inspection, duplication or document relocation. Its
`max_buffered_bytes` is an aggregate document snapshot budget within the
existing project limits. Native assets count against the total read-set
limit and are hashed without using this buffer budget.
`ProjectSession::read_set` uses the project's total byte limit as its buffer
budget.

`DuplicateDocument` copies a supported JSON envelope under a new
registry ID. The destination owner validator may reject its internal
identities. Use `DuplicateDocumentWith` and an explicit owner transform
for domain-level IDs and local references. The owner receives the old
and new registrations. The manager preserves protected extensions and
the selected representation, then Format validates the resulting bytes.
Opaque documents can relocate byte-exactly.

## Transaction publication and tree observations

`CommandOutcome` carries the session revision and the Format transaction
outcome, including publication status, durability, recovery flag and any
completion error. A published transaction advances the lifecycle revision
and tree observation epoch even when completion reports a warning. A no-op
or rejection leaves these publication counters unchanged. If a published
outcome flags recovery, call `inspect_recovery` before another write.

A Format transaction rejected before its commit point returns
`Error::Transaction` from the report APIs with the original
`TransactionRejection`, including its cause and `RecoveryRequirement`.
When the requirement is `Inspect` or `Unknown`, check recovery before
retrying. The existing `execute` and `apply_changes` methods return the Format
cause as `Error::Format` for compatibility.

Use the returned `CommandOutcome` directly with `ProjectTree::refresh_outcome`.
The tree uses session, manifest snapshot, operation epoch, captured resource
revisions and the codec context to scope observations. Reopen, recovery or a
missed outcome can require a rebuild. Refresh observations when another
writer may have changed the bytes. Inspection and provider output describe
what was observed and confer no domain or execution approval. Use
`domain_children_with_codec` to request native provider objects.

## File publication

`ProjectSession::create_with_outcome` returns `CreatedProject` with the new
session and Format Core's `FilePublicationOutcome`. A warning still leaves
the manifest installed and the session available. `export_package_with_outcome`
and `export_package_with_progress_and_outcome` return the same Format outcome
with durability status and any post-install warning. The progress callback
can cancel before installation and must avoid starting another write or
export on the same project.

Inspect a visible destination after a warning before retrying. The existing
`create_reported` and `export_package_reported` still expose the
`FilePublication` compatibility result.
