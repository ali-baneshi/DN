# Output Formats

`dn-kernel` supports three output modes:

- text
- JSON via `--json`
- markdown via `--markdown`

Only one output mode is allowed per command.

## JSON schema v2

Top-level fields:

- `schema_version`
- `metadata`
- `stats`
- `integrations`
- `diagnostics`
- `root`, `profile`, `provider`, `worker`, `profile_source`: strings
- `files_discovered`, `files_scanned`, `files_selected`, `files_skipped`,
  `total_files`, `total_bytes`, `skipped_large_files`, `duration_ms`: numbers
- `truncated`: boolean
- `errors`, `files`: arrays
- `severity_breakdown`: object
- `summary`: string

### `metadata`

- `root`
- `profile`
- `profile_source`
- `command`
- `summary_only`
- `duration_ms`
- `truncated`

### `stats`

- `files_discovered`
- `files_scanned`
- `files_selected`
- `files_skipped`
- `findings_total`
- `severity_breakdown`

### `integrations`

Contains two objects:

- `worker`
- `provider`

Each reports enablement, mode, strictness, and usage. Both objects are retained for schema v2 compatibility and are always disabled.

### `diagnostics`

Structured diagnostics accompany the retained free-form `errors` list.

Each item contains:

- `level`
- `source`
- `code`
- `message`
- `path` optional

### `files`

Each file entry contains:

- `path`
- `size`
- `findings`
- `content_preview` optional

Each finding contains:

- `rule`
- `severity`
- `message`
- `category` optional
- `line` optional
- `source` optional

Local deterministic findings include `line` when the scanner can identify a concrete source line.

`--summary-only` leaves `files` empty while preserving all counts, severity
totals, diagnostics, and threshold behavior. File counts and findings totals
agree with text and Markdown. Direct file targets use their basename.

Directory traversal visits names in sorted order within each directory before
applying limits. Findings are sorted by descending severity within each file;
rules of equal severity retain registry order.

## Text output

Text output is summary-oriented and stable enough for human logs, but JSON is the compatibility surface for automation.

## Markdown output

Markdown includes:

- execution summary
- integration status
- severity totals
- grouped findings by file
- diagnostics section
- empty-state handling

## Content previews

`--content` enables short previews. Treat previews as potentially secret-bearing.
