# Troubleshooting

## Unknown profile

Use a known profile name:

```bash
cargo run -p dn-cli -- scan . --profile quick
```

If using a local profile, ensure the file is under `<root>/.dn/profiles/<name>.toml|yml|yaml`.

If you are building a new custom profile, start from `examples/profiles/` and validate it before scanning:

```bash
dn-cli validate-profile examples/profiles/ci-fast.toml .
```

## Too many false positives

- prefer `pre-merge` or a trimmed custom profile in CI rather than the broadest local profile
- review placeholder and prose matches; the current rules do not suppress them

## Missed suspicious files

- increase `limits.max_file_read_bytes` if important indicators are located after the initial preview window

## `--hidden` appears ineffective

- confirm the intended root path
- check `.gitignore` and profile `exclude_globs`
- verify that the profile itself does not override hidden behavior unexpectedly

## JSON output looks incomplete

- use `--json` explicitly
- use `--content` if previews are needed
- avoid `--summary-only` if you want full `files` entries

## `doctor` reports warnings

- `doctor` is intentionally advisory for missing local or example profiles

## `--fail-on` behavior surprises me

- exit code `2` means scan succeeded but findings crossed the configured threshold
- exit code `1` means scan or configuration failed
- exit code `3` is reserved for `doctor` and `validate-profile`

## `--content` leaks sensitive text

- avoid sharing reports generated with `--content`
- prefer `--summary-only --json` in CI when public artifacts are involved
- rotate secrets if sensitive material was exposed in logs
