#!/usr/bin/env sh
set -eu

root=$(CDPATH= cd -- "$(dirname "$0")/.." && pwd)
scratch=$(mktemp -d)
trap 'rm -rf "$scratch"' EXIT HUP INT TERM

CARGO_TARGET_DIR="$root/target" cargo install --locked --offline --path "$root/apps/dn-cli" --root "$scratch/install"
mkdir "$scratch/project"
printf 'fn main() {}\n' > "$scratch/project/main.rs"
(cd "$scratch/project" && "$scratch/install/bin/dn-cli" scan . --profile default --json > "$scratch/report.json")
grep -q '"schema_version": "2"' "$scratch/report.json"
grep -q '"files_scanned": 1' "$scratch/report.json"
printf 'install smoke passed\n'
