# Security Policy

## Supported versions

Security support is best effort. Reports about trust boundaries, data exposure,
or scan integrity are especially useful.

## Reporting vulnerabilities

If you believe you found a security issue:

1. Avoid posting it publicly before triage.
2. Contact the maintainer through a private reporting channel.
3. Include:
   - version or commit SHA,
   - exact command/profile path,
   - reproduction steps,
   - whether untrusted repository inputs are required.

If no dedicated contact is published, request a private reporting path from the maintainer before public disclosure.

## Expected risk areas

- JSON `--content` previews can expose secrets or sensitive code.
- JSON and Markdown reports can contain paths and finding metadata; treat reports as potentially sensitive artifacts.
- Scan limits do not guarantee complete coverage or bound all traversal work, CPU time, or memory use.
- Heuristic findings can miss issues and can flag safe code. A successful exit does not establish that a repository is safe.
- A repository's `.dn/profiles/` can override built-in profile names and change the rules or limits used.

## Hardening guidance for operators

- Keep trusted custom profiles under version control and review them in shared environments.
- Use an explicit trusted profile path or check `profile_source` when scanning an untrusted repository.
- Inspect JSON `truncated`, skipped-file counts, and `diagnostics` in CI, along with the expected file scope. These fields do not identify every omission.
- Avoid sharing `--content` reports outside controlled environments.
- Pin the profile and account for local and global ignore settings when repeatability matters.
