# dn-kernel audit

This audit records the original baseline and the implemented scanner contract.
Baseline references use `git show 114dea3:<path>`; current references use
the checked-in files. The measurements below are from the Linux environment
and commands shown, not claims about every platform or repository.

## Baseline and evidence

The baseline was `114dea3e07e790de7589873f0ed8abd2586fce9b`
(`git log -1 --format='%h %H %s'` printed `114dea3 hardening-00`).
The original working tree was dirty:

```text
$ git status --short --branch --untracked-files=all
## main...origin/main
 M .dn-cache
?? tests/c/.dn-cache
$ rustc --version
rustc 1.99.0 (b940084d7 2026-09-28) (Arch Linux rust 1:1.99.0-1)
$ cargo --version
cargo 1.99.0 (5f94df478 2026-08-27) (Arch Linux rust 1:1.99.0-1)
$ uname -a
Linux alihpmanj 6.12.112-1-MANJARO #1 SMP PREEMPT_DYNAMIC Sat, 03 Oct 2026 15:03:13 +0000 x86_64 GNU/Linux
```

The baseline was exported into an isolated temporary tree before running scans,
because its cache and worker tests could write into the checkout
(`git show 114dea3:crates/dn-runtime/src/lib.rs | rg -n 'cache|write'`;
`git show 114dea3:workers/c/Makefile`). The first network-restricted
`CARGO_NET_RETRY=0 CARGO_HTTP_TIMEOUT=10 cargo test --workspace` failed
downloading `bitflags 2.11.1` with
`Could not resolve host: static.crates.io`. A later network-enabled
`cargo test --workspace` passed 21 CLI and 15 runtime tests; after download,
`cargo test --workspace --offline` passed the same tests. Baseline
`cargo clippy --workspace --all-targets -- -D warnings` and
`cargo build --release` passed, but `cargo fmt --all --check` reported
formatting differences. An offline `cargo install --path apps/dn-cli --root
<temporary-root> --locked` also passed while the build source existed.

The prebuilt and newly built baseline binaries agreed on these isolated scans;
the rebuilt binary was authoritative:

```text
$ dn-cli scan . --profile quick --json
files_discovered=95  files_scanned=91  files_selected=91
severity_breakdown: info=4 low=0 medium=0 high=20 critical=0
summary: Scanned 95 files (91 scanned), 24 findings in 10ms

$ dn-cli scan tests/c --profile quick --json
files_discovered=16  files_scanned=16  files_selected=16  findings=0

$ dn-cli scan tests/c --profile kernel-c --json
files_discovered=0  files_scanned=0  files_selected=0  worker=c  findings=0

$ dn-cli validate-profile profiles/kernel-c.toml
error: parse toml profile .../profiles/kernel-c.toml
exit status: 3

$ dn-cli scan . --profile quick --summary-only --fail-on high
command=disabled  files_selected=0  findings=0
summary=Scanned 95 files (91 scanned), 24 findings in 22ms
exit status: 0
```

The baseline self-scan reported high `possible-secret` and `unsafe-usage`
matches in prose and source, without line numbers. Its substring checks and
`line: None` are visible with `git show
114dea3:crates/dn-runtime/src/lib.rs | sed -n '1079,1144p'`. The summary-only
threshold failure follows from `git show 114dea3:apps/dn-cli/src/main.rs |
sed -n '254,275p'`, which checks the cleared file array.

## What the scanner does now

```text
Cli::try_parse -> scan options -> scan_repository
  -> built-in or local TOML profile -> sorted ignore-aware traversal
  -> size/byte bounds -> UTF-8 prefix -> analyze_registered_rules
  -> profile filtering -> ordered findings, counters, diagnostics
  -> text / Markdown / JSON v2 -> exit 0, 1, or 2

Cli::try_parse -> rules -> the same registry's metadata
```

