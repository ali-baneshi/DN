# dn-kernel Review Report

## Execution Summary

- Root: `<ROOT>`
- Profile: `strict`
- Profile source: `builtin`
- Command: `scan`
- Files discovered: 1
- Files scanned: 1
- Files selected: 1
- Duration: <DURATION>ms
- Truncated: false
- Summary only: false

## Integration Status

- Worker: `disabled`
- Provider: `disabled@builtin`

## Severity Breakdown

- Findings total: 4
- info=1 low=0 medium=0 high=3 critical=0

## Findings

### `noise.py`
- **high** [rule-registry / possible-secret line 2] Possible secret or sensitive value text detected
- **high** [rule-registry / hardcoded-value line 2] Possible hardcoded credential-like token detected
- **high** [rule-registry / unsafe-usage line 3] Possible unsafe usage detected
- **info** [rule-registry / todo-comment line 1] TODO marker found in file content

## Diagnostics

- No diagnostics reported.
