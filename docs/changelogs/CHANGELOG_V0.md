# CIRNET Project Manager version 0 changelog

[Changelog index](README.md)

## Unreleased

### Added

- Add session-bound read contexts and owner-controlled document duplication.
- Bind tree observations to session, resource, content and codec context.
- Record bounded resource revisions and distinguish current artifact observations from history.

### Fixed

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
