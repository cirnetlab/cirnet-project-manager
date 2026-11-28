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
