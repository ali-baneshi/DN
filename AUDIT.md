# dn-kernel audit

Status: approved target contract; implementation is in progress. Baseline date: 2026-11-30.
Baseline `file:line` references describe commit `114dea3`; later slice evidence
is recorded separately. Proposed behavior is an acceptance criterion, not a claim
that the current binary implements it.

## Baseline and reproducibility

The baseline is commit `114dea3e07e790de7589873f0ed8abd2586fce9b`
(`114dea3 hardening-00`), established with `git log -1 --format='%h %H %s'`.
The original working tree was already dirty, as shown by
`git status --short --branch --untracked-files=all`:

```text
## main...origin/main
 M .dn-cache
?? tests/c/.dn-cache
```

The tracked, modified root cache and the untracked C-test cache are user data.
They were not reset or removed. `git ls-files .dn-cache workers/c Cargo.lock`
confirms that the root cache, C executable, and C object files are tracked;
`git check-ignore -v Cargo.lock` reports `.gitignore:18:Cargo.lock`.

```text
$ rustc --version
rustc 1.99.0 (b940084d7 2026-09-28) (Arch Linux rust 1:1.99.0-1)
$ cargo --version
cargo 1.99.0 (5f94df478 2026-08-27) (Arch Linux rust 1:1.99.0-1)
$ uname -a
Linux alihpmanj 6.12.112-1-MANJARO #1 SMP PREEMPT_DYNAMIC Sat, 03 Oct 2026 15:03:13 +0000 x86_64 GNU/Linux
```

The baseline was exported with `git archive HEAD` into an isolated temporary
working tree; the existing ignored lockfile and caches were copied into that
tree, and a temporary Git repository was initialized so ignore-aware traversal
had a repository context. This isolation matters because scans write
`<root>/.dn-cache` (`crates/dn-runtime/src/lib.rs:636`,
`crates/dn-runtime/src/lib.rs:661`, `crates/dn-runtime/src/lib.rs:1768`), and
worker tests can build files that are tracked in the original checkout
(`workers/c/Makefile:5`, `workers/c/Makefile:11`). Output counts below describe
that temporary tree and can vary with checkout contents and ignore rules.

| Command | Baseline observation |
| --- | --- |
| `CARGO_NET_RETRY=0 CARGO_HTTP_TIMEOUT=10 cargo test --workspace` | The first network-restricted attempt failed while downloading `bitflags 2.11.1`: `Could not resolve hostname (Could not resolve host: static.crates.io)`. |
| `cargo test --workspace` | A subsequent network-enabled attempt built the baseline and passed: 21 CLI integration tests and 15 runtime tests, plus zero-test crates and doc tests; no failures. |
| `cargo test --workspace --offline` | Passed with the same tests after dependencies had been downloaded. |
| `cargo clippy --workspace --all-targets -- -D warnings` | Passed in the isolated baseline. |
| `cargo fmt --all --check` | Failed with formatting differences in `crates/dn-runtime/src/lib.rs:1357`, `crates/dn-runtime/src/provider.rs:14`, `crates/dn-runtime/src/worker/registry.rs:122`, and `crates/dn-runtime/src/worker/session.rs:300`. |
| `cargo build --release` | Passed in the isolated baseline. |
| `CARGO_TARGET_DIR='<baseline-copy>/target' cargo install --path apps/dn-cli --root '<baseline-copy>/install' --locked --offline` | Passed using the existing copied lockfile. Installing succeeds while the build tree is available; it does not prove worker independence. |

The initial DNS failure is an observed failure, not a claim that the final
baseline test was blocked. The formatter failure means the baseline is not
green. No clean-checkout post-change check is claimed yet.

### Slice 0 verification

- `cargo fmt --all --check`: exit 0.
- `cargo clippy --workspace --all-targets -- -D warnings`: exit 0.
- `cargo test --workspace`: 21 CLI tests and 15 runtime tests passed; no failures.
- `sh scripts/install-smoke.sh`: exit 0, `install smoke passed`; the script
  uses `cargo install --locked --offline` after dependencies are fetched.
- `git grep -n -E '^(<<<<<<<|=======|>>>>>>>)'`: no tracked matches after
  resolving the workflow, ignore file, and issue/pull-request templates.
- `git ls-files Cargo.lock`: `Cargo.lock`; `git check-ignore -v .dn-cache
  tests/c/.dn-cache`: both match `.gitignore:21:**/.dn-cache`.
- `sha256sum .dn-cache tests/c/.dn-cache Cargo.lock`: respectively
  `cae83c6bb3852d1e6e39853d131e45c916c7c233933e57a9939275dd5a1f2711`,
  `e0ffffe771f39609dd43af68c769eaef9bdb7027c589ebae0fef7db181dd02c3`,
  `2fbec941705c50bd477baf33b2d1f5a1087b80c7695e794b500fcf40198fb42a`;
  all match their pre-slice values.
- `target/debug/dn-cli --version`: `dn-cli 1.0.0`. The baseline Rust LOC
  command above now reports 5,549 lines, down 11 from formatting; `rg -c
  '^name = ' Cargo.lock` reports 206 locked packages, with no dependency change.

### Slice 1 verification

- `cargo test -p dn-cli --test characterization`: the seven fixture-based
  tests pass, including normalized JSON, text, and Markdown goldens and two
  consecutive scans (`apps/dn-cli/tests/characterization.rs:115`).
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
  warnings`, and `sh scripts/install-smoke.sh` all exit 0. `cargo test
  --workspace` passes 7 characterization, 21 existing CLI, and 15 runtime
  tests with no failures.
- The corpus includes clean code, fictional credentials, SQL and shell
  concatenation, weak hashing, empty handlers, wildcard imports, TODO,
  prose, hidden and empty inputs; the test generates a 21 KiB file and binary
  bytes from the checked-in hex fixture (`apps/dn-cli/tests/characterization.rs:223`).
- `wc -l apps/dn-cli/tests/characterization.rs`: 344 test lines added; runtime
  Rust LOC and the 206-package lockfile remain unchanged. Cache hashes still
  match Slice 0 (`sha256sum .dn-cache tests/c/.dn-cache`).

### Slice 2 verification

- Scans now call the registry and filter results by the active profile
  (`crates/dn-runtime/src/lib.rs:1519`); severity and category are taken from
  the registry (`crates/dn-runtime/src/rules.rs:164`). Worker and provider
  findings remain separate until their scheduled removal.
- The five prior local checks are implemented in the registry
  (`crates/dn-runtime/src/rules.rs:185`). A match now carries its source line;
  the file-size check remains file-level. This slice invalidated version 2
  findings by advancing the cache version to 3 (`git show
  7adb555:crates/dn-runtime/src/lib.rs | rg SCAN_CACHE_VERSION`).
- The JSON and Markdown golden changes are limited to line numbers, the
  `rule-registry` source, and ordering of the two high findings: line 2 now
  precedes line 3. A file can now report multiple matches for the same rule
  when several lines match (`tests/fixtures/characterization/golden/scan.json:39`,
  `crates/dn-runtime/src/rules.rs:186`). The prose false positive is retained
  and tested until the precision slice (`apps/dn-cli/tests/characterization.rs:140`).
- `cargo test -p dn-cli --test characterization`: 8 passed, including five
  previously unreachable registry rules and registry severity parity
  (`apps/dn-cli/tests/characterization.rs:156`). `cargo test --workspace`:
  8 characterization, 21 CLI, and 15 runtime tests passed.
- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D
  warnings`: exit 0. `sh scripts/install-smoke.sh`: `install smoke passed`.
  Source Rust LOC (`rg --files apps crates -g '*.rs' | rg '/src/' | xargs wc
  -l | tail -1`) is 4,913, down 72; `rg -c '^name = ' Cargo.lock` remains 206.

