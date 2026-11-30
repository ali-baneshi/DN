# Rules

`dn-cli rules` lists the registry and `dn-cli rules --json` emits its machine
readable form. Findings use the same IDs and severities. `default` reports
low and higher; `strict` also reports info. The registry currently has no low
or critical rule.

The table's true-positive (TP) and false-positive (FP) counts come from
`cargo test -p dn-cli --test precision -- --nocapture`. Precision is
`TP / (TP + FP)` on the small labeled corpus in
`tests/fixtures/precision/`; it is not an estimate of performance on other
repositories. Each listed positive must be found, and each rule must reach
90% precision in the test.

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
scanner masks ordinary comments, strings, Python triple-quoted strings, and
Rust raw strings when identifying executable patterns. Documentation and
unknown file types are not analyzed as code. Patterns are generally limited
to one line; aliases and other spellings can be missed.

The credential rule considers assignment names such as `password`,
`client_secret`, `access_token`, and `api_key`; a literal must contain at
least 12 characters and must not contain common placeholder words. This
reduces noise and can also hide real credentials. The unsafe rule only checks
Rust constructs. Wildcard imports are checked in Python and Java. Shell
matching for Python subprocess calls requires `shell=True`; list-style
arguments without a shell do not match. SQL matching requires a recognized
query expression and dynamic construction. MD5 and SHA-1 are weak for
security-sensitive use, but the scanner cannot determine the purpose of a
particular call. Unsafe deserialization findings likewise identify APIs, not
whether input is actually untrusted.
