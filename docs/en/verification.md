# Verification

Run from the repository root with the tracked Git pin and lockfile.
Project Manager 0.1.0 selects Format Core `=0.2.0` at
`9da9a3fdf37ba757b34146d81cc7c1666ec8bf87` with dependency default features
disabled. The Manager's default `native` feature enables Format Core's
`native` feature. `--no-default-features` selects the portable Manager.

```sh
cargo metadata --locked --format-version 1 --all-features
cargo metadata --locked --format-version 1 --no-default-features
cargo tree --locked --all-features -e features --invert cirnet-format-project
cargo tree --locked --no-default-features -e features --invert cirnet-format-project
```

Compare the Format package's source in Cargo metadata and `Cargo.lock`.
The Git URL must be `https://github.com/cirnetlab/cirnet-format-project.git`,
and both the `rev` query and the resolved commit fragment must match the pin.
Check that each graph resolves a single Format Core, carries no path
override and enables `native` only in the native lane. The dependency edge
runs from Project Manager to Format Core.

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-features --all-targets -- -D warnings
cargo clippy --locked --no-default-features --all-targets -- -D warnings
cargo test --locked --all-features
cargo test --locked --no-default-features
cargo build --locked --release --all-features
cargo build --locked --release --no-default-features
cargo doc --locked --all-features --no-deps
cargo +1.89.0 test --locked --all-features
cargo +1.89.0 check --locked --no-default-features --target wasm32-unknown-unknown
cargo run --locked --all-features --example qualified_consumer -- NEW_OUTPUT_DIRECTORY
```

Give the representative consumer a new output directory. The portable WASM
check compiles the library for the target. Application integration, server
authority and CAD runtime behavior require separate evidence.

Use the [existing CI workflow](../../.github/workflows/verify.yml) for Windows,
Linux and macOS qualification. Record the working-tree identity, exact
resolved dependency, toolchain and platform for each result. Record local
results separately from CI runs for that source. Use CIRNET Rules' product
documentation checker for EN/VI pages, changed links and the shared
changelog. Label each check `PASS`, `FAIL`, `NOT_RUN` or `BLOCKED`.

The [0.1.0 foundation qualification report](../history/v0.1.0-foundation-qualification.md)
records the initial Windows and portable results, benchmark distributions and
artifact digests. The [Pre-CAD qualification report](../history/v0.1.0-precad-qualification.md)
records the earlier local cross-Core candidate. Record each later Git-pinned
pair and its observed checks in a separate verification record.

The [final integration qualification](../history/v0.1.0-final-integration-qualification.md)
records the local checks with the corrected Format Git pin. Review the
separate CI and human acceptance gates in that record.

The [engineering foundation qualification](../history/v0.1.0-engineering-foundation-qualification.md)
records the typed Format candidate, Manager snapshot checks and comparative
benchmarks for the local pair.

The [unified foundation qualification](../history/v0.1.0-unified-foundation-qualification.md)
records the Project Manager and Contracts candidate checks at the earlier Format revision.

## Qualify a local Format checkout

If the exact Git revision is missing from the Cargo cache, qualify the clean
local checkout at that commit in a scratch copy of the Manager. Replace only
the Format dependency source in the scratch manifest and remove its Git
source line in the scratch lockfile. Verify Cargo metadata and the feature
graph before running the same checks. Report exact Git resolution separately.

The ordinary native test suite includes the retained schematic regression
and the authored five-format project. The latter exercises dependency
conflicts, coordinated writes, tree refresh, verification, and restoration.
