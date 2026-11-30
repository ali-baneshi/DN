#!/usr/bin/env sh
set -eu

root=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
scratch=$(mktemp -d /tmp/dn-install-smoke.XXXXXX)
trap 'rm -rf "$scratch"' EXIT HUP INT TERM

CARGO_TARGET_DIR="$root/target" cargo build --release --locked --offline --manifest-path "$root/Cargo.toml"
mkdir -p "$scratch/copied" "$scratch/project" "$scratch/home" "$scratch/empty-bin"
cp "$root/target/release/dn-cli" "$scratch/copied/dn-cli"
printf 'import hashlib\ndigest = hashlib.md5(data)\n' > "$scratch/project/main.py"
(cd "$scratch/project" && env -i HOME="$scratch/home" PATH="$scratch/empty-bin" \
  "$scratch/copied/dn-cli" scan . --json > "$scratch/copied-report.json")
grep -q '"schema_version": "2"' "$scratch/copied-report.json"
grep -q '"files_scanned": 1' "$scratch/copied-report.json"
grep -q '"rule": "weak-hash-usage"' "$scratch/copied-report.json"
grep -q '"line": 2' "$scratch/copied-report.json"

CARGO_TARGET_DIR="$root/target" cargo install --locked --offline --path "$root/apps/dn-cli" --root "$scratch/install"
(cd "$scratch/project" && env -i HOME="$scratch/home" PATH="$scratch/empty-bin" \
  "$scratch/install/bin/dn-cli" scan . --json > "$scratch/report.json")
grep -q '"schema_version": "2"' "$scratch/report.json"
grep -q '"files_scanned": 1' "$scratch/report.json"
grep -q '"rule": "weak-hash-usage"' "$scratch/report.json"
grep -q '"line": 2' "$scratch/report.json"
printf 'install smoke passed\n'
