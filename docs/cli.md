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
- `--fail-on <none|info|low|medium|high|critical>`: return exit code `2` when threshold is reached
- `--summary-only`: keep summary/stats/diagnostics but emit an empty `files` array in JSON
- `--max-files <n>`: override profile file limit for this run

## Exit codes

- `0`: success, no threshold trip
- `1`: scan, runtime, configuration, argument, or output failure
- `2`: threshold was tripped, including with `--summary-only`

## Examples

```bash
dn-cli scan . --profile default
dn-cli scan . --profile strict --json --fail-on medium
dn-cli scan . --profile default --summary-only --json
dn-cli rules --json
```
