# Rules

`dn-cli rules` lists the registry and `dn-cli rules --json` emits its machine
readable form. Findings use the same IDs and severities. `default` reports
low and higher; `strict` also reports info. The registry currently has no low
or critical rule.

The table's true-positive (TP) and false-positive (FP) counts come from
`cargo test -p dn-cli --test precision -- --nocapture`. Precision is
`TP / (TP + FP)` on the hand-labeled corpus in `tests/fixtures/precision/`,
which contains 37 positive examples across all ten rules. Each listed positive
must be found, and each rule must reach 90% precision in that test. These small,
curated examples do not establish real-world precision or recall; 100% in the
table does not mean a rule will find every issue or avoid false positives.

| Rule | Severity | Example pattern | TP | FP | Precision |
| --- | --- | --- | ---: | ---: | ---: |
| `todo-comment` | info | `# TODO: replace this` | 3 | 0 | 100% |
| `unsafe-usage` | high | `unsafe { operation(); }` in Rust | 3 | 0 | 100% |
| `hardcoded-value` | high | `password = "gT9kM2qR8xY4zN6v"` | 3 | 0 | 100% |
| `wildcard-import` | medium | `from utilities import *` | 3 | 0 | 100% |
| `empty-error-handler` | medium | Python `except` containing only `pass` | 4 | 0 | 100% |
| `weak-hash-usage` | high | `hashlib.md5(data)` | 4 | 0 | 100% |
| `insecure-random` | high | `session_token = random.random()` | 4 | 0 | 100% |
| `shell-command-concatenation` | high | `subprocess.run("echo " + user, shell=True)` | 5 | 0 | 100% |
| `sql-string-concatenation` | high | `cursor.execute("SELECT * FROM users WHERE id = " + user)` | 6 | 0 | 100% |
| `dangerous-deserialization` | high | `pickle.loads(payload)` | 2 | 0 | 100% |

These are bounded text heuristics, not a parser or data-flow analysis. The
scanner attempts to mask ordinary comments, strings, Python triple-quoted
strings, and Rust raw strings when identifying executable patterns, but this
does not model every language construct. The TODO rule intentionally examines
recognized comments. Markdown and unknown file types are not analyzed by the
registry; the absence of findings in a documentation file is not evidence
that its contents were checked. Patterns are generally limited to one line;
aliases and other spellings can be missed. Recognized extensions and scan
limits are listed in the [README](../README.md#scope-and-limitations).

The credential rule considers assignment names such as `password`,
`client_secret`, `access_token`, and `api_key`; a literal must contain at
least 12 UTF-8 bytes and must not contain common placeholder words. This
reduces noise and can also hide real credentials. The unsafe rule only checks
specific Rust constructs. Wildcard imports are checked in Python and Java.
Python subprocess matching requires `shell=True` on the same line; `os.system`
is checked separately. SQL matching requires a recognized query expression
and dynamic construction. MD5 and SHA-1 are weak for security-sensitive use,
but the scanner cannot determine the purpose of a particular call. Unsafe
deserialization findings likewise identify APIs, not whether input is
actually untrusted. Review each finding in context.
