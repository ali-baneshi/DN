# Output

Text is the default and contains counts and diagnostics, but no individual
findings or `truncated` field. `--markdown` emits Markdown and `--json` emits
schema-v2 JSON; the two flags are mutually exclusive. Text, Markdown, and JSON
use the same selected-file and finding counts. `--summary-only` omits file
entries and previews, but retains counts, diagnostics, and `--fail-on`
behavior. Findings and severity counts reflect the profile's rule and severity
filters, not every pattern encountered in the input.

`--fail-on` defaults to `none`, so findings do not change the exit status
unless a threshold is specified. Exit `2` means a reported finding met that
threshold; exit `1` means an argument, configuration, read, traversal, or
output error. Early errors are written to stderr and may produce no JSON even
with `--json`. A report containing runtime errors can be emitted before exit
`1`; a truncated report can exit `0`.

## JSON schema v2

The top-level names and JSON types below are the compatibility contract.
`schema_version` is the string `"2"`. All listed top-level fields are
present, including the legacy fields duplicated by `metadata` or `stats`.

| Object | Fields and types |
| --- | --- |
| Top level | Strings: `schema_version`, `root`, `profile`, `profile_source`, `worker`, `provider`, `summary`. Numbers: `files_discovered`, `files_scanned`, `files_selected`, `files_skipped`, `total_files`, `total_bytes`, `skipped_large_files`, `duration_ms`. Boolean: `truncated`. Objects: `metadata`, `stats`, `integrations`, `severity_breakdown`. Arrays: `errors`, `files`, `diagnostics`. |
| `metadata` | Strings: `root`, `profile`, `profile_source`, `command`. Number: `duration_ms`. Booleans: `truncated`, `summary_only`. |
| `stats` | Numbers: `findings_total`, `files_discovered`, `files_scanned`, `files_selected`, `files_skipped`. Object: `severity_breakdown`. |
| Either `severity_breakdown` | Numbers: `info`, `low`, `medium`, `high`, `critical`. |
| `integrations` | Objects `worker` and `provider`, each with booleans `enabled`, `used`, `strict`, all false, and string `mode`, always `"disabled"`. |
| `files[]` | String `path`, number `size`, array `findings`, optional string `content_preview`. |
| `files[].findings[]` | Strings `severity`, `rule`, `message`; optional strings `category`, `source`; optional numeric `line`. Retained rules produce line numbers. |
| `diagnostics[]` | Strings `level`, `source`, `code`, `message`; optional string `path`. |
| `errors[]` | Strings. |

`worker` and `provider` are retained as top-level strings as well as disabled
integration objects for v2 compatibility. `errors` and `diagnostics` both
report read or traversal failures, which cause exit code 1.

## Counts and ordering

`files_discovered` counts candidates visited after include/exclude filtering;
when a limit stops traversal, it is not a count of the entire tree.
`files_scanned` and `files_selected` count files whose bounded prefix was read
successfully, including unsupported file types that have no applicable rules.
`files_skipped` is discovered minus selected; it can include a candidate that
stopped the scan at a limit. `total_files` duplicates `files_discovered`;
`total_bytes` is the sum of selected files' full sizes, not bytes read.
`skipped_large_files` counts files above the per-file size limit. `truncated`
indicates that the file-count or total-byte limit stopped the scan.

`truncated: false` does not mean all content was analyzed: files above the
per-file limit, binary or invalid UTF-8 prefixes, hidden or ignored paths,
unsupported types, and content beyond the per-file read limit may be omitted.
Hidden and ignored paths are not included in `files_discovered` or
`files_skipped`. A size skip or read-prefix limit does not set `truncated`.
`files_skipped`, `skipped_large_files`, and `diagnostics` are useful coverage
signals, but none proves that all relevant content was checked.

Directories are visited in sorted name order at each level. Findings within a
file are sorted by descending severity, then line number, then rule ID. A
single-file target uses its basename as the file path. Two scans of the same
unchanged input, path, profile, and ignore environment produce identical JSON
after normalizing both `duration_ms` fields and the elapsed time embedded in
`summary`. The root and a loaded profile source can contain absolute paths.

In JSON only, `--content` adds an optional preview of at most 1,024 characters
from the bounded file prefix. Previews can contain credentials or sensitive
code; paths and finding metadata can also be sensitive. Previews are absent
when `--summary-only` removes the file entries.
