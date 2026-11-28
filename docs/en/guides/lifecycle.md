# Working project lifecycle

Open the manifest before requesting document bodies. Inspect registry data,
use the resource graph for incoming and outgoing links and build the logical
tree from metadata. Domain providers can supply child objects on demand.
Keep editor selection and expanded branches in the application.

Capture a validated read set for every resource whose bytes inform a write.
Call `ProjectSession::prepare` with the typed `Command` and the read set.
Execute the prepared command with the owner `CodecRegistry`. The
`CommandOutcome` exposes the Format transaction result and the session
revision. Publication advances the session revision. Reopen or
re-read after a conflict. A published outcome can carry a durability or
cleanup warning, so inspect recovery before retrying.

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
Use a new directory for package publication. `PreparedImport` holds verified staging before destination publication. Follow Format Core's
recovery states for an incomplete transaction or import.

Undo belongs to the project or domain commands that model the intended
semantics. Files left by an unregister operation or interrupted publication
require review of ownership and current references before cleanup.

## Session context and duplication

A `ReadContext` wraps the original Format tokens and belongs to the
session that captured it. Prepare commands, revalidate reads and apply
explicit Format batches in that session. Opening or making a Save As copy
starts a different session even when the manifest and bytes are identical.

`DuplicateDocument` copies a supported JSON envelope under a new
registry ID. The destination owner validator may reject its internal
identities. Use `DuplicateDocumentWith` and an explicit owner transform
for domain-level IDs and local references. The owner receives the old
and new registrations. The manager preserves protected extensions and
the selected representation, then Format validates the resulting bytes.
Opaque documents can relocate byte-exactly.

Use the returned `CommandOutcome` directly with `ProjectTree::refresh_outcome`.
The tree uses session, manifest snapshot, operation epoch, captured resource
revisions and the codec context to scope observations. Reopen, recovery or a
missed outcome can require a rebuild. Refresh observations when another
writer may have changed the bytes. Inspection and provider output describe
what was observed and confer no domain or execution approval. Use
`domain_children_with_codec` to request native provider objects.

For create and export, the reported APIs distinguish ordinary publication
from a post-install durability warning. Inspect or reopen the visible
destination after a warning. A transaction rejection may leave staging.
Call `inspect_recovery` before repeating a failed operation when needed.
Manager retains this compatible error path for the published Format pin.
Format Core also exposes a separate typed transaction rejection report.
