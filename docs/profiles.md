# Profiles

`dn-kernel` uses profile-driven policy to keep scans predictable and team-friendly.
A profile controls what is scanned and which rules run.

## Profile sources and discovery

Profiles are resolved in this order:

1. explicit file path
2. scan-root local profile at `<root>/.dn/profiles/<name>.toml|yml|yaml`
3. built-in profile

`<root>` is the first argument of `scan` or `review`.

## Built-in profiles

- `quick`
- `security`
- `architecture`
- `deep`
- `performance`
- `maintainability`
- `legacy-modernization`
- `pre-merge`
- `strict`
- `educational`
- `production-readiness`
- `kernel-c`

## Recommended starting points

If you want a profile that people can adopt quickly in an open-source project, start from one of these:

- `quick`: fast local sanity check while iterating
- `pre-merge`: CI-friendly gate with bounded limits
- `security`: secret and safety review
- `production-readiness`: stronger maintainability and safety bias for release prep
- `kernel-c`: legacy file selection; kernel worker findings are no longer available

Tracked examples under `examples/profiles/` are meant to be copied and edited:

- `ci-fast.toml`
- `my-security.toml`
- `maintainer-review.toml`
- `legacy-audit.toml`

## Local profile format

Profiles are TOML or YAML files with these sections:

- `name` (required)
- `inherits` (optional)
- `[rules]`
- `[file_selection]`
- `[limits]`
- `[output]`

```toml
name = "my-security"
inherits = "security"
include_hidden = true

[rules]
deterministic_rules = ["todo-comment", "possible-secret", "unsafe-usage"]
prioritize = ["possible-secret", "unsafe-usage"]

[file_selection]
include_binary = false
include_hidden = true
exclude_globs = [".git/**", "target/**"]

[limits]
max_file_size_bytes = 2_097_152
max_file_read_bytes = 16_384
max_total_bytes = 50_000_000
max_files = 10_000

```

`include_hidden` is accepted at top-level for compatibility and is equivalent to `file_selection.include_hidden`.

Tracked example profiles are available under `examples/profiles/` for validation and experimentation.
If you want the scanner to resolve one by local profile name, copy it into `<scan-root>/.dn/profiles/`.

## Custom profile workflow

Fastest path for a team-specific profile:

1. copy the closest file from `examples/profiles/`
2. place it at `<scan-root>/.dn/profiles/<name>.toml`
3. run `dn-cli validate-profile <path> <root>`
4. run `dn-cli profiles show <name> <root> --json`
5. tune rules and limits based on the repository

In practice:

- keep `deterministic_rules` small and explicit for stable CI behavior
- prefer profile inheritance over duplicating large blocks

## Validation rules

A profile is rejected when:

- `name` is empty
- `limits.max_files = 0`
- `limits.max_total_bytes = 0`
- `limits.max_file_read_bytes = 0`
- traversal-like values are used in profile names or inheritance names

A profile may still be valid but emit diagnostics when:

- non-standard severity strings are normalized

## Inheritance and merge behavior

- scalar values override when non-zero or explicitly set
- list fields override when non-empty
- `include_binary` and `include_hidden` are additive
- builtin profiles can be inherited by local profiles

## Practical recipes

### CI quality gate

```toml
name = "pre-merge-fast"
inherits = "pre-merge"
[limits]
max_files = 2500
```

### Maintainer-oriented first release pass

```toml
name = "maintainer-review"
inherits = "production-readiness"
include_hidden = true

[rules]
prioritize = ["possible-secret", "hardcoded-value", "unsafe-usage"]

```