### Slice 3: provider removal

- Mock and Ollama execution and the `reqwest` dependency are removed; `[ai]`
  profile settings and the AI-only built-in profile are no longer accepted
  (`crates/dn-runtime/Cargo.toml`, `crates/dn-runtime/src/lib.rs:185`, `git
  diff --stat 7adb555`). The schema-v2 provider object stays present with
  `enabled`, `used`, and `strict` false and `mode` set to `disabled`
  (`crates/dn-runtime/src/lib.rs:1651`, `apps/dn-cli/tests/cli.rs:91`).
- Cache version 4 rejected prior cached provider findings; the historical
  regression test constructed a version 3 entry (`git show
  3fd0904:crates/dn-runtime/src/lib.rs | rg 'old_provider_cache|SCAN_CACHE_VERSION'`).
- `cargo fmt --all --check` and `cargo clippy --workspace --all-targets -- -D
  warnings`: exit 0. `cargo test --workspace`: 8 characterization, 21 CLI,
  and 16 runtime tests passed. `sh scripts/install-smoke.sh`: exit 0.
- Source Rust LOC is 4,519, down 394; `rg -c '^name = ' Cargo.lock` reports
  86 packages, down 120 after removal of the HTTP dependency graph.

### Slice 3: worker removal

- The workspace now contains only `apps/dn-cli` and `crates/dn-runtime`
  (`Cargo.toml:3`). Worker code, IPC crates, protocol schemas, C fixtures,
  and worker documentation were removed (`git diff --stat 3fd0904`).
- Worker and provider schema-v2 objects are disabled, preserving their field
  names and types (`crates/dn-runtime/src/lib.rs:1389`,
  `apps/dn-cli/tests/cli.rs:91`). `--python-worker` is rejected
  (`apps/dn-cli/tests/cli.rs:123`); worker-specific findings are lost.
  Version 5 invalidated cached worker findings (`git show
  6f415e9:crates/dn-runtime/src/lib.rs | rg SCAN_CACHE_VERSION`).
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
  warnings`, and `sh scripts/install-smoke.sh` exit 0. `cargo test
  --workspace` passes 8 characterization, 18 CLI, and 15 runtime tests.
- Source Rust LOC is 3,478, down 1,041; `rg -c '^name = ' Cargo.lock` is 83,
  down 3. The pre-existing user cache hashes are unchanged (`sha256sum
  .dn-cache tests/c/.dn-cache`).

### Slice 3: kernel profile removal

- The `kernel-c` built-in, subtree selector, example profile, and workflow
  guide were removed (`git diff --stat 6f415e9`). The CLI rejects that built-in
  profile when no local replacement exists (`apps/dn-cli/tests/cli.rs:134`).
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
  warnings`, and `sh scripts/install-smoke.sh` exit 0. `cargo test
  --workspace` passes 8 characterization, 19 CLI, and 15 runtime tests.
- Source Rust LOC is 3,413, down 65; the lockfile remains at 83 packages.

### Slice 3: cache removal

- Scans no longer read or write persistent cache data; a fixture verifies both
  absence of a new cache and preservation of existing bytes across repeated
  scans (`apps/dn-cli/tests/characterization.rs:140`). The SHA-256 cache
  dependency was removed (`crates/dn-runtime/Cargo.toml`).
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
  warnings`, and `sh scripts/install-smoke.sh` exit 0. `cargo test
  --workspace` passes 9 characterization, 19 CLI, and 14 runtime tests.
- Source Rust LOC is 3,287, down 126; `rg -c '^name = ' Cargo.lock` is 74,
  down 9. The two pre-existing cache hashes remain unchanged (`sha256sum
  .dn-cache tests/c/.dn-cache`).

### Slice 3: obsolete command removal

- `review`, `fix`, `doctor`, `profiles`, and `validate-profile` are rejected;
  a regression test checks that attempts leave source bytes unchanged
  (`apps/dn-cli/tests/cli.rs:311`). The CLI dispatch contains only `scan` and
  `rules` (`apps/dn-cli/src/main.rs`). Rule-list JSON retains `supports_fix`
  as a boolean, always false (`apps/dn-cli/tests/cli.rs:297`).
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
  warnings`, and `sh scripts/install-smoke.sh` exit 0. `cargo test
  --workspace` passes 9 characterization, 15 CLI, and 14 runtime tests.
- Source Rust LOC is 2,833, down 454; the lockfile remains at 74 packages.
  Source rewriting and exit code 3 are retired (`CHANGELOG.md`).

### Slice 3: profile simplification

- Built-ins are `default` (low and above) and `strict` (including info), with
  all registry rules enabled and previews requiring `--content`
  (`apps/dn-cli/tests/characterization.rs:154`). Named local TOML overrides a
  built-in, and explicit TOML and a single file's parent profile work
  (`crates/dn-runtime/src/lib.rs:992`, `apps/dn-cli/tests/characterization.rs:170`).
- YAML, inheritance, unknown rules, and zero limits are rejected
  (`crates/dn-runtime/src/lib.rs:969`); a local file limit is honored without
  a CLI override (`apps/dn-cli/tests/characterization.rs:190`). The old
  profile zoo, YAML dependency, examples, and untested action were removed
  (`git diff --stat d2fc930`).
- The golden profile changed from `quick` to `strict`; `hardcoded-value` is
  now also enabled and matches the same second line, so the total grows from
  three to four. This remains a known false-positive issue for the precision
  slice (`tests/fixtures/characterization/golden/scan.json`).
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
  warnings`, and `sh scripts/install-smoke.sh` exit 0. `cargo test
  --workspace` passes 13 characterization, 15 CLI, and 14 runtime tests.
  Source Rust LOC is 2,518, down 315; the lockfile has 71 packages, down 3.

### Slice 3: unused dependency removal

- `cargo tree --workspace --depth 1` shows that the CLI uses `clap`,
  `dn-runtime`, and `serde_json` directly; unused error, serialization,
  tracing, and executable-lookup declarations have been removed from the
  manifests (`Cargo.toml`, `apps/dn-cli/Cargo.toml`,
  `crates/dn-runtime/Cargo.toml`). No scanner behavior is intentionally lost.
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
  warnings`, and `sh scripts/install-smoke.sh` exit 0; the smoke prints
  `install smoke passed`. `cargo test --workspace` passes 13 characterization,
  15 CLI, and 14 runtime tests. Source Rust LOC remains 2,518; the lockfile
  contains 53 packages, down 18 (`rg -c '^name = ' Cargo.lock`).

### Slice 4: output and exit contract

- `apps/dn-cli/tests/contract.rs` checks text/Markdown/JSON counts and
  summary-only behavior, the documented flag set, sorted traversal before
  limits, exact and oversized files, invalid UTF-8, binary inputs, a symlink
  loop, an unreadable file, ignore rules, and JSON output failure. The
  unreadable-file check ran as UID 1000 (`id`); its test skips that assertion
  when the executing account can read mode-000 files.
- `apps/dn-cli/tests/characterization.rs` verifies exit codes 0, 1 and 2,
  removed flags, all public severity thresholds, direct-file basenames, and
  summary-only threshold gating. Synthetic severity counts additionally cover
  a critical finding (`apps/dn-cli/src/main.rs`).