CLI parsing and dispatch are at `apps/dn-cli/src/main.rs:295`; scan option
construction and the runtime call are at `apps/dn-cli/src/main.rs:213`.
Profile resolution begins at `crates/dn-runtime/src/lib.rs:562`; sorted
traversal, limits, and the registry call are at
`crates/dn-runtime/src/lib.rs:590`. The registry and lexical analyzer are at
`crates/dn-runtime/src/rules.rs:13` and
`crates/dn-runtime/src/rules.rs:408`. The v2 structures are at
`crates/dn-runtime/src/lib.rs:200`; rendering and threshold handling are at
`apps/dn-cli/src/main.rs:165` and `apps/dn-cli/src/main.rs:200`.
Text is a summary; Markdown and JSON carry individual findings
(`docs/output.md`, `apps/dn-cli/tests/contract.rs:155`).

## Claims versus reality

The rows group the claims in the remaining public documentation, changelog, and
CI by topic. Historical changelog entries describe earlier releases; the
Unreleased section records removals (`CHANGELOG.md`).

| Claim | Evidence and result |
| --- | --- |
| README: local native scanner, no worker or network service. | Runtime source has no worker/provider execution path (`crates/dn-runtime/src/lib.rs:590`); the copied-binary smoke runs with an empty `PATH` (`scripts/install-smoke.sh`). A representative process/network trace is recorded under Distribution. |
| README: commands, flags, exit codes, profiles and limits. | `apps/dn-cli/tests/contract.rs:70` compares help with README, executes its TOML example and checks selection; `apps/dn-cli/tests/characterization.rs:388` tests thresholds; `crates/dn-runtime/src/lib.rs:859` checks defaults. |
| README: success and `truncated: false` do not prove complete coverage. | A file-count-limited scan can exit 0 before a finding (`apps/dn-cli/tests/contract.rs:337`); a read-prefix limit can hide a finding without setting `truncated` (`apps/dn-cli/tests/contract.rs:357`); an oversized file can be skipped with `truncated: false` (`apps/dn-cli/tests/contract.rs:243`). |
| README: unsupported files can count as scanned without rule analysis. | A Markdown file is selected and produces no findings even with matching source patterns, while the same Python content produces findings (`apps/dn-cli/tests/contract.rs:380`; `crates/dn-runtime/src/rules.rs:376`). |
| README: recognized extensions and custom selection behavior. | Rule applicability for each documented extension is checked at `apps/dn-cli/tests/contract.rs:431`; a custom `[file_selection]` table does not inherit built-in exclusion globs (`apps/dn-cli/tests/contract.rs:457`). |
| README: `.dn/ignore` uses globs rather than Git re-inclusion and ignores invalid patterns without a diagnostic. | Both cases are exercised by `apps/dn-cli/tests/contract.rs:474`; parsing and matching are implemented at `crates/dn-runtime/src/lib.rs:340`. |
| README and `docs/architecture.md`: sorted, bounded, ignore-aware local traversal. | `crates/dn-runtime/src/lib.rs:590`; ordering, boundaries, ignore rules, hidden files, binary data, and symlink loops are tested in `apps/dn-cli/tests/contract.rs:193`. |
| `docs/output.md`: stable v2 keys/types, matching counts and summary semantics. | Serde structs are at `crates/dn-runtime/src/lib.rs:13`; the normalized JSON golden is `tests/fixtures/characterization/golden/scan.json`; parity and output errors are tested in `apps/dn-cli/tests/contract.rs:155` and `apps/dn-cli/tests/contract.rs:322`. |
| `docs/rules.md`: registry IDs, severities, examples and measured precision. | `apps/dn-cli/tests/precision.rs:25` measures the labeled corpus and `apps/dn-cli/tests/precision.rs:114` compares documented IDs/severities with the registry. The result is specific to the small corpus, not real-world accuracy. |
| `CONTRIBUTING.md`: the required local quality commands. | `.github/workflows/ci.yml` runs the same formatting, strict clippy, tests, and install smoke commands without an error-suppression suffix. |
| `SECURITY.md`: previews and reports may expose sensitive text. | `--content` copies up to 1,024 characters from the read prefix into JSON (`crates/dn-runtime/src/lib.rs:712`); the content flag is tested at `apps/dn-cli/tests/characterization.rs:154`. |
| `CHANGELOG.md`: subsystem, flag, and rule removals. | `git log --oneline 114dea3..HEAD` records the slices; removed commands and flags are tested at `apps/dn-cli/tests/cli.rs:310` and `apps/dn-cli/tests/characterization.rs:203`. |
| CI: exactly one enforcing workflow. | `git ls-files .github/workflows` prints only `.github/workflows/ci.yml`; its commands and lack of `|| true` are visible in that file. |

