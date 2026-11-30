# dn-kernel

`dn-cli` scans a repository locally with deterministic text-based rules. It emits
text, Markdown, or schema-v2 JSON for developers and CI. It does not contact a
network service, launch workers, or modify source files. Findings are heuristic
and require review; they are not a replacement for semantic security analysis.

## Install

```sh
cargo build --release
cargo install --path apps/dn-cli
```

## Usage

```sh
dn-cli scan .
dn-cli scan . --profile strict --json --fail-on high
dn-cli scan . --markdown --content
dn-cli rules
dn-cli rules --json
```

`scan` accepts these options:

- `--profile <NAME|PATH>` selects a built-in or TOML profile.
- `--json` emits schema-v2 JSON; `--markdown` emits Markdown. They conflict.
- `--content` includes a bounded preview of each file in JSON.
- `--hidden` includes hidden paths subject to ignore rules.
- `--fail-on <none|info|low|medium|high|critical>` sets the failure threshold.
- `--summary-only` omits file entries from the report.
- `--max-files <N>` sets a positive file limit for this scan.

Use `dn-cli --help`, `dn-cli scan --help`, or `dn-cli rules --help` for the
command-line reference. Exit code `0` means success, `1` means a runtime or
configuration or argument error, and `2` means the threshold was reached.
`--summary-only` retains counts and still applies `--fail-on`.

## Profiles

The default `default` profile enables the registry and reports findings from
low severity upward. `strict` also includes informational findings. Neither
profile enables content previews; use `--content` explicitly.

A named profile at `<scan-root>/.dn/profiles/<name>.toml` takes precedence over a
built-in of the same name. Pass a TOML file path to `--profile` for an explicit
configuration. YAML and inheritance are not supported. See `docs/profiles.md`.

Traversal respects ignore rules and configured file and byte limits. Direct
file targets are supported. Directory entries are visited in sorted order at
each level; file and byte limits are applied in that order. Binary and invalid
UTF-8 inputs are skipped by default. Rules use bounded lexical patterns: they
can miss aliases, multiline expressions, and credentials that look like
placeholders. Findings still require review. Use `dn-cli rules --json` to
inspect IDs and severities; `docs/rules.md` lists examples and measured
precision. `docs/output.md` describes the report, and `docs/architecture.md`
describes the data flow.

## Development

Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace`, and `sh scripts/install-smoke.sh` before
submitting changes. See `CONTRIBUTING.md` and `SECURITY.md`.
