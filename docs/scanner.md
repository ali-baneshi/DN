# Scanner

`dn-kernel` scans repositories with predictable policy:

- include/exclude selection
- file and byte limits
- deterministic local rules

## File discovery

Scanning starts at the target root and uses ignore-aware traversal.
Hidden paths are excluded by default; use `--hidden` to include them.

Default excluded globs include:

- `.git/**`
- `target/**`
- `node_modules/**`

## Counters and semantics

- `files_discovered`: files that passed include/exclude globs
- `files_scanned`: files actually analyzed
- `files_selected`: files successfully analyzed, including in summary-only mode
- `files_skipped`: discovered files not analyzed
- `total_files`: compatibility alias for discovered count
- `skipped_large_files`: files skipped by size limit
- `truncated`: scan stopped because file or byte limits were reached

## Limits

Profiles and CLI overrides can define:

- `max_file_size_bytes`
- `max_file_read_bytes`
- `max_total_bytes`
- `max_files`

`--max-files` overrides the profile limit for the current run.

## Built-in rule library

The active profile selects from ten lexical rules. Each finding has a line
number. Comments and string literals are masked where appropriate, but the
scanner does not perform parsing, data-flow analysis, or whole-program review.
See `docs/rules.md` for scope, examples, and corpus measurements.

## Summary-only mode

`--summary-only` preserves metadata, stats, integrations, and diagnostics while emitting an empty public `files` array in JSON output.
This is useful for compact CI logs and artifact summaries.
