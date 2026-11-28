# Verification

Run from the repository root with the Git pin and lockfile in source control.

```sh
cargo fmt --all -- --check
cargo clippy --locked --all-features --all-targets -- -D warnings
cargo clippy --locked --no-default-features --all-targets -- -D warnings
cargo test --locked --all-features
cargo test --locked --no-default-features
cargo build --locked --release --all-features
cargo build --locked --release --no-default-features
cargo doc --locked --all-features --no-deps
cargo tree --locked -e normal
```

Format Core 0.2.0 is pinned at `ce25902acb6b68f046e3c23248648cce3e26a076`.
Compare the resolved Cargo.lock source and dependency graph to this pin.
Application integration, server authority and CAD runtime behavior require
separate evidence.

Review the working-tree identity, toolchain and platform of each result. Use
CIRNET Rules' product documentation checker for EN/VI pages, changed links
and the shared changelog. Label each observed check `PASS`, `FAIL`,
`NOT_RUN` or `BLOCKED`.

The [0.1.0 foundation qualification report](../history/v0.1.0-foundation-qualification.md)
records the initial Windows and portable results, benchmark distributions and
artifact digests.

## Qualify a local Format candidate

Keep the published Git pin and tracked lockfile while Format changes await
publication. For a two-Core qualification, use a scratch copy of this
repository and replace only the Format dependency source with the exact
local checkout. In that scratch lockfile retain all package versions and
remove the Format Git source line. Verify Cargo metadata resolves the local
manifest, then run the native, portable, MSRV, WASM check and representative
consumer against that overlay. Keep the local paths outside the tracked
configuration. Record the source hashes, tested revisions and dependency
identities in the qualification report.

After the exact Format source is approved and available on Git, update the
pin and regenerate the Manager lockfile. Repeat the two-Core checks with
that published pin.
