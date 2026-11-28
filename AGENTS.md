# CIRNET Project Manager repository instructions

Project Manager owns the EngineeringProject aggregate, lifecycle commands,
logical tree, lifecycle revisions and artifact references. Resolve ownership
using the [CIRNET Rules architecture routing](https://github.com/cirnetlab/cirnet-rules/blob/master/en/references/architecture-routing.md)
and follow the [CIRNET common agent rules](https://github.com/cirnetlab/cirnet-rules/blob/master/AGENTS.md).

- Verify the selected Format Core source pin, Cargo.lock and affected feature
  modes before changing the adapter.
- Keep Format Core as the authority for the manifest and registry, local byte
  revisions, validation, file transactions, recovery and packages. Pass owner
  codecs explicitly.
- Keep application presentation and session preferences in the application.
  Keep domain object trees and editing logic with their owners. Treat project
  references as references, with authorization remaining at its owning service.
- Record scope and evidence from builds, tests and benchmarks. Maintain paired
  EN/VI docs and the shared English major-version changelog. See
  [Verification](docs/en/verification.md).
- Confirm scope before changes to another repository, release publication or
  product integration.

Read the [ownership contract](docs/en/architecture/ownership-v0.1.md) for the
current foundation boundary and [LICENSE](LICENSE) for the existing GPLv3 text.
