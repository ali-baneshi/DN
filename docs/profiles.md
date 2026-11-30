# Profiles

The built-ins are `default` and `strict`. Both enable registered rules;
`default` reports low and higher severity, while `strict` also reports info.

Use a named TOML profile in `<scan-root>/.dn/profiles/<name>.toml`, or pass a
TOML file path to `--profile`. Named local profiles take precedence over
built-ins. For a single-file scan, local profiles resolve from its parent.
YAML, inheritance, unknown profile fields, unknown rules, and zero limits are
rejected.

For example:

```toml
name = "local"

[rules]
deterministic_rules = ["weak-hash-usage", "sql-string-concatenation"]

[limits]
max_files = 500
max_file_size_bytes = 1048576
max_file_read_bytes = 32768
max_total_bytes = 52428800

[output]
severity_threshold = "low"
```

The supported sections are `rules`, `limits`, `file_selection`, and `output`.
File selection can specify `include_hidden`, `include_binary`, `include_globs`,
and `exclude_globs`. `rules.prioritize` can include registered rule IDs whose
findings bypass the output severity threshold. Content previews require the
CLI's `--content` option.