At baseline the README said the 19-rule registry always ran and advertised
`v1.1.0`; `git show 114dea3:README.md | sed -n '130,132p;188p'`
shows those claims, while `git show 114dea3:crates/dn-runtime/src/lib.rs |
sed -n '1628,1632p'` shows the five-rule local call and `git show
114dea3:Cargo.toml | sed -n '11p'` shows version `1.0.0`.

## Defect register

| Severity | Baseline defect and evidence | Resolution and verification |
| --- | --- | --- |
| Critical | Summary-only cleared findings before `--fail-on`; the high-threshold baseline scan exited 0 (Baseline and evidence). | Thresholds use severity totals and work in summary-only mode (`apps/dn-cli/src/main.rs:200`, `apps/dn-cli/tests/characterization.rs:388`). |
| High | Cached findings and previews were reused without preserving profile/output distinctions (`git show 114dea3:crates/dn-runtime/src/lib.rs | sed -n '1600,1627p'`). | Cache deleted; repeated scans and preservation of an existing cache file are tested at `apps/dn-cli/tests/characterization.rs:140`. |
| High | Scan used five broad line-less substring checks while the advertised registry was called by `fix` (`git show 114dea3:crates/dn-runtime/src/lib.rs | rg -n 'run_local_rules_fast_aware'`; `git show 114dea3:apps/dn-cli/src/main.rs | rg -n analyze_registered_rules`). | One registry produces line-aware findings (`crates/dn-runtime/src/lib.rs:698`); precision is measured below. |
| High | `fix` deleted matched lines and rewrote wildcard imports unless dry-run (`git show 114dea3:apps/dn-cli/src/main.rs | sed -n '620,648p'`). | The command is removed, and rejected commands do not modify a fixture (`apps/dn-cli/tests/cli.rs:310`). |
| High | Worker lookup embedded the build-machine source path (`git show 114dea3:crates/dn-runtime/src/worker/registry.rs | sed -n '32p'`). | Workers are removed; the standalone release and installed binary are exercised by `scripts/install-smoke.sh`. |
| High | Baseline CI and ignore files had conflict markers, and clippy could not fail (`git show 114dea3:.github/workflows/ci.yml | rg -n '^(<<<<<<<|=======|>>>>>>>)'`; `git show 114dea3:.github/workflows/clippy.yml | rg -n 'clippy'` prints `... -D warnings || true`). | One enforcing workflow remains (`.github/workflows/ci.yml`); final hygiene commands are below. |
| Medium | `--strict-integrations` was parsed but not used (`git show 114dea3:apps/dn-cli/src/main.rs | rg -n strict_integrations` prints only the declaration). The kernel profile failed validation and selected no subtree files (Baseline and evidence). | Flag and kernel profile removed; rejection is tested at `apps/dn-cli/tests/characterization.rs:203` and `apps/dn-cli/tests/cli.rs:100`. |
| Medium | Text output printed the worker as command and contradicted JSON counts in summary-only mode (Baseline and evidence). | All three formats agree on command and counts (`apps/dn-cli/tests/contract.rs:155`). |
| Low | Baseline tracked C binaries/objects and a cache, ignored `Cargo.lock`, and had 16 `docs/` files (`git ls-tree -r --name-only 114dea3 -- workers/c .dn-cache Cargo.lock`; `git show 114dea3:.gitignore | rg -n Cargo.lock`; `git ls-tree -r --name-only 114dea3 -- docs | wc -l` prints 16). | Generated artifacts were untracked, the lockfile is tracked, and `git ls-files docs` lists three files. User cache bytes remain intact (Hygiene). |

## Blunt verdict

The baseline was not production-ready: its CI could pass broken code, its CI
threshold could silently succeed on high findings, its advertised rule engine
was not the scan engine, its findings were noisy and line-less, and installed
workers depended on the build tree (Defect register and Baseline and evidence).

