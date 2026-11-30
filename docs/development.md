# Development Guide

## Local setup

```bash
cargo build --workspace
cargo test --workspace
```

If you are working on profile/runtime behavior, add tests under:

- `crates/dn-runtime/src/lib.rs` unit tests for profile loading and scan semantics.
- `apps/dn-cli/tests/cli.rs` integration tests for CLI-facing behavior.
- `apps/dn-cli/tests/characterization.rs` and `tests/fixtures/characterization/` for output and scan characterization.

Use trusted local fixtures when testing profile behavior; avoid loading unknown profiles from untrusted sources in CI.

## Useful command workflows

- Format: `cargo fmt --all`
- Test: `cargo test --workspace`
- Build: `cargo build --workspace`
- Install smoke: `sh scripts/install-smoke.sh`
- CLI smoke checks:
  - `cargo run -p dn-cli -- scan . --profile default`
  - `cargo run -p dn-cli -- scan . --profile strict --json`
- `cargo run -p dn-cli -- scan . --profile strict --markdown`
- `cargo run -p dn-cli -- scan . --profile strict --json --content`
## Optional helpers

- `make scan` and `make scan-json` run sample scans over the repository.

## Release checks (recommended before tagging)

- `cargo fmt --all`
- `cargo check --workspace`
- `cargo test --workspace`
- `cargo run -p dn-cli -- scan . --profile default --json`
- `cargo run -p dn-cli -- scan . --profile strict --markdown`
- `CHANGELOG.md` updated for user-visible changes
- docs and command examples reviewed for behavior alignment
- version intentionally bumped for release