- The JSON golden retains the v2 names and types; text and Markdown goldens
  now show `command=scan` and actual selected-file counts. Invalid UTF-8 and
  NUL-containing files are skipped by default, output and read failures return
  1, and help/version remain successful (`apps/dn-cli/tests/contract.rs`,
  `CHANGELOG.md`).
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
  warnings`, `cargo test --workspace` (53 tests), and
  `sh scripts/install-smoke.sh` exit 0. Source Rust LOC is 2,518, unchanged
  from the preceding slice; the lockfile retains 53 packages.

### Slice 5: measured rule precision

Before this slice, `target/debug/dn-cli scan . --profile strict --json`
reported 235 findings across 53 scanned files; the grouped output included
findings on `AUDIT.md`, documentation, and scanner tests. After this slice,
the same command piped to `jq` reports `65  44  0  0`: files scanned,
all findings, findings outside `tests/fixtures/`, and findings on README,
LICENSE, CHANGELOG, and `docs/`, respectively. The remaining 44 findings
are inside intentionally vulnerable fixtures. The automated self-scan gate
is `apps/dn-cli/tests/precision.rs`.

The table below is the actual output of `cargo test -p dn-cli --test
precision -- --nocapture`. The corpus has 37 labeled positive instances and
negative documentation, comments, embedded examples, fixtures, and safe code
(`tests/fixtures/precision/labels.tsv` and adjacent files). The test requires
every label to be found and computes TP/(TP+FP) for every registered rule.
The sample is deliberately small; these figures are not an estimate of
performance on arbitrary repositories.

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

Nine rules were removed because broad matches or insufficient context produced
noise: their IDs and intentional capability loss are recorded in
`CHANGELOG.md`. The old golden's duplicate `possible-secret` finding was
removed, the fictional password is treated as a placeholder, and the Python
variable named `unsafe` is not a Rust unsafe construct; the actual TODO
comment remains (`tests/fixtures/characterization/golden/scan.json`).
The retained lexical checks deliberately miss some aliases, multiline
expressions, and placeholder-like real values (`docs/rules.md`).

The file reader now also limits reads to the selected metadata size if a file
grows during the scan, and equal-severity findings are ordered by line and
rule ID (`crates/dn-runtime/src/lib.rs`; tests
`reader_does_not_exceed_selected_file_size` and
`equal_severity_findings_are_ordered_by_line_and_rule`).

`cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
warnings`, `cargo test --workspace` (54 tests), and
`sh scripts/install-smoke.sh` all exit 0. Source Rust LOC is 2,060, down
458 from slice 4 (`rg --files apps crates -g '*.rs' | rg '/src/' | xargs wc
-l | tail -1`); the lockfile retains 53 packages.

### Slice 6: standalone distribution

- `cargo build --release` exits 0. `sh scripts/install-smoke.sh` builds
  with `--locked --offline`, copies only the release binary to a temporary
  directory outside the repository, and scans a separate Python fixture with
  an empty home and executable search path. It then runs `cargo install
  --locked --offline --path apps/dn-cli --root <temporary-root>` and scans
  the same fixture with the installed binary. Both reports contain schema
  version 2, one scanned file, and a `weak-hash-usage` finding at line 2;
  the script prints `install smoke passed`.
- `rg -n 'CARGO_MANIFEST_DIR|env!|option_env!|/home/'
  apps/dn-cli/src crates/dn-runtime/src` returns no matches. A representative
  `strace -f -e trace=process,network target/release/dn-cli scan
  tests/fixtures/precision/positive/rust.rs --json` shows only the initial
  `execve` and `exit_group(0)`, with no child process or network syscall.
  This trace covers that scan, not every possible operating-system path.
- `ldd target/release/dn-cli` reports the system C runtime and
  `libgcc_s.so.1`; the binary is native but is not statically linked.
  Docker, Nix and Homebrew packaging were removed
  (`git diff --stat d69c79d`); no scanning behavior was intentionally lost.
- `cargo fmt --all --check`, `cargo clippy --workspace --all-targets -- -D
  warnings`, `cargo test --workspace` (54 tests), and
  `sh scripts/install-smoke.sh` exit 0. Source Rust LOC is 2,060, unchanged;
  the lockfile retains 53 packages. The prior 2,061-line count was measured
  before final formatting; `git show d69c79d:<source-file>` totals 2,060.

### Actual scans

The prebuilt `target/debug/dn-cli` and a newly built baseline binary produced the
same relevant results in the isolated copy. The source-built result is the
authoritative one for this audit (`crates/dn-runtime/src/lib.rs:1630`).

```text
$ dn-cli scan . --profile quick --json
files_discovered=95  files_scanned=91  files_selected=91
severity_breakdown: info=4 low=0 medium=0 high=20 critical=0
summary: Scanned 95 files (91 scanned), 24 findings in 10ms
```

For example, the output reported `unsafe-usage` and `possible-secret` on
`examples/profiles/my-security.toml`, and `possible-secret` on
`docs/output.md`; the local findings omitted the optional `line` field. The
implementation tests for the substrings and sets `line: None`
(`crates/dn-runtime/src/lib.rs:1084`, `crates/dn-runtime/src/lib.rs:1095`,
`crates/dn-runtime/src/lib.rs:1106`). These include prose and configuration
mentions, not evidence of actual unsafe code or exposed credentials.

```text
$ dn-cli scan tests/c --profile quick --json
files_discovered=16  files_scanned=16  files_selected=16  findings=0
$ dn-cli scan tests/c --profile kernel-c --json
files_discovered=0  files_scanned=0  files_selected=0  worker=c  findings=0
$ dn-cli validate-profile profiles/kernel-c.toml
error: parse toml profile .../profiles/kernel-c.toml
exit status: 3
```

The kernel profile's root-relative include globs and subtree adaptation explain
the empty arbitrary subtree (`crates/dn-runtime/src/lib.rs:809`,
`crates/dn-runtime/src/lib.rs:1239`). The checked-in TOML uses `[profile]`,
`[workers]`, and nested rule tables (`profiles/kernel-c.toml:4`), whereas the
deserializer denies unknown fields (`crates/dn-runtime/src/lib.rs:187`).

```text
$ dn-cli scan . --profile quick --summary-only --fail-on high
command=disabled
files_discovered=95
files_scanned=91
files_selected=0
findings=0
summary=Scanned 95 files (91 scanned), 24 findings in 22ms
exit status: 0
```

The same report's nested `stats.files_selected` is 91 and its severity totals
include 20 high findings; the top-level `files_selected` is 0 in summary-only
mode (`crates/dn-runtime/src/lib.rs:1835`,
`crates/dn-runtime/src/lib.rs:1850`). The threshold checks the cleared `files`
array (`apps/dn-cli/src/main.rs:254`), so the CI gate silently succeeds.

In a separate temporary fixture, scanning a file first with `--content` and then
without it still emitted the cached `content_preview`; switching from `quick`
to `architecture` reused a `possible-secret` finding even though the latter
profile does not enable that rule. The cached result and preview are copied
without checking profile or output options (`crates/dn-runtime/src/lib.rs:1612`),
and the `architecture` rule list is at `crates/dn-runtime/src/lib.rs:730`.

A `cargo install` binary copied outside the source tree ran a local `quick`
scan. In the separate worker-enabled `security` probe, the worker mode changed
from `c` to `disabled` after the build source directory was moved, while
`integrations.worker.enabled` and `.used` still reported `true`. Worker paths
are derived from the build-time manifest directory
(`crates/dn-runtime/src/worker/registry.rs:32`), and usage is assigned from
enablement rather than an actual invocation (`crates/dn-runtime/src/lib.rs:1821`).

## What the tool actually does today

```text
Cli::parse -> Commands::Scan/Review -> run_scan -> ScanOptions
  -> scan_repository -> resolve profile -> ignore-aware walk and limits
     -> cached findings/preview OR five local substring heuristics
     -> optional language workers / provider -> counters and ScanReport
  -> print_report -> text / Markdown / schema-v2 JSON -> threshold exit

