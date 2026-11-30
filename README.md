# dn-kernel

`dn-cli` is a local repository scanner for developers and CI. It reads files
and applies ten deterministic, text-based rules. It can report findings with
file paths and line numbers in Markdown or schema-v2 JSON. The scanner does
not contact a network service, start language workers, or modify scanned files.

**A clean report is not proof that a repository is secure or fully scanned.**
The rules are narrow heuristics, not a compiler, complete secret scanner, or
data-flow analyzer. They can miss real problems and flag harmless code. Review
findings and use other tools appropriate to your project.

## Install

From a source checkout, install a Rust toolchain with `cargo`, then run:

```sh
cargo build --release --locked
cargo install --locked --path apps/dn-cli
```

The build is at `target/release/dn-cli`; `cargo install` also places
`dn-cli` in Cargo's bin directory, which must be on your `PATH`. Cargo may
need network access to download build dependencies. Once built, scanning does
not require Rust, Python, Java, Node, or the source checkout; the executable
still needs its platform's normal system libraries.

## Usage

```sh
dn-cli scan .
dn-cli scan . --profile strict --markdown
dn-cli scan . --profile strict --json
dn-cli scan path/to/file.py --markdown
dn-cli rules
dn-cli rules --json
```

The default text report contains counts and diagnostics, **not individual
findings**. Use Markdown or JSON to see each rule, severity, file, and line.
`rules` lists the built-in registry; it does not scan files.

`scan` accepts these options:

- `--profile <NAME|PATH>` selects a built-in or TOML profile.
- `--json` emits schema-v2 JSON; `--markdown` emits Markdown. They conflict.
- `--content` includes a bounded preview of each file in JSON only.
- `--hidden` includes hidden paths subject to ignore rules.
- `--fail-on <none|info|low|medium|high|critical>` sets the failure threshold.
- `--summary-only` omits file entries from the report.
- `--max-files <N>` sets a positive file limit for this scan.

Use `dn-cli --help`, `dn-cli scan --help`, or `dn-cli rules --help` for the
command-line reference; `dn-cli --version` prints the version. `--content`
can expose source code and credentials. It adds at most 1,024 characters from
the read prefix per file and has no visible effect on text or Markdown.
`--summary-only` removes file entries and previews, but preserves counts and
still applies `--fail-on`.

### Exit codes

| Code | Meaning |
| --- | --- |
| `0` | The scan completed without a runtime error or a reported finding meeting the requested failure threshold. This can include incomplete scans. |
| `1` | Argument, configuration, traversal, read, or output error. |
| `2` | At least one reported finding meets `--fail-on`. |

The default is `--fail-on none`, so findings alone do not produce exit code
`2`. The profile filters findings before the failure threshold is applied:
for example, the built-in `default` omits informational TODO findings even
with `--fail-on info`. The built-in `strict` profile includes them. There are
currently no low- or critical-severity rules, so `--fail-on critical` cannot
be tripped by the current registry.

### What the rules check

- Source TODO comments, specific Rust `unsafe` constructs, Python and Java
  wildcard imports, and certain empty exception handlers.
- Selected credential assignments, non-cryptographic random APIs assigned to
  credential names, and calls to specific MD5 or SHA-1 APIs.
- Certain dynamically assembled SQL queries and shell commands, and calls to
  specific deserialization APIs.

These are pattern matches, not a comprehensive review of those categories. The
scanner does not check dependency vulnerability databases or verify that a
matched value is actually sensitive or attacker-controlled.

## Scope and limitations

- The registry recognizes Rust (`.rs`), Python (`.py`), JavaScript
  (`.js`, `.jsx`), TypeScript (`.ts`, `.tsx`), Java (`.java`), Go
  (`.go`), PHP (`.php`), Ruby (`.rb`), shell (`.sh`, `.bash`), TOML
  (`.toml`), and files named `.env` or starting with `.env.`. Rule
  coverage differs by language; recognizing a file type does not mean every
  rule applies to it.
- Other file types, including Markdown, JSON, C, and C++, are not analyzed by
  the rules. They can still be read and included in `files_scanned`; a count
  of scanned files is not a count of files with applicable rules.
- Most matches depend on specific spellings on one line. Aliases, multiline
  expressions, indirect data flow, short or placeholder-like credentials,
  unsupported APIs, and unsupported languages can be missed. A finding does
  not establish that the matched code is exploitable.
- Directory scans skip hidden paths by default. `--hidden` does not override
  ignore rules, so even `.env` files may remain excluded. Traversal respects
  Git ignore settings, `.ignore` files, `.dn/ignore` patterns, and profile
  globs; it does not follow symlinks inside the tree.
- `.dn/ignore` uses one glob pattern per line, not Git's re-inclusion syntax;
  an invalid pattern is ignored without a diagnostic.
