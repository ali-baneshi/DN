# CLI Guide

`dn-cli` exposes a dual-mode surface: local review and CI-friendly gating.

## Commands

### `scan <path>`

Run a repository scan.

### `rules`

List the built-in deterministic rule registry. The retained `supports_fix` field is always false.

## Scan flags

- `--profile <name|path>`: built-in profile, local profile, or explicit file path
- `--json`: emit schema v2 JSON
- `--markdown`: emit markdown report
- `--content`: include bounded `content_preview`
- `--hidden`: include hidden files and directories
- `--fast`: run only the TODO and unsafe checks
- `--fail-on <none|info|low|medium|high|critical>`: return exit code `2` when threshold is reached
- `--summary-only`: keep summary/stats/diagnostics but emit an empty `files` array in JSON
- `--strict-integrations`: accepted but has no effect
- `--max-files <n>`: override profile file limit for this run

## Exit codes

- `0`: success, no threshold trip
- `1`: scan/runtime/configuration failure
- `2`: threshold was tripped or argument parsing failed

## Examples

```bash
dn-cli scan . --profile default
dn-cli scan . --profile strict --json --fail-on medium
dn-cli scan . --profile default --summary-only --json
dn-cli rules --json
```
