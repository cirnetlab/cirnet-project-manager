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
budget. Use a revision-only context for bounded CAD observation and
relocation.

Use `ProjectSession::read_projection_context` to capture supported engineering
roots with their hard dependencies and schematic references from assemblies.
The context borrows the session manifest and owns a bounded read set. It
provides exact SHA-256 tokens and buffered engineering documents. Related
assets are hashed without buffering their payloads. Unknown representations
remain available through the existing transport and inspection APIs.
Context construction uses the same Format Core decode for the envelope and
engineering facts. The index checks the document digest against the bounded
read set and validates references against the selected manifest and revisions.

For a coordinated library update, capture the library and affected documents
with one read set. Prepare the corrected dependency digests, use fresh file
paths for the revised documents, and set the replacement manifest in the
same `ChangeSet`. Apply it with `apply_changes_report` and the captured
context. Pass the committed outcome to the logical tree before using its
updated observations.

`DuplicateDocument` copies a supported JSON envelope under a new
registry ID. The destination owner validator may reject its internal
identities. Use `DuplicateDocumentWith` and an explicit owner transform
for domain-level IDs and local references. The owner receives the old
and new registrations. The manager preserves protected extensions and
the selected representation, then Format validates the resulting bytes.
Opaque documents can relocate byte-exactly.

## CAD document lifecycle

Opt in to Manifest 1.1 using `format::CAD_MANIFEST_FORMAT_VERSION` on the
manifest before creating the project or through an explicit Format change
set. Register an owner-authored `.circad` with `Command::RegisterDocument`
and a `DocumentEntry` of kind `cad` marked with
`DocumentEntry::declare_cad_container`. Supply the matching writable owner
codec for registration and `SaveDocument`. The CAD schema version in the
entry matches the container header. Use the project resource ID for a
`.cir3d` assembly reference.

A legacy asset keeps its original bytes and opaque capability in CAD Models.
To promote an existing compatible container, capture a revision-only read
context and issue `Command::PromoteCadAsset { entry }` with the same ID and
path. The transaction selects Manifest 1.1 and preserves existing registry
extensions. Format Core verifies the required content before changing the
registry entry. Domain validity still requires the owner validator.

Call `ProjectSession::open_cad_document` and use the Format CAD reader for
metadata-first loading. `ProjectSession::inspect_document` verifies required
content before reporting its structural and codec capabilities.
`ProjectSession::validate_cad_document` invokes the owner validator
explicitly. For the logical tree, `ProjectTree::observe_cad_document` uses
a session-bound revision-only read context. This lets the tree report an
observation without buffering the entire CAD document.

Rename, relocate, unregister and transfer a registered CAD document with
the existing lifecycle and package commands. CAD relocation uses a
revision-only basis and verifies a byte-exact copy. CAD editing, duplication
of domain identities, feature trees and joint semantics belong to the CAD
owner.

For CAD schema migrations, the selected Format Core supplies the
validation semantics. Use a qualified Format revision that validates the
source, the registered transition and the target before publication.
Use the report APIs to carry the exact rejection and its recovery status
to the caller.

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

## Project copies and retained snapshots

`save_as` publishes a working copy under the original project identity.
`duplicate_project` requires a fresh project ID. It preserves resource IDs
and exact document and asset bytes inside that new project. Both operations
use verified package publication and a new destination. After moving a
working directory, `reopen_relocated` checks the exact manifest revision
and starts a fresh session at the supplied path. It loads engineering
content on demand.

`capture_snapshot` prepares a Stored Format Core package, hashes the staged
archive and installs it at a new `.cirpkg` path. Keep the file and digest in
caller-owned storage for as long as the revision must be restorable. Choose
the retention policy and remove expired archives through that storage.
Package members have their own exact byte counts and content digests.
The archive digest is distinct from a session revision and a manifest
revision. Capture returns the exact source manifest revision separately.
Restore reconstructs the canonical package manifest, so noncanonical
working manifest formatting can change. The publication outcome reports
directory durability independently from whether the archive was installed.

Reopen a retained archive using `ProjectSnapshot::open` with its saved digest.
`restore` hashes the archive as it stages a private bounded copy, then uses
the verified import workflow to publish to a new working directory.
`capture_snapshot_with_progress` and `restore_with_progress` accept
cooperative cancellation before installation. The new
session keeps the historical project identity. Restore a branch as a new
identity with `duplicate_project`.