The reduced scanner now implements the documented local contract and passes the
checks below. It is not a comprehensive security analyzer: the retained
single-line lexical rules miss aliases, multiline flows, and placeholder-like
real credentials. A 37-positive curated corpus cannot establish production
precision on unrelated repositories (`docs/rules.md`,
`tests/fixtures/precision/labels.tsv`).

## Feature decision matrix

LOC values include Rust unit tests embedded in source files. Current source is
2,063 lines: 385 CLI, 1,056 runtime, and 622 rules (`wc -l
apps/dn-cli/src/main.rs crates/dn-runtime/src/{lib,rules}.rs`). The original
Rust source was approximately 5,560 lines; the original registry was 1,154
lines and provider 335 lines (`git show 114dea3:crates/dn-runtime/src/rules.rs
| wc -l`; `git show 114dea3:crates/dn-runtime/src/provider.rs | wc -l`).

| Subsystem | LOC / runtime dependencies | Unique value and evidence of use | Decision | Replacement test |
| --- | --- | --- | --- | --- |
| CLI and reporting | 385 Rust lines; `clap`, `serde_json`, runtime | Command parsing, rendering, exit behavior (`apps/dn-cli/src/main.rs:30`) | Keep | `apps/dn-cli/tests/contract.rs`, `apps/dn-cli/tests/characterization.rs` |
| Runtime, traversal, profiles | 1,056 Rust lines; `anyhow`, `globset`, `ignore`, `serde`, `toml` | Local selection and bounded scans (`crates/dn-runtime/src/lib.rs:590`) | Keep two built-ins and TOML | Boundary/profile tests in `apps/dn-cli/tests/contract.rs` |
| Registry | 622 Rust lines; runtime only | One metadata and detector source (`crates/dn-runtime/src/rules.rs:13`) | Unify; retain ten measured rules | `apps/dn-cli/tests/precision.rs` |
| Five baseline heuristics | Embedded in old runtime; no unique dependency | Used by old scan but duplicated registry concepts (`git show 114dea3:crates/dn-runtime/src/lib.rs | sed -n '1079,1144p'`) | Unify or delete noisy behavior | Golden output and precision corpus |
| Cache | Embedded in old runtime; `sha2` | Reused scans, with no measured speed requirement (`git show 114dea3:crates/dn-runtime/src/lib.rs | rg -n SCAN_CACHE_VERSION`) | Delete | `apps/dn-cli/tests/characterization.rs:140` |
| AI/provider | 335 baseline lines; `reqwest` and optional endpoint | Mock/Ollama review (`git show 114dea3:crates/dn-runtime/src/provider.rs`); no evidence of external use was supplied | Delete | Disabled v2 integration checks in `apps/dn-cli/tests/cli.rs:57` |
| Workers, IPC, worker crate | Baseline C/Python/JS workers and Rust orchestration; child runtimes, `dn-ipc`, `which` | Worker-specific findings (`git ls-tree -r --name-only 114dea3 -- workers crates/dn-ipc crates/dn-workers`); no evidence of external use was supplied | Delete | Standalone smoke and disabled integration test |
| Fix, doctor, profile commands, review alias | Embedded in old CLI | Source rewriting and diagnostics (`git show 114dea3:apps/dn-cli/src/main.rs | rg -n 'Commands::'`) | Delete | `apps/dn-cli/tests/cli.rs:310` |
| Packaging and docs | Baseline 16 `docs/` files plus Docker/Nix/Homebrew (`git ls-tree -r --name-only 114dea3 -- docs docker nix packaging`) | Installation and operator guidance | Keep three docs and Cargo distribution; delete stale alternatives | `scripts/install-smoke.sh`, help/docs tests |

`cargo tree -p dn-cli --depth 1` lists `clap`, `dn-runtime`, and
`serde_json`; `cargo tree -p dn-runtime --depth 1` lists `anyhow`,
`globset`, `ignore`, `serde`, and `toml`. The lockfile has 53 packages
(`rg -c '^name = ' Cargo.lock`), down from 206 after baseline dependencies
were fetched (Slice 0 output recorded during the audit).

