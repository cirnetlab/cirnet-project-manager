# Project ownership contract 0.1

This contract describes the development foundation. Applications use
`cirnet-project-manager`, which depends on the public Rust API of
`cirnet-format-project`. Domain owners supply codecs and object-tree providers.
The dependency points toward Format Core.

| Owner | Responsibility |
| --- | --- |
| `cirnet-project-manager` | EngineeringProject view, project and document lifecycle, project commands, logical hierarchy, lifecycle revision and artifact references |
| `cirnet-format-project` | Portable formats, manifest and registry, resource graph, document representations, codecs, migration, file transactions, integrity, recovery and packaging |
| `cirnet-contracts` | Shared versioned schemas, DTOs and cross-boundary contracts |
| `cirnet-interface` | Project Explorer presentation, selection, editor interactions and workspace state |
| `cirnet-remote` | Existing server persistence and authority, Lab authorization, leases and orchestration |
| `cirnet-cad` | Future CAD domain model, geometry, parametric operations, CAD codec and SolidCraft adapter |
| Domain engines | Authoritative engineering object models and operations, with their own object-tree projections |

The EngineeringProject view borrows the validated Format manifest. The
manifest and resource registry remain the portable authority. Configurations,
results and libraries appear through registered content and relationships.
Consumers supply logical grouping and ordering inputs to the tree without
extending the 1.0 manifest. Selection, expansion, active editors, viewport
state and cache files belong to applications or domain owners. Engineering
objects within a document can have provider-owned IDs without becoming
project resources.

A local content revision is the Format SHA-256 token used at the storage
boundary. A lifecycle revision describes a Project Manager semantic event.
Server revisions come from the currently authoritative service. Lifecycle
references are immutable values scoped to the local session in this
foundation. An artifact reference connects a project revision and registered
resource identity with its observed content token when available. Durability
and disclosure still follow their respective storage and service owners.

A `.cir3d` document owns placement and assembly of referenced models, including
instance identities, transforms, hierarchy, constraints and specific model
revisions when required. A registered `.circad` document stores the authoritative
CAD design, including parameters, geometry and CAD-local joints. Its domain
owner supplies authoring and semantic validation. Project Manager groups
registered CAD documents and legacy opaque `.circad` assets under CAD Models.
Registry identity and byte-level verification come from Format Core.

See [CIRNET Rules ownership routing](https://github.com/cirnetlab/cirnet-rules/blob/master/en/references/architecture-routing.md),
[CAD container architecture](https://github.com/cirnetlab/cirnet-format-project/blob/master/docs/en/architecture/cad-container-v1.0.md)
and the [CAD lifecycle](../guides/lifecycle.md#cad-document-lifecycle).

## Lifecycle publication and current observations

Session history records at most 256 local publication points. Each record
retains up to 32 resulting resource revisions, with a truncation flag.
The transaction outcome carries the full changed resource list. A no-op
does not advance history.

An artifact reference records current observed resource bytes and the
validated manifest digest at a session point. A different writer can
change document bytes while the manifest digest and the observing
session's publication history stay stable. The observation grants no
access and carries no guarantee of historical byte retention.

A retained project snapshot uses a verified Format package and a separate
archive digest under caller-controlled retention. Restoring it creates a
fresh session with the historical project contents. See the
[retained snapshot lifecycle](../guides/lifecycle.md#project-copies-and-retained-snapshots).