Commands::Rules -> registry metadata; Commands::Fix -> registry detectors
```

Entry and dispatch are at `apps/dn-cli/src/main.rs:682`; option construction and
the scan call are at `apps/dn-cli/src/main.rs:279`. Profile resolution,
selection, and traversal start at `crates/dn-runtime/src/lib.rs:1455` and
`crates/dn-runtime/src/lib.rs:1528`. A cache hit reuses old results; a miss calls
`run_local_rules_fast_aware`, then may call workers or the provider
(`crates/dn-runtime/src/lib.rs:1612`, `crates/dn-runtime/src/lib.rs:1630`,
`crates/dn-runtime/src/lib.rs:1661`, `crates/dn-runtime/src/lib.rs:1677`). The
runtime aggregates the report at `crates/dn-runtime/src/lib.rs:1770` and
`crates/dn-runtime/src/lib.rs:1810`; the CLI renders it at
`apps/dn-cli/src/main.rs:150` and `apps/dn-cli/src/main.rs:217`.

The normal local path recognizes only `todo-comment`, `unsafe-usage`,
`possible-secret`, `large-file`, and `hardcoded-value`, using substring or
snippet-size checks without lines (`crates/dn-runtime/src/lib.rs:1079`). The
`--fast` branch recognizes only the first two on a cache miss
(`crates/dn-runtime/src/lib.rs:1147`). The separate registry lists 19 rules
(`crates/dn-runtime/src/rules.rs:25`); `rules` prints that metadata
(`apps/dn-cli/src/main.rs:551`), and `fix` calls the registry analyzer
(`apps/dn-cli/src/main.rs:610`), but the scan call site does not.

The registry analyzer dispatches 14 detector functions
(`crates/dn-runtime/src/rules.rs:841`). The names `todo-comment`,
`unsafe-usage`, `possible-secret`, `hardcoded-value`, and `large-file` occur
only in their registry declarations in that file: verify with
`rg -n '"(todo-comment|unsafe-usage|possible-secret|hardcoded-value|large-file)"' crates/dn-runtime/src/rules.rs`.
Switching the scan to the registry without porting those existing detectors
would silently drop them. The `fix` branch for `todo-comment` is likewise
unreachable through the current registry analyzer even though the branch exists
(`apps/dn-cli/src/main.rs:620`).

## Claim versus reality

This table groups related claims from every current README, documentation,
changelog, and CI surface. A historical changelog entry is evaluated as a claim
about the current tree, not as proof of behavior in a past release.

| Claim and evidence | Reality and evidence |
| --- | --- |
| README describes deterministic repeatable CI scans and bounded local analysis (`README.md:12`, `README.md:94`, `README.md:98`). | Traversal has file and byte limits (`crates/dn-runtime/src/lib.rs:1528`), but cache reuse changes results across profiles and preview settings, and summary-only defeats the threshold, as shown in Actual scans. |
| README says the 19-rule registry always runs and local findings include lines (`README.md:130`). | Scan calls the five line-less heuristics, not the registry (`crates/dn-runtime/src/lib.rs:1079`, `crates/dn-runtime/src/lib.rs:1630`, `crates/dn-runtime/src/rules.rs:841`). |
| README says examples and placeholders are suppressed (`README.md:139`). | The scan's secret check is a lowercase substring test with no placeholder suppression (`crates/dn-runtime/src/lib.rs:1106`); the self-scan example above is a false positive. |
| README describes `--fast` as bypassing integrations and reusing cache (`README.md:116`, `README.md:224`). | It also selects a different, two-rule local detector on a cache miss; cached results can retain a previous rule set (`crates/dn-runtime/src/lib.rs:1147`, `crates/dn-runtime/src/lib.rs:1615`). |
| README advertises language workers and local provider review (`README.md:145`, `README.md:163`). | Worker processes and the optional HTTP provider exist, but worker resolution depends on the build source path and reported usage is enablement (`crates/dn-runtime/src/worker/registry.rs:32`, `crates/dn-runtime/src/provider.rs:157`, `crates/dn-runtime/src/lib.rs:1821`). |
| README advertises kernel scans of subtrees (`README.md:215`). | `tests/c` under `kernel-c` discovered zero files and the shipped profile file failed validation; see Actual scans and `profiles/kernel-c.toml:4`. |
| README calls the release `v1.1.0` (`README.md:188`). | The workspace version is `1.0.0` (`Cargo.toml:11`), which supplies the CLI version (`apps/dn-cli/src/main.rs:14`). |
| README lists the current commands, profiles and exits (`README.md:226`, `README.md:267`, `README.md:299`). | The commands and exit-3 branch exist (`apps/dn-cli/src/main.rs:21`, `apps/dn-cli/src/main.rs:386`); the summary-only threshold exception above breaks the stated exit-2 semantics. |
| README describes JSON metadata, stats, integration limits, language hints, and previews (`README.md:276`). | Serialized structs contain neither several claimed nested keys nor file language/integration notes, and also expose additional legacy top-level keys (`crates/dn-runtime/src/lib.rs:30`, `crates/dn-runtime/src/lib.rs:252`, `crates/dn-runtime/src/lib.rs:270`). |
| README says `--content` is opt-in and autofix is conservative (`README.md:359`, `README.md:385`). | A profile can enable previews without the flag and cache hits can replay them (`crates/dn-runtime/src/lib.rs:1615`, `crates/dn-runtime/src/lib.rs:1647`). `fix` writes by default and removes or replaces matched whole lines (`apps/dn-cli/src/main.rs:620`). |
| README describes release archives, formula, and action (`README.md:375`). | The files exist, but the action builds the caller's working directory and the worker searches the build source path (`.github/actions/dn-kernel/action.yml:37`, `crates/dn-runtime/src/worker/registry.rs:32`). Release execution was not verified. |
| `docs/action.md` promises profile, threshold, summary, and Markdown inputs (`docs/action.md:5`). | The Markdown branch omits `--fail-on` and `--summary-only`; the build uses the caller's checkout (`.github/actions/dn-kernel/action.yml:37`). No action smoke test was found in `rg --files .github/workflows`. |
| `docs/architecture.md` says both local heuristics and the registry run as a scanner layer (`docs/architecture.md:11`). | The scanner invokes only local heuristics; the registry analyzer is used by `fix` and tests (`crates/dn-runtime/src/lib.rs:1630`, `apps/dn-cli/src/main.rs:610`). |
| `docs/cli.md` documents commands, flags, and threshold exits (`docs/cli.md:5`, `docs/cli.md:39`). | The CLI declares them, but `--strict-integrations` is never copied into `ScanOptions` and summary-only suppresses the gate (`apps/dn-cli/src/main.rs:61`, `apps/dn-cli/src/main.rs:287`, `apps/dn-cli/src/main.rs:254`). |
| `docs/compatibility.md` describes v1.1.0, schema v2, and exit 3 (`docs/compatibility.md:3`). | Version is 1.0.0 (`Cargo.toml:11`); schema version 2 and exit 3 exist (`crates/dn-runtime/src/lib.rs:1811`, `apps/dn-cli/src/main.rs:386`). The mission explicitly permits CLI/exit removals but freezes surviving v2 names and types. |
| `docs/development.md` recommends build/test, workers, Docker, and a grep docs check (`docs/development.md:3`, `docs/development.md:34`, `docs/development.md:62`). | Baseline tests build, fmt fails, and worker/Docker helpers are outside the target; `scripts/smoke.sh:4` sources `.env` and expects old job files. Docker behavior was not run. |
| `docs/distribution.md` claims Linux and two macOS release targets (`docs/distribution.md:5`). | The workflow matrix lists x86_64 and aarch64 Linux only (`.github/workflows/release.yml:13`) and builds the C worker with host `make` (`.github/workflows/release.yml:45`). Cross-target execution was not verified. |
| `docs/fixes.md` calls fixes low risk (`docs/fixes.md:1`). | Debug-print and commented-code matches cause whole-line deletion, wildcard imports become a comment, and writes happen without `--dry-run` (`apps/dn-cli/src/main.rs:620`). The listed TODO fix has no corresponding current registry detector. |
| `docs/kernel-workflow.md` describes findings from scans of kernel subtrees (`docs/kernel-workflow.md:12`). | The arbitrary `tests/c` subtree yielded zero discovered files under `kernel-c`; the checked-in profile is invalid, as shown in Actual scans. |
| `docs/output.md` lists nested output keys and says diagnostics replace errors (`docs/output.md:13`, `docs/output.md:55`). | The actual types omit `output_format`, file `origin`, and other documented keys, while retaining top-level `errors` alongside `diagnostics` (`crates/dn-runtime/src/lib.rs:30`, `crates/dn-runtime/src/lib.rs:238`, `crates/dn-runtime/src/lib.rs:270`). Markdown hardcodes summary-only false and no diagnostics (`apps/dn-cli/src/main.rs:160`, `apps/dn-cli/src/main.rs:212`). |
| `docs/profiles.md` describes TOML/YAML, inheritance, 13 named built-ins, and local precedence (`docs/profiles.md:6`, `docs/profiles.md:49`). | Those mechanisms exist (`crates/dn-runtime/src/lib.rs:691`, `crates/dn-runtime/src/lib.rs:1260`, `crates/dn-runtime/src/lib.rs:1308`, `crates/dn-runtime/src/lib.rs:1410`); profile rule lists do not make the advertised registry run during scan. |
| `docs/protocol.md` describes Python IPC plus a standalone C command (`docs/protocol.md:3`, `docs/protocol.md:54`). | The shared Rust types exist (`crates/dn-ipc/src/lib.rs:1`), but `docs/workers.md:5` separately describes C JSON IPC; these parallel descriptions are worker-specific duplication and do not establish scanner behavior. |
| `docs/providers.md` says `--strict-integrations` makes provider failures fatal (`docs/providers.md:48`). | The parsed flag is not forwarded (`apps/dn-cli/src/main.rs:61`, `apps/dn-cli/src/main.rs:287`); runtime provider errors are added to `errors` (`crates/dn-runtime/src/lib.rs:1695`). |
| `docs/scanner.md` claims conservative secret handling, 19-rule coverage, and summary-only counters (`docs/scanner.md:22`, `docs/scanner.md:50`, `docs/scanner.md:57`, `docs/scanner.md:75`). | The local substring checks lack that suppression and do not call the 19-rule analyzer; summary-only top-level and nested selected counts differ (`crates/dn-runtime/src/lib.rs:1106`, `crates/dn-runtime/src/lib.rs:1630`, `crates/dn-runtime/src/lib.rs:1850`). |
| `docs/threat-model.md` claims previews are opt-in (`docs/threat-model.md:17`). | Profile settings and the persistent cache can include previews without the CLI flag (`crates/dn-runtime/src/lib.rs:1615`, `crates/dn-runtime/src/lib.rs:1647`). |
| `docs/troubleshooting.md` says placeholder secret suppression is present and describes threshold exits (`docs/troubleshooting.md:35`, `docs/troubleshooting.md:66`). | The live secret detector does substring matching and the summary-only high threshold can exit 0 (`crates/dn-runtime/src/lib.rs:1106`, Actual scans). |
| `docs/workers.md` describes C batches, JSON IPC, and parallel scanning (`docs/workers.md:5`, `docs/workers.md:35`). | The runtime has a C batch path (`crates/dn-runtime/src/lib.rs:1718`); this provides no source-tree-independent installed-worker guarantee (`crates/dn-runtime/src/worker/registry.rs:32`). |
| `workers/c/README.md` claims tree-sitter and five style checks (`workers/c/README.md:3`). | Its own notes call the parser text-based (`workers/c/README.md:129`); the Makefile links `-pthread` and uses C source files, with no tree-sitter dependency (`workers/c/Makefile:1`). The source has five style checks plus eight kernel checks (`workers/c/rules.c:109`, `workers/c/rules.c:197`). |
| CHANGELOG claims broader deterministic scan coverage, safe fixes, and reduced secret false positives (`CHANGELOG.md:9`, `CHANGELOG.md:16`, `CHANGELOG.md:28`). | Registry coverage does not reach scan; destructive line rewrites and substring false positives remain (`crates/dn-runtime/src/lib.rs:1630`, `apps/dn-cli/src/main.rs:620`, Actual scans). |
| CHANGELOG claims `origin` and replacement of `errors` by `diagnostics` (`CHANGELOG.md:34`, `CHANGELOG.md:43`). | `Finding` has no `origin` and `ScanReport` contains both `errors` and `diagnostics` (`crates/dn-runtime/src/lib.rs:238`, `crates/dn-runtime/src/lib.rs:270`). |
| CI workflow presents fmt, tests and clippy (`.github/workflows/ci.yml:15`). | The YAML contains unresolved conflict markers (`.github/workflows/ci.yml:19`, `.github/workflows/ci.yml:41`); baseline fmt also fails. |
| Clippy workflow presents a warning-denying check (`.github/workflows/clippy.yml:17`). | `|| true` swallows its failure (`.github/workflows/clippy.yml:21`). |
| Docs workflow presents consistency checks (`.github/workflows/docs-consistency.yml:12`). | It checks selected file existence and a single grep, not correspondence between documentation and behavior (`.github/workflows/docs-consistency.yml:12`). |
| Smoke workflow runs three scans (`.github/workflows/smoke.yml:15`). | It does not assert findings, counts, threshold behavior, or execution after the source tree is unavailable (`.github/workflows/smoke.yml:15`). |
| Release workflow builds two target archives (`.github/workflows/release.yml:13`). | It packages a host-built C worker with each target and has no installed-binary smoke step (`.github/workflows/release.yml:45`). The workflow was inspected, not executed. |

## Defect register

| Severity | Defect | Evidence and impact |
| --- | --- | --- |
| P0 | Summary-only defeats failure thresholds. | A scan with 20 high findings returned 0 for `--summary-only --fail-on high`; `severity_triggered` iterates cleared files (`apps/dn-cli/src/main.rs:254`, `crates/dn-runtime/src/lib.rs:1857`). CI can report success on a tripped gate. |
| P0 | Content previews cross the opt-in boundary. | The two-scan cache probe emitted a preview without `--content`; cache hits reuse `entry.content_preview` (`crates/dn-runtime/src/lib.rs:1615`). Profiles can also enable previews (`crates/dn-runtime/src/lib.rs:1647`). |
| P1 | Scan and rule registry are different engines. | Scan calls five substring heuristics with no lines; the 19-entry registry is separate (`crates/dn-runtime/src/lib.rs:1079`, `crates/dn-runtime/src/lib.rs:1630`, `crates/dn-runtime/src/rules.rs:25`). The advertised line-aware detections are absent from the scan path. |
| P1 | Cache changes findings between profiles and options. | Cache keys omit profile and output options (`crates/dn-runtime/src/lib.rs:100`, `crates/dn-runtime/src/lib.rs:1615`); the probe reused a security finding in `architecture`. The content hash covers only the first 4,096 bytes (`crates/dn-runtime/src/lib.rs:679`). |
| P1 | Plain prose is flagged as high severity. | The baseline self-scan emitted 20 high findings; secret and unsafe checks operate on substrings, not code context (`crates/dn-runtime/src/lib.rs:1095`, `crates/dn-runtime/src/lib.rs:1106`). No precision corpus or measured precision is established by this audit. |
| P1 | Install depends on the builder's source tree. | Moving the source directory changed an installed worker-enabled scan's mode to disabled; worker discovery uses `env!("CARGO_MANIFEST_DIR")` (`crates/dn-runtime/src/worker/registry.rs:32`). |
| P1 | CI cannot reliably enforce checks. | Merge markers make the primary workflow invalid; the other clippy workflow ignores failures (`.github/workflows/ci.yml:19`, `.github/workflows/clippy.yml:21`). |
| P1 | `fix` can change program behavior. | It writes changes by default and removes whole matched lines or replaces wildcard imports (`apps/dn-cli/src/main.rs:620`). Its TODO branch is currently unreachable through the registry analyzer (`crates/dn-runtime/src/rules.rs:841`). |
| P1 | Kernel profile and subtree claims fail. | `validate-profile profiles/kernel-c.toml` exited 3; `scan tests/c --profile kernel-c` discovered 0 files; see Actual scans. |
| P1 | Markdown and text misreport the run. | Text uses the worker as the command and counts cleared files; Markdown hardcodes summary-only false and no diagnostics (`apps/dn-cli/src/main.rs:237`, `apps/dn-cli/src/main.rs:244`, `apps/dn-cli/src/main.rs:160`, `apps/dn-cli/src/main.rs:212`). |
| P2 | `--strict-integrations` is inert; worker labels mislead. | The flag is parsed but not forwarded (`apps/dn-cli/src/main.rs:61`, `apps/dn-cli/src/main.rs:287`); mode selection prefers a registered C worker (`crates/dn-runtime/src/lib.rs:1504`) even though actual non-C dispatch uses the file language (`crates/dn-runtime/src/lib.rs:1664`). `--python-worker` enables workers; it does not exclusively select Python. |
| P2 | Single-file reports have an empty relative path. | A direct README scan produced one file with `path: ""`; `strip_prefix(root_path)` strips the entire file path (`crates/dn-runtime/src/lib.rs:1562`). |
| P2 | Repository hygiene and distribution drift. | Conflict markers also occur in `.github/ISSUE_TEMPLATE/bug_report.md:10`, `.github/ISSUE_TEMPLATE/feature_request.md:10`, `.github/pull_request_template.md:7`, `.gitignore:21`, and `.github/workflows/ci.yml:19`. `git ls-files .dn-cache workers/c` lists the cache, executable and objects; `git check-ignore -v Cargo.lock` identifies `.gitignore:18`; version mismatch is `README.md:188` versus `Cargo.toml:11`. |

Use `git grep -n -E '^(<<<<<<<|=======|>>>>>>>)'` to check tracked files:
ordinary `rg` omits hidden paths by default and can miss both affected files.
The pre-change command finds the markers at the cited locations.

## Blunt verdict

This is not production-ready. Its CI gate can return success for high-severity
findings, its cache can disclose previously requested content, its installed
integration behavior depends on a build-machine directory, and the scanner
does not run the rule engine its documentation advertises. The current
self-scan is dominated by high-severity substring noise. Broken workflow YAML,
an ignored lockfile, committed artifacts, and contradictory output contracts
make the release claims untrustworthy. The reproductions and call sites are in
Actual scans and the defect register above.

## Feature decision matrix

LOC are physical lines, including embedded tests, not independent estimates of
production-only code. `wc -l apps/dn-cli/src/main.rs apps/dn-cli/tests/cli.rs
crates/dn-runtime/src/*.rs crates/dn-runtime/src/worker/*.rs
crates/dn-ipc/src/lib.rs crates/dn-workers/src/lib.rs` gives 5,560 lines in
total; `wc -l docs/*.md` gives 1,036 lines in 16 files. Embedded portions of
`lib.rs` below overlap that file's 2,134-line total. External adoption is
unknown: repository call sites and tests establish implementation use, not
real-world user counts.

| Subsystem | Baseline LOC | Runtime dependencies | Unique value / observed use | Decision | Replacement test |
| --- | ---: | --- | --- | --- | --- |
| CLI and renderers (`apps/dn-cli/src/main.rs`) | 702 | Rust binary; `clap`, `serde_json`, runtime | Existing CLI and three outputs; dispatch at `apps/dn-cli/src/main.rs:682` | Keep only `scan`, `rules`, surviving flags; unify counts | CLI integration, output parity, flags/help and exit tests |
| Traversal, selection, limits, reports (`crates/dn-runtime/src/lib.rs`) | 2,134 shared | `ignore`, `globset`, Serde, TOML; currently cache/integrations too | Ignore-aware walking, bounds, v2 types (`crates/dn-runtime/src/lib.rs:1455`) | Keep minimal scanner/report pieces | Limits, ordering, ignore, binary, symlink and v2 shape tests |
| Five local heuristic rules | Embedded in runtime, lines 1079-1184 | None beyond scanner | Only detector currently called by scan (`crates/dn-runtime/src/lib.rs:1630`) | Unify existing rule IDs into registry; delete duplicate engine | Characterization, line and registry parity; precision corpus |
| Registry (`crates/dn-runtime/src/rules.rs`) | 1,154 | Rust only | 19 metadata entries, 14 detector functions, used by `rules`/`fix` and tests (`crates/dn-runtime/src/rules.rs:25`, `apps/dn-cli/src/main.rs:610`) | Unify as the only detector; remove rules failing precision | Positive/negative fixtures per retained rule, at least 90% precision and a true positive |
| Persistent cache | Embedded in runtime, lines 99-117 and 636-688 | `sha2`, JSON, filesystem writes | Reuses prior findings (`crates/dn-runtime/src/lib.rs:1615`); no measured scan-time need | Delete | Consecutive and cross-profile scans agree; no cache side effects or preview replay |
| Providers (`crates/dn-runtime/src/provider.rs`) | 335 | `reqwest`, local HTTP endpoint for Ollama | Mock/local model review (`crates/dn-runtime/src/provider.rs:94`, `crates/dn-runtime/src/provider.rs:157`) | Delete; preserve disabled v2 integration fields | Offline scan and disabled-integration shape |
| Rust worker orchestration | 548 (`mod.rs`, `registry.rs`, `session.rs`) | Spawned processes, runtime executables, `dn-ipc` | Language-specific external checks (`crates/dn-runtime/src/worker/registry.rs:25`) | Delete | Scanner works with binary only and no processes |
| Worker sources | 1,183 for `wc -l workers/c/*.c workers/c/*.h workers/python/*.py workers/java/*.py workers/typescript/*.js` | C compiler/build artifacts, Python and Node as applicable | C style/kernel and other language worker checks (`workers/c/rules.c:109`, `crates/dn-runtime/src/worker/registry.rs:37`) | Delete; intentionally lose worker-only rules | No runtime binary/script dependencies; existing core rules retain corpus tests |
| IPC and unused worker crate | 108 + 15 | Serde / `which` | Shared worker protocol and command lookup (`crates/dn-ipc/src/lib.rs:1`, `crates/dn-workers/src/lib.rs:1`); workspace membership at `Cargo.toml:3` | Delete | Workspace dependency and no-spawn checks |
| Profiles | Embedded in runtime, including lines 691-954 and 1260-1454 | TOML and currently YAML | Rule/limit selection and named/local resolution (`crates/dn-runtime/src/lib.rs:691`, `crates/dn-runtime/src/lib.rs:1410`) | Keep two built-ins and optional TOML; delete inheritance, YAML, others | Both built-ins, local precedence, malformed and unknown profile tests |
| Fix, doctor, profile commands, review alias | Embedded in 702-line CLI | Filesystem writes and worker checks | Existing commands (`apps/dn-cli/src/main.rs:21`); no evidence here of external use | Delete | Help rejects removed surface; changelog records lost capability |
| Distribution, docs, CI | 1,036 docs lines; five workflows (`wc -l docs/*.md`, `rg --files .github/workflows`) | Current workflows include Rust and workers | Installation and contributor guidance; current drift evidenced above | Keep one CI workflow and the specified minimal docs; delete obsolete packaging | fmt/clippy/test/install smoke, help/docs parity, no broken links |

The target is at most two crates and approximately 3,000 Rust source lines
excluding tests and fixtures. The final audit must show measured final counts
and justify any excess; no final LOC or precision result is claimed now.

## Exact surviving contract

This is the implemented CLI and JSON contract, except that the surviving
rule set remains subject to the precision gate. Schema types are defined in
`crates/dn-runtime/src/lib.rs`; command declarations are in
`apps/dn-cli/src/main.rs` and exercised by `apps/dn-cli/tests/contract.rs`.

### Commands and options

```text
dn-cli scan <PATH> [--profile <NAME|TOML_PATH>] [--json | --markdown]
    [--content] [--hidden] [--fail-on <none|info|low|medium|high|critical>]
    [--summary-only] [--max-files <POSITIVE_INTEGER>]
dn-cli rules [--json]
dn-cli --help
dn-cli --version
```

- `<PATH>` may be a directory or a single file. A single-file result uses its
  basename.
- `--profile` defaults to `default`. The built-ins are `default` and `strict`.
  Both enable all existing rules that pass the precision gate; `default`
  reports low and higher severity, and `strict` also reports info. These choices
  were explicitly answered in the single question round.
- A named `<scan-root>/.dn/profiles/<name>.toml` takes precedence over a
  built-in of the same name; an explicit TOML path is also accepted. For a
  single-file target, its parent is the scan root for local profiles. No YAML or
  inheritance remains. Existing selectors and limits remain available where
  they serve this contract, with documented TOML validation and tests.
- `--json` and `--markdown` are mutually exclusive; text is the default.
  `--content` is the only way to opt into content previews. `--hidden` includes
  hidden candidates subject to ignore rules. `--max-files 0` is rejected.
- `--fail-on` defaults to `none`; an enabled threshold trips when at least one
  finding meets or exceeds it, including under `--summary-only`.
  Summary-only retains actual counters and severity totals but emits `files: []`.
- `review`, `fix`, `doctor`, `profiles`, `validate-profile`, `--fast`,
  `--python-worker`, `--strict-integrations`, and the undocumented `--md`
  alias are removed and recorded in the changelog.
- Exit 0 means success without a tripped threshold; 1 means runtime,
  configuration, argument, or output failure; 2 means a threshold was tripped.
  Exit 3 is retired. Help/version success remains 0.
- The current `rules --json` array uses string keys `name`, `severity`,
  `category`, and `summary` and Boolean `supports_fix`
  (`apps/dn-cli/src/main.rs:551`). Preserve those keys and types; after deleting
  `fix`, `supports_fix` is always false. Rule names/severities match scan
  findings; the final surviving list is determined by the precision gate.

### Scan JSON schema v2

Keep every current top-level key and its JSON type; do not invent keys from the
incorrect old documentation (`crates/dn-runtime/src/lib.rs:270`).

| Object | Required keys and JSON types |
| --- | --- |
| Top level | Strings: `schema_version` (always `"2"`), `root`, `profile`, `profile_source`, `worker`, `provider`, `summary`. Numbers: `files_discovered`, `files_scanned`, `files_selected`, `files_skipped`, `total_files`, `total_bytes`, `skipped_large_files`, `duration_ms`. Boolean: `truncated`. Objects: `metadata`, `stats`, `integrations`, `severity_breakdown`. Arrays: `errors`, `files`, `diagnostics`. |
| `metadata` | Strings: `root`, `profile`, `profile_source`, `command`; number: `duration_ms`; booleans: `truncated`, `summary_only`. |
| `stats` | Numbers: `findings_total`, `files_discovered`, `files_scanned`, `files_selected`, `files_skipped`; object: `severity_breakdown`. |
| `severity_breakdown` in either location | Numbers: `info`, `low`, `medium`, `high`, `critical`. |
| `integrations` | Objects `worker` and `provider`; each has booleans `enabled`, `used`, `strict`, all false, and string `mode`, `"disabled"`. Top-level `worker` and `provider` remain strings. |
| `errors` | Array of strings. |
| `files[]` | String `path`, number `size`, array `findings`; optional string `content_preview`. |
| `files[].findings[]` | Strings `severity`, `rule`, `message`; optional strings `category`, `source`; optional unsigned-number `line`. File-level findings may omit a line. |
| `diagnostics[]` | Strings `level`, `source`, `code`, `message`; optional string `path`. |

The schema's optionality comes from the Serde annotations in
`crates/dn-runtime/src/lib.rs`. Both selected-file counters and all
representations report the same actual count, even in summary-only mode
(`apps/dn-cli/tests/contract.rs`).

Directory traversal respects ignore rules, hidden-file selection and configured
file/byte bounds; symlinks are not followed. Selection is ordered by relative
name within each directory before the file limit, and findings sort by
descending severity, then line, then rule ID (`crates/dn-runtime/src/lib.rs`).
Consecutive equivalent JSON scans match after normalizing both `duration_ms`
fields and the elapsed duration embedded in `summary`; test-root paths are
also normalized for portable goldens. The current source emits elapsed time in
three places (`crates/dn-runtime/src/lib.rs:1817`,
`crates/dn-runtime/src/lib.rs:1859`).

## Deletion and dependency plan

The following are intended tracked paths or tracked contents, subject to the
approval gate; an entry naming a directory never authorizes deleting untracked
children. `git ls-files` is the authority for tracked membership.

- `crates/dn-runtime/src/provider.rs`, `crates/dn-runtime/src/worker/`,
  `crates/dn-ipc/`, `crates/dn-workers/`, `schemas/`.
- Tracked contents of `workers/c/`, `workers/python/`, `workers/java/`,
  `workers/typescript/`, and `tests/c/`; preserve the untracked
  `tests/c/.dn-cache` and any other untracked files.
- `profiles/kernel-c.toml`, obsolete tracked `examples/profiles/` templates,
  and other profile-specific tracked examples that no longer describe the
  retained TOML format; replace only if needed for a tested documented example.
- Untrack the existing modified `.dn-cache` without changing its bytes, and
  ignore cache files without deleting local copies; eliminate cache code and
  cache-specific tests.
- `docker/`, `docker-compose.yml`, `nix/`, `packaging/`,
  `.github/workflows/clippy.yml`, `.github/workflows/docs-consistency.yml`,
  `.github/workflows/release.yml`, `.github/workflows/smoke.yml`,
  `.github/actions/dn-kernel/action.yml`, `scripts/dev.sh`,
  `scripts/healthcheck.sh`, and the obsolete `scripts/smoke.sh`
  (`scripts/smoke.sh:4`). Rewrite `.github/workflows/ci.yml` as the only
  workflow, and replace the obsolete smoke with a real install check.
- Remove obsolete tracked documentation after folding still-true guidance into
  the final set: `README.md`, `docs/architecture.md`, `docs/output.md`,
  `docs/rules.md`, `CHANGELOG.md`, `CONTRIBUTING.md`, `SECURITY.md`, `LICENSE`,
  and `AUDIT.md`. Update or remove stale `Makefile` targets
  (`Makefile:3`, `Makefile:21`).

Remove `reqwest` with provider deletion; `dn-ipc`, `dn-workers`, and `which`
with workers; `sha2` with cache; `serde_yaml` with YAML; and unused `tracing`,
`tracing-subscriber`, and `thiserror`. The baseline dependency declarations and
imports are at `Cargo.toml:19`, `crates/dn-runtime/Cargo.toml:7`,
`apps/dn-cli/Cargo.toml:13`, and `crates/dn-workers/src/lib.rs:1`; verify the
final graph and remove any other dependency used only by deleted code. Keep
only dependencies needed by the surviving scanner and CLI; do not add an
unjustified replacement dependency.

## Ordered commits and acceptance

The approval gate has been passed. Each completed slice, including each
subsystem deletion, updates relevant docs and this audit in the same unsigned
commit, then reports the commit, changed areas, actual evidence, LOC/dependency
delta, intentionally lost behavior, and next slice. Every commit must pass:

```text
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
the repository's install smoke check
```

1. **Slice 0: verifiable baseline.** Resolve conflict markers in `.gitignore`,
   the CI workflow, and the tracked issue and pull-request templates; replace all
   workflows with one enforcing fmt, clippy, tests, and an initial install
   smoke; remove tracked C build outputs; untrack the modified cache without
   changing it; track the existing ignored `Cargo.lock` without overwriting it;
   align version claims to 1.0.0; format as needed. The initial smoke exercises
   a self-contained local scan; strengthen it in slice 6. Verify all four
   commands above, lock tracking, no tracked conflict markers or build outputs,
   and preservation of the original cache bytes.
2. **Slice 1: characterization.** Add the requested fixture tree and normalized
   JSON, text, and Markdown goldens; characterize all surviving commands, flags,
   exits, current false positives, and single-file behavior. Goldens normalize
   paths and every duration, including the summary. Run all four checks.
3. **Slice 2: one engine.** Port all five existing local detector IDs into the
   registry before replacing the scan call; delete duplicated heuristics and
   severity sources. Test registry/scan ID and severity parity, line numbers
   where applicable, and explain each changed golden expectation. Run all four
   checks.
4. **Slice 3: one commit per deletion.** In order: provider/`reqwest`; workers,
   IPC, schemas, worker docs, C fixtures and C build targets; kernel profile and
   workflow; persistent cache; removed commands/alias; YAML, inheritance and
   unused built-ins; remaining unused dependencies. Remove dead flags and
   references with the subsystem that owned them, update the changelog, and run
   all four checks after each individual commit. Keep all v2 fields and types.
5. **Slice 4: public contract.** Reconcile text, Markdown, JSON, selected counts,
   summary-only behavior and thresholds; complete flag cleanup; test exits 0,
   1 and 2, each threshold including critical with synthetic test data, output
   failure, and help/docs parity. Run all four checks.
6. **Slice 5: precision gate.** Add labeled positives and negatives per
   retained rule, including prose, comments, fixtures, and documentation;
   measure per-rule precision with at least one true positive and at least 90%
   precision per retained rule. Fix, demote, or delete failures; require no
   findings on project prose and no false positives on project source outside
   fixtures. Record the actual table and run all four checks.
7. **Slice 6: distribution proof.** Build release, copy only the binary to an
   external temporary directory, scan a separate fixture without the source
   tree, and verify `cargo install --path apps/dn-cli`. Automate the smoke,
   inspect for runtime build-path dependencies, and run all four checks.
8. **Slice 7: docs collapse.** Reduce `docs/` to architecture, output, and
   rules; retain only the listed root docs. Check all flags and commands against
   help and tests; verify links and examples; run all four checks and a release
   build. Record final LOC, dependency graph, precision table and hygiene.

Across the slices, tests must cover empty directories, direct files, exact and
over-limit sizes, max-files 0/1, unreadable and invalid UTF-8 input, binary and
hidden files, symlink loops, nonexistent paths, malformed and unknown profiles,
stable sorting, output parity, and JSON/output error handling. If permission
tests cannot reproduce unreadability under the current user, use a controlled
error injection and state the limitation rather than reporting a false pass.

## Risk register and recovery

| Risk | Mitigation and evidence |
| --- | --- |
| Untracking/deleting the dirty cache could destroy user data. | `git status --short --branch --untracked-files=all` shows `.dn-cache` is modified and `tests/c/.dn-cache` is untracked. Use index-only removal for the former and preserve all untracked files; verify hashes before and after. |
| Unifying the engine could silently drop the five active rules. | The registry contains their metadata but not their detector branches (`crates/dn-runtime/src/rules.rs:25`, `crates/dn-runtime/src/rules.rs:841`). Port and characterize them before deleting the old path. |
| Removing integrations or old commands breaks callers. | Current entry points are listed at `apps/dn-cli/src/main.rs:21`, and worker/provider branches at `crates/dn-runtime/src/lib.rs:1661`. Record each intentional loss in the same commit's changelog and report. |
| JSON v2 clients break on field or type changes. | The currently serialized field definitions are at `crates/dn-runtime/src/lib.rs:20`, `crates/dn-runtime/src/lib.rs:238`, and `crates/dn-runtime/src/lib.rs:270`. Lock top-level and nested names/types with tests, retaining disabled integration objects. |
| A precision corpus is gamed or has no true positives. | Require labeled positives and realistic negatives, report per-rule counts and precision, and delete any rule that fails the stated threshold. No current precision result was measured. |
| File ordering and time fields make goldens unstable. | Current report computes elapsed time in metadata, top-level duration, and summary (`crates/dn-runtime/src/lib.rs:1817`, `crates/dn-runtime/src/lib.rs:1859`); normalize only these volatile values and test ordering before limits. |
| Installed binary still depends on source checkout. | Current worker lookup embeds the manifest path (`crates/dn-runtime/src/worker/registry.rs:32`); test a copied release binary after the build source is unavailable. |
| Recovery loses earlier work or rewrites history. | Baseline commit `114dea3e07e790de7589873f0ed8abd2586fce9b` remains in Git; each slice gets an independent unsigned commit. Inspect or revert commits through ordinary new commits; do not reset the user's dirty files, amend, rebase, force-push, or rewrite history. |

## Open questions

None remain. The user selected support for direct file targets and chose
low-and-higher for `default` and info-and-higher for `strict` in the single
question round, and approved the ordered plan.
