#!/usr/bin/env bash
# Fails when a tag cannot be released: it names no program, another version than the
# program has, one without a changelog, or a commit that is not on main. With a program
# in place of a tag, for a rehearsal, the same is asked of the version that the program has.
# Only one that has no version yet, 0.0.0, is let through without.
# Prints what the workflow needs to know, a line for each.
# Run it as `mise run release:check -- <tag or program>`.
set -euo pipefail

cd "$(dirname "$0")/../.."

stop() {
  echo "$1" >&2
  exit 1
}

given=${1:?say a tag or a program}
program=$given
tagged=
if [[ "$given" =~ ^(.+)-v([0-9]+\.[0-9]+\.[0-9]+)$ ]]; then
  program=${BASH_REMATCH[1]}
  tagged=${BASH_REMATCH[2]}
fi

# The library is a crate too, but nothing that is given out.
key=
for manifest in generator/*/Cargo.toml; do
  if grep -qxF "name = \"$program\"" "$manifest"; then
    key=$(basename "$(dirname "$manifest")")
    break
  fi
done
if [[ -z "$key" ]] || ! grep -qx "    key: $key" .changie.yaml; then
  stop "\"$program\" is no program of this repository"
fi
version=$(sed -n 's/^version = "\(.*\)"$/\1/p' "$manifest")
notes=.changes/$key/$version.md

if [[ -z "$tagged" && "$version" != 0.0.0 ]]; then
  tagged=$version
fi
if [[ -n "$tagged" ]]; then
  [[ "$tagged" == "$version" ]] || stop "the tag says $tagged, and $manifest says $version"
  [[ -f "$notes" ]] || stop "$version has no changelog: mise run release -- $key $version makes it"
  git merge-base --is-ancestor HEAD origin/main || stop 'the commit is not on main'
fi

echo "program=$program"
echo "version=$version"
echo "notes=$notes"