## Exact surviving contract

```text
dn-cli scan <PATH> [--profile <NAME|TOML_PATH>] [--json | --markdown]
    [--content] [--hidden] [--fail-on <none|info|low|medium|high|critical>]
    [--summary-only] [--max-files <POSITIVE_INTEGER>]
dn-cli rules [--json]
dn-cli --help
dn-cli --version
```

`default` reports low and higher; `strict` also reports info. A local named
TOML profile overrides the built-in of the same name; a direct file uses its
parent for profile lookup. Exit 0 means success, 1 means runtime,
configuration, argument, or output failure, and 2 means the threshold tripped;
summary-only still applies thresholds (`apps/dn-cli/src/main.rs:213`,
`apps/dn-cli/tests/characterization.rs:170`,
`apps/dn-cli/tests/characterization.rs:388`). `rules --json` retains
`name`, `severity`, `category`, `summary` as strings and
`supports_fix` as a boolean, always false (`apps/dn-cli/src/main.rs:267`).

| JSON v2 object | Required keys and types |
| --- | --- |
| Top level | Strings: `schema_version` = `"2"`, `root`, `profile`, `profile_source`, `worker`, `provider`, `summary`. Numbers: `files_discovered`, `files_scanned`, `files_selected`, `files_skipped`, `total_files`, `total_bytes`, `skipped_large_files`, `duration_ms`. Boolean: `truncated`. Objects: `metadata`, `stats`, `integrations`, `severity_breakdown`. Arrays: `errors`, `files`, `diagnostics`. |
| `metadata` | Strings: `root`, `profile`, `profile_source`, `command`; number: `duration_ms`; booleans: `truncated`, `summary_only`. |
| `stats` | Numbers: `findings_total`, `files_discovered`, `files_scanned`, `files_selected`, `files_skipped`; object: `severity_breakdown`. |
| Either `severity_breakdown` | Numbers: `info`, `low`, `medium`, `high`, `critical`. |
| `integrations` | Objects `worker` and `provider`, each with booleans `enabled`, `used`, `strict` = false and string `mode` = `"disabled"`. |
| `files[]` | String `path`, number `size`, array `findings`; optional string `content_preview`. |
| `files[].findings[]` | Strings `severity`, `rule`, `message`; optional strings `category`, `source`; optional numeric `line`. All retained rules produce a line. |
| `diagnostics[]` | Strings `level`, `source`, `code`, `message`; optional string `path`. |
| `errors[]` | Strings. |

Field definitions and optionality are in `crates/dn-runtime/src/lib.rs:13`
and the normalized golden in `tests/fixtures/characterization/golden/scan.json`.
Directory names are visited in sorted order at each level; findings sort by
descending severity, then line, then rule ID
(`crates/dn-runtime/src/lib.rs:620`, `crates/dn-runtime/src/lib.rs:726`,
`apps/dn-cli/tests/contract.rs:208`).

## Precision and self-scan

`cargo test -p dn-cli --test precision -- --nocapture` printed:

| Rule | True positives | False positives | Precision |
| --- | ---: | ---: | ---: |
| dangerous-deserialization | 2 | 0 | 100.0% |
| empty-error-handler | 4 | 0 | 100.0% |
| hardcoded-value | 3 | 0 | 100.0% |
| insecure-random | 4 | 0 | 100.0% |
| shell-command-concatenation | 5 | 0 | 100.0% |
| sql-string-concatenation | 6 | 0 | 100.0% |
| todo-comment | 3 | 0 | 100.0% |
| unsafe-usage | 3 | 0 | 100.0% |
| weak-hash-usage | 4 | 0 | 100.0% |
| wildcard-import | 3 | 0 | 100.0% |

The test requires every labeled positive, at least one true positive per rule,
and precision >= 90%; negatives include documentation, prose, comments,
fixtures, safe code and embedded examples
(`apps/dn-cli/tests/precision.rs:25`, `tests/fixtures/precision/`). The
strict self-scan command shown below printed `49  44  0  0`: scanned files,
all findings, findings outside fixtures, and findings in README/LICENSE/
CHANGELOG/docs. The 44 findings are in intentionally vulnerable fixtures.
The absence of Markdown findings does not demonstrate analysis of prose:
Markdown resolves to an unsupported rule language, and unsupported files may
still count as scanned (`crates/dn-runtime/src/rules.rs:376`,
`apps/dn-cli/tests/contract.rs:380`).

