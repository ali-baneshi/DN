# Architecture

`dn-cli` is one native executable built from two workspace crates. The CLI
parses arguments, renders reports, and sets exit codes; `dn-runtime` loads
profiles, selects files, runs the registry, and builds the report.

```text
scan <path> -> validate profile -> sorted, ignore-aware traversal
            -> bounded UTF-8 read -> registered rules -> filter and sort
            -> counters + diagnostics + schema-v2 report
            -> text / Markdown / JSON -> threshold exit
rules ------> registry metadata
```

A scan accepts a directory or a single file. Named profiles resolve from the
directory being scanned, or from the file's parent. Local TOML profiles override
built-ins of the same name. Directory entries are visited in sorted order at
each level; ignore rules and profile globs filter candidates before limits are
applied. Git ignore settings outside the scan root can affect selection.
Directory traversal does not follow symlinks; an explicitly named root is
canonicalized.

The runtime checks file size and cumulative selected size before reading, and
reads at most the configured prefix. Binary and invalid UTF-8 prefixes are
skipped by default. It then runs the single registry for recognized file types,
filters findings using the profile, and orders findings by severity, line, and
rule ID. Unsupported types may still count as scanned. All retained rules
report line numbers. The limits do not guarantee a complete scan or bound all
traversal work. The scanner does not write a persistent cache, modify scanned
files, launch workers, or call a network service.

The CLI and runtime are implemented in `apps/dn-cli/src/main.rs`,
`crates/dn-runtime/src/lib.rs`, and `crates/dn-runtime/src/rules.rs`.
`docs/output.md` specifies the stable v2 fields and `docs/rules.md` describes
the rules and their measured precision.