- Files with a NUL byte or invalid UTF-8 in the read prefix are skipped by
  default. A profile can allow NUL-containing text, but not invalid UTF-8.

See [the rule reference](docs/rules.md) for rule-specific examples and the
limits of its small precision test. [Output](docs/output.md) specifies JSON
fields and counts; [architecture](docs/architecture.md) describes data flow.

### Default bounds

| Limit | Default | Effect |
| --- | ---: | --- |
| `max_files` | 20,000 | Stop at the next candidate after the selected-file limit is reached. |
| `max_file_size_bytes` | 1 MiB | Skip a larger file. |
| `max_file_read_bytes` | 32 KiB | Analyze at most this many bytes of each selected file. |
| `max_total_bytes` | 50 MiB | Stop when the next candidate's full size would exceed the total selected-file size. |

The total-byte limit uses full file sizes, not the number of prefix bytes read.
Profiles can change these bounds; `--max-files` overrides the profile's file
limit. The limits do not bound all traversal work, CPU time, or memory use.

JSON's `truncated` is set when the file-count or total-byte limit stops the
scan. A file skipped for size, a file read only partially, or an ignored path
does not by itself set `truncated`. Inspect `files_skipped`,
`skipped_large_files`, `diagnostics`, and your expected file scope as well.
Even when those fields show no omissions, hidden or ignored paths, unsupported
file types, and unread portions of selected files may contain undetected issues.
Text output does not show `truncated`; use JSON or Markdown to inspect it.

Directory names are visited in sorted order at each level, and findings are
sorted by severity, line, and rule ID. Results also depend on the scan path,
file contents and metadata, profile, and local/global ignore settings. Timing
fields and the elapsed time in the summary change between runs.

## Profiles

The built-in `default` profile enables all ten rules and reports findings from
low severity upward. `strict` enables the same rules and also reports info.
Neither profile enables content previews.

A named profile at `<scan-root>/.dn/profiles/<name>.toml` overrides a built-in
of the same name. For a single file, named profiles resolve from its parent.
Use a trusted explicit TOML path or inspect JSON's `profile_source` when a
repository's local configuration should not control a CI scan. YAML,
inheritance, unknown fields or rule IDs, and zero limits are rejected.

For example, `.dn/profiles/focused.toml` can contain:

```toml
name = "focused"

[rules]
deterministic_rules = ["weak-hash-usage"]

[limits]
max_files = 500

[output]
severity_threshold = "low"
```

The `rules` section accepts `deterministic_rules` and `prioritize`;
prioritized enabled rules bypass the profile severity threshold.
`file_selection` accepts `include_hidden`, `include_binary`,
`include_globs`, and `exclude_globs`. If present, the top-level
`include_hidden` overrides `file_selection.include_hidden`; the CLI
`--hidden` enables it for that scan. `output.severity_threshold` accepts
`info`, `low`, `medium`, `high`, or `critical`. The available `limits`
fields are listed above. Built-in profiles exclude `.git/**`, `target/**`, and
`node_modules/**` through profile globs. If a custom profile contains a
`[file_selection]` table but omits `exclude_globs`, that list is empty rather
than inherited; add the desired exclusions explicitly. Ignore files still
apply separately.

## CI example

This POSIX shell example requires `jq` and `mktemp` in addition to `dn-cli`.
It checks that the built-in strict profile ran and that the report shows no
file-count or total-byte stop, skipped files, or diagnostics. Put the temporary
directory outside the scan root so the report is not itself scanned.

```sh
report=$(mktemp "${TMPDIR:-/tmp}/dn-report.XXXXXXXX") || exit 1
status=0
dn-cli scan . --profile strict --json --fail-on high > "$report" || status=$?

case "$status" in
  0|2) ;;
  *) printf 'Scanner failed; inspect stderr.\n' >&2; exit 1 ;;
esac

if ! jq -e '
  .profile_source == "builtin" and
  .truncated == false and
  .files_skipped == 0 and
  .skipped_large_files == 0 and
  (.diagnostics | length) == 0
' "$report" >/dev/null; then
  printf 'Review scan scope and diagnostics: %s\n' "$report" >&2
  exit 1
fi

printf 'Report: %s\n' "$report"
exit "$status"
```

Adjust the coverage checks for files intentionally skipped by your project.
These checks still cannot detect every omission described above. Protect the
report as a potentially sensitive artifact; the temporary file is not removed
by this example. Errors before a report is built are printed to stderr and may
leave no valid JSON, even when `--json` is set.

## Development

Run `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace`, and `sh scripts/install-smoke.sh` before
submitting changes. See [CONTRIBUTING.md](CONTRIBUTING.md) and
[SECURITY.md](SECURITY.md).
