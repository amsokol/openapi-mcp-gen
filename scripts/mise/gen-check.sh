#!/usr/bin/env bash
# Fails when a generated file is not what the current tools write.
# Run it as `mise run gen:check`.
set -euo pipefail

cd "$(dirname "$0")/../.."

fresh=$(mktemp -d)
trap 'rm -rf "$fresh"' EXIT
bash scripts/mise/gen.sh "$fresh"

stale=0
while read -r file; do
  if ! diff -u "$file" "$fresh/$file" >&2; then
    stale=1
  fi
done < <(cd "$fresh" && find . -type f | sed 's|^\./||' | sort)
# What was written once and is written no more. A document that is written by hand has a
# program that is made from it.
for file in examples/*/openapi.json; do
  if [[ ! -e "$fresh/$file" && ! -e "$(dirname "$file")/rust" ]]; then
    echo "$file is left over, no contract gives it: delete it" >&2
    stale=1
  fi
done

for settings in examples/*/rust/openapi-mcp-rust.toml; do
  cargo run --quiet --locked --package openapi-mcp-rust -- check --settings "$settings" || stale=1
done
if [[ "$stale" == 1 ]]; then
  echo 'generated files are out of date: run mise run gen' >&2
fi
exit "$stale"
