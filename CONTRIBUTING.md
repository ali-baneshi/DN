# Contributing to dn-kernel

Thanks for considering a contribution.

`dn-kernel` consists of a CLI and runtime.
The public quality bar is predictable behavior, clear diagnostics, stable automation contracts, and aligned documentation.

## Project structure

- `apps/dn-cli`: command-line UX, rendering, and exit-code behavior
- `crates/dn-runtime`: profile loading, validation, scanning, diagnostics, report generation
- `docs/`: public operator, contributor, and compatibility documentation

## Contribution expectations

When changing user-visible behavior:

- update tests in the same patch
- update docs in the same patch
- update `CHANGELOG.md`
- update `docs/output.md` if the JSON contract changes

## Development setup

```bash
cargo build --workspace
cargo test --workspace
```

Recommended validation loop:

```bash
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
sh scripts/install-smoke.sh
```

## Useful smoke checks

```bash
cargo run -p dn-cli -- scan . --profile default --json --summary-only
cargo run -p dn-cli -- scan . --profile strict --json --fail-on medium
cargo run -p dn-cli -- scan . --profile strict --markdown
cargo run -p dn-cli -- rules --json
```

The thresholded scan can return exit code `2` when it reports a medium or
higher finding. `scripts/install-smoke.sh` builds and installs with Cargo's
offline mode, so the Rust toolchain and locked dependencies must already be
available locally.

## Code standards

- keep behavior deterministic where practical
- avoid panics for user-facing errors
- prefer structured diagnostics over opaque string failures
- preserve local-first behavior
- add regression coverage before merging behavior changes

## Communication

A strong issue or PR includes:

- exact command and flags used
- profile name/path
- whether behavior is local-review, CI-gating, or both
- expected vs actual behavior
- JSON payload or markdown output when relevant
- compatibility impact, if any
