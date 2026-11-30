# CIRNET Project Manager version 0 changelog

[Changelog index](README.md)

## Unreleased

### Added

- Capture bounded engineering projections with project and resource revisions.
- Exercise coordinated library, schematic and assembly updates in a five-format project.
- Support cancellation during retained snapshot capture and restoration.

- Capture, reopen and restore caller-retained project archives with an
  exact snapshot digest and Format Core publication outcomes.
- Duplicate a project under a fresh project ID while preserving scoped
  resource IDs, and reopen a relocated manifest at its exact revision.

- Register Profile 1.1 CAD containers in CAD Models and keep legacy `.circad`
  assets available for byte-preserving transfer or explicit same-ID promotion.
- Inspect CAD with a seekable source, validate with owner codecs, and use
  the existing revision, transaction, recovery and package workflows.
- Add session-bound read contexts and owner-controlled document duplication.
- Bind tree observations to session, resource, content and codec context.
- Record bounded resource revisions and distinguish current artifact observations from history.
- Add digest-only read contexts and document snapshot capture with a caller-defined buffer budget.
- Expose typed transaction rejections and Format Core creation and package export outcomes.

### Changed

- Pin Format Core 0.2.0 to the frozen Foundation closure revision `9da9a3f`.
- Document the CAD migration validation contract and how to qualify the
  corrected Format candidate with an isolated dependency selection.

- Pin Format Core 0.2.0 at `96be1206534e337b2b05f7942aeb2474a3a56cf6` for authored engineering schema 1.1.
- Hash retained archives during private staging before verified import.
- Capture artifact reference digests without retaining document payloads.

### Fixed

- Pin Format Core to `ac2281a` for the checked engineering decode API used
  by projection contexts.

- Verify that rejecting an invalid CAD migration source preserves Manager
  revisions, original bytes and recovery diagnostics.

- Reject command contexts from identical working copies and invalidate stale tree observations.
- Preserve typed publication warnings through project creation and package export.

## v0.1.0 — Development foundation

### Added

- Introduce the EngineeringProject view, project and document lifecycle
  commands, logical tree and domain provider boundary.
- Track local lifecycle revision and artifact references while delegating byte
  revisions, transactions, recovery and packaging to pinned Format Core.
- Document the ownership contract and route future CAD document work to the
  proposed container architecture.

**Sources**

- [Version manifest](../../Cargo.toml)
- [Ownership contract](../en/architecture/ownership-v0.1.md)
- [Verification instructions](../en/verification.md)