```sh
target/debug/dn-cli scan . --profile strict --json |
  jq -r '[.files_scanned, .stats.findings_total,
    ([.files[] | select(.path | startswith("tests/fixtures/") | not) | .findings[]] | length),
    ([.files[] | select(.path == "README.md" or .path == "LICENSE" or .path == "CHANGELOG.md" or (.path | startswith("docs/"))) | .findings[]] | length)] | @tsv'
```

The golden changed from four findings to one: the duplicate
`possible-secret` was deleted, the fictional credential is a placeholder,
and a Python variable named `unsafe` is not a Rust unsafe construct; the
actual TODO comment remains
(`tests/fixtures/characterization/noise.py`,
`tests/fixtures/characterization/golden/scan.json`).

## Deletions and dependencies

The tracked provider, workers, IPC crates, worker schemas and docs,
`tests/c` tracked sources, kernel profiles, persistent-cache code, obsolete
commands, YAML/inheritance and extra built-ins were removed in commits
`3fd0904`, `6f415e9`, `06b22b1`, `a07bb60`, `d2fc930`, and
`d72e783`. Docker, Nix and Homebrew files were removed in `7e5aa35`;
the remaining obsolete docs and worker/AI environment example were removed
in the documentation slice (`git log --oneline 114dea3..HEAD`,
`git ls-files docs docker nix packaging workers crates`).

The intentionally lost rule IDs are `possible-secret`, `large-file`,
`deprecated-api`, `hard-to-read-function`, `debug-print`,
`commented-out-code`, `network-without-timeout`, `path-traversal-join`,
and `assert-or-panic-in-production`; their removal and narrowed behavior
are in `CHANGELOG.md` and the surviving registry is in
`crates/dn-runtime/src/rules.rs:13`. Removed dependencies include `reqwest`,
`sha2`, `serde_yaml`, `which`, `tracing`, `tracing-subscriber`, and
`thiserror` (`git show 114dea3:crates/dn-runtime/Cargo.toml`,
`git show 114dea3:Cargo.toml`, `cargo tree --workspace`).

## Distribution and validation

`cargo build --release` passed. `sh scripts/install-smoke.sh` builds
offline with the lockfile, copies only the binary to a temporary directory
outside the checkout, and scans a separate fixture with an empty home and
`PATH`; it then performs `cargo install --locked --offline --path
apps/dn-cli --root <temporary-root>` and repeats the scan. Both reports
contain schema v2, one scanned file and `weak-hash-usage` at line 2; the
script prints `install smoke passed`.

`rg -n 'CARGO_MANIFEST_DIR|env!|option_env!|/home/' apps/dn-cli/src
crates/dn-runtime/src` returned no matches. A representative
`strace -f -e trace=process,network target/release/dn-cli scan
tests/fixtures/precision/positive/rust.rs --json` showed only the initial
`execve` and `exit_group(0)`; that trace does not cover every possible
operating-system path. `ldd target/release/dn-cli` showed system `libc`,
`libgcc_s.so.1`, and the loader: the binary is native, not statically linked.

An isolated snapshot of the staged tracked tree was exported with `git
checkout-index --all --prefix=<temporary-directory>/`. In that fresh tree,
each command below exited 0, including all 57 tests and the standalone
installation smoke. The same commands also passed in the working tree:

```text
$ cargo fmt --all --check
$ cargo clippy --workspace --all-targets -- -D warnings
$ cargo test --workspace
test result: ok. 2 + 13 + 15 + 13 + 3 + 11 passed; 0 failed
$ cargo build --release
Finished release profile
$ sh scripts/install-smoke.sh
install smoke passed
```

After the documentation revision, the following working-tree checks also
passed; the 65 tests include the new coverage and profile-limit cases:

