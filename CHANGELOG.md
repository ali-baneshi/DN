# Changelog

## [Unreleased]

### Changed

- Clarify rule coverage, scan limits, incomplete-scan exit behavior, and CI reporting guidance without changing scanner behavior.
- Replace conflicting and non-enforcing workflows with a single CI workflow for formatting, clippy, tests, and an installation smoke check.
- Track the Cargo lockfile and stop tracking generated C build outputs and scan caches.
- Route deterministic scans through the rule registry, add line numbers to existing text matches, and invalidate old scan cache entries.
- Remove mock and Ollama provider review, AI profile settings, and the HTTP client; schema v2 provider status is always disabled.
- Remove all external workers, worker profiles and protocol crates, and `--python-worker`; schema v2 worker status is always disabled. Worker-specific kernel, Java, TypeScript, and Python findings are no longer available.
- Remove the `kernel-c` built-in and profile file with their kernel-specific file selection.
- Remove persistent scan caching and its SHA-256 dependency; existing cache files are left untouched.
- Remove `review`, `fix`, `doctor`, `profiles`, and `validate-profile`, along with automatic source rewriting and exit code `3`. The rule-list `supports_fix` field remains present and is always false.
- Replace the profile zoo with `default`, `strict`, and local TOML; remove YAML, inheritance, and profile-enabled content previews. Local profiles override built-ins and file limits apply unless overridden by `--max-files`.
- Remove the untested composite action and obsolete profile examples.
- Remove unused tracing, error, and serialization dependencies from the workspace manifests.
- Align text, Markdown, and JSON counts and command names; summary-only threshold checks use the retained totals. Argument and output failures now exit with code 1, reserving code 2 for `--fail-on`.
- Remove the obsolete `--fast`, `--strict-integrations`, and `--md` flags. Sort directory traversal before limits, identify direct files by basename, and skip binary or invalid UTF-8 inputs by default.
- Narrow the registry to ten line-aware rules measured against labeled positives and negatives. Remove `possible-secret`, `large-file`, `deprecated-api`, `hard-to-read-function`, `debug-print`, `commented-out-code`, `network-without-timeout`, `path-traversal-join`, and `assert-or-panic-in-production`; these broad checks produced noise or lacked enough context.
- Remove the unverified Docker, Nix, and Homebrew packaging. The release and install smoke runs a copied standalone binary outside the source tree.
- Consolidate the documentation around installation, architecture, output, and measured rules; remove the obsolete worker and AI environment template.

### Tests

- Characterize scan output and current rule behavior using isolated fixture trees.

## [1.0.0] - 2026-05-19

### Added

- Expand practical deterministic coverage across Rust, Python, JavaScript, TypeScript, Java, Go, PHP, Ruby, and Shell/Bash.
- Deepen Java and TypeScript worker coverage for higher-signal repository review.
- Add safe autofix support for more low-risk cleanup findings.
- Add GitHub-oriented release, docs, and community scaffolding for open-source maintenance.

### Changed

- Stabilize the repository around schema version `2` and structured diagnostics as the main automation surface.
- Reduce false positives in local rules while improving common false-negative paths for security and reliability findings.
- Clarify adoption, compatibility, and operational guidance for first-time open-source users.

### Notes

- `ollama` remains experimental and local-only by design.
- Worker and provider integrations remain opt-in; deterministic scanning remains the default trust base.


### Added

- Expand the deterministic multi-language rule registry to 19 built-in rules in the Rust core runtime.
- Add `dn-cli rules` for inspecting the rule registry.
- Add `dn-cli fix` with safe autofix support for `todo-comment` and `debug-print`.
- Add release/distribution scaffolding: release workflow, Homebrew formula starter, and official composite GitHub Action.
- Add Java and TypeScript worker entrypoints alongside the existing Python worker path.

- Add schema v2 report contract with `metadata`, `stats`, `integrations`, `diagnostics`, and per-finding `origin`.
- Add CLI subcommands `profiles list`, `profiles show`, `validate-profile`, and `doctor`.
- Add scan flags `--fail-on`, `--summary-only`, `--strict-integrations`, and `--max-files`.
- Add community/release files: `SUPPORT.md`, `RELEASE.md`, `CODEOWNERS`, `docs/compatibility.md`, and `docs/threat-model.md`.
- Add GitHub workflows for smoke validation and docs consistency checks.
- Add more tracked profile templates under `examples/profiles/` for CI, maintainer review, and legacy audit workflows.

### Changed

- Replace free-form runtime `errors` output with structured `diagnostics` in the public JSON contract.
- Improve Markdown output to include execution summary, integration status, and diagnostics.
- Strengthen profile validation and integration diagnostics for open-source usage.
- Reduce secret-detection false positives by suppressing obvious placeholders, examples, comments, and env-indirection patterns.
- Improve false-negative coverage for secret-like findings across `=`, `:`, JSON-style, and single-quoted assignments.
- Restrict `ollama` provider endpoints to local-only targets and validate worker protocol versions more strictly.

### Notes

- JSON automation consumers should migrate to schema version `2`.
- `ollama` remains experimental; `mock` remains testing-only.

## [0.1.0] - 2026-05-14

- Add initial CLI runtime with profile-driven repository scanning.
- Add built-in profiles and local profile loading with inheritance.
- Add optional Python worker integration and provider abstraction.
- Add deterministic/local + suspicious/AI-style provider pipeline.
- Add plain-text, JSON, and Markdown output formats.
- Add robust tests for hidden files, profile loading, worker path, and errors.