```text
$ cargo fmt --all --check
$ cargo clippy --workspace --all-targets -- -D warnings
Finished dev profile
$ cargo test --workspace
test result: ok. 2 + 13 + 15 + 21 + 3 + 11 passed; 0 failed
$ cargo build --release --locked
Finished release profile
$ sh scripts/install-smoke.sh
install smoke passed
```

## Hygiene and recovery

The two pre-existing cache files were preserved, not deleted or overwritten:

```text
$ sha256sum .dn-cache tests/c/.dn-cache
cae83c6bb3852d1e6e39853d131e45c916c7c233933e57a9939275dd5a1f2711  .dn-cache
e0ffffe771f39609dd43af68c769eaef9bdb7027c589ebae0fef7db181dd02c3  tests/c/.dn-cache
```

`git ls-files Cargo.lock` prints `Cargo.lock`; `git ls-files
.github/workflows` prints only `.github/workflows/ci.yml`.
`git ls-files docs` prints `docs/architecture.md`, `docs/output.md`,
and `docs/rules.md`. `git check-ignore Cargo.lock` produced no match.
`rg --hidden --glob '!.git/**' --glob '!target/**' -n
'^(<<<<<<<|=======|>>>>>>>)' .` produced no matches. `git ls-files | rg
'(^|/)(\.dn-cache|dn-worker-c)$|\.(o|a|so|exe)$'` produced no matches;
`git ls-files -z | xargs -0 file | rg -v
'text|empty|script|source|JSON|Unicode|ASCII'` also produced no matches.
`cargo tree --workspace | rg 'reqwest|serde_yaml|sha2|which|tracing|dn-ipc|dn-workers|thiserror'`
produced no matches.
`git log --oneline 114dea3..HEAD` records separate unsigned slice commits.
Recovery can use ordinary new revert commits or inspect baseline
`114dea3`; it does not require rewriting history or touching user files.

## Risk register

| Risk | Evidence and mitigation |
| --- | --- |
| A lexical rule misses a real issue or reports a benign construct. | `docs/rules.md` documents scope and the small measured corpus; findings require human review. |
| The read prefix, file limit, size limit, ignored files, or invalid UTF-8 omit content while the scan succeeds. | A truncated scan can exit 0 (`apps/dn-cli/tests/contract.rs:337`); a prefix limit can omit a finding without setting `truncated` (`apps/dn-cli/tests/contract.rs:357`); a size skip can leave `truncated` false (`apps/dn-cli/tests/contract.rs:243`). `README.md` documents the limitation and coverage signals. |
| A scanned-file count or a clean prose scan suggests unsupported files were analyzed. | Markdown is counted without applicable rules in `apps/dn-cli/tests/contract.rs:380`; recognized languages are selected in `crates/dn-runtime/src/rules.rs:376`. |
| Custom selection and local ignore patterns can include or exclude unexpected paths. | A custom `[file_selection]` table loses the built-in exclusion list unless explicitly supplied (`apps/dn-cli/tests/contract.rs:457`); `.dn/ignore` does not re-include paths with `!` and ignores invalid globs without diagnostics (`apps/dn-cli/tests/contract.rs:474`). |
| Local/global ignore settings or custom profiles change results. | Profile loading and traversal are in `crates/dn-runtime/src/lib.rs:562` and `crates/dn-runtime/src/lib.rs:590`; deterministic comparisons assume unchanged inputs and environment (`docs/output.md`). |
| Preview output exposes sensitive text. | `--content` is opt-in (`apps/dn-cli/src/main.rs:30`); `SECURITY.md` advises treating reports as sensitive. |
| Unsupported platforms or native library differences affect installation. | The recorded smoke and `ldd` results are Linux-only (Distribution and validation); other operating systems were not verified. |
| A deletion breaks previous integrations, rules, commands, or profiles. | `CHANGELOG.md` lists intentional losses; the baseline remains at `114dea3` and slice commits can be reverted without history rewriting. |

## Open questions

None. In the single question round, the user selected direct-file scans and
`default` = low-and-higher versus `strict` = info-and-higher, then approved
the ordered implementation (`apps/dn-cli/tests/characterization.rs:154`,
`apps/dn-cli/tests/characterization.rs:170`).
