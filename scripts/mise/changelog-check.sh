#!/usr/bin/env bash
# Fails when a CHANGELOG.md is not what the records give, when a record is not whole,
# and when a change has no record: that of the working tree, or a commit since
# origin/main. CI names in CHANGES_SINCE the commit before those that were pushed.
# Run it as `mise run changelog:check`.
set -euo pipefail

cd "$(dirname "$0")/../.."

failed=0
fail() {
  echo "$1" >&2
  failed=1
}

# changie prints the changelogs one after the other, in the order of .changie.yaml.
if ! diff <(changie merge --dry-run --include-unreleased '## Unreleased') \
  <(sed -n 's/^    changelog: //p' .changie.yaml | xargs cat) >&2; then
  fail 'a CHANGELOG.md is not what the records give: run mise run changelog'
fi

# changie checks the changelog and the kind when it writes a record, not when a
# record was edited since.
projects=$(sed -n 's/^    key: //p' .changie.yaml)
kinds=$(sed -nE 's/^  - label: ([A-Z][a-z]+)$/\1/p' .changie.yaml)
for record in .changes/unreleased/*.yaml; do
  [[ -e "$record" ]] || continue
  project=$(sed -n 's/^project: //p' "$record")
  kind=$(sed -n 's/^kind: //p' "$record")
  grep -qxF -- "$project" <<<"$projects" || fail "$record: .changie.yaml has no project \"$project\""
  grep -qxF -- "$kind" <<<"$kinds" || fail "$record: .changie.yaml has no kind \"$kind\""
  # A long text is folded over lines, so the words are looked for without the breaks.
  if grep -qx 'kind: Breaking' "$record" && ! grep -q 'What to do: ' <<<"$(tr -s '\n ' ' ' <"$record")"; then
    fail "$record: a Breaking change ends with \"What to do: …\""
  fi
done

# Whether a list of files that were added or changed has a record in it, or the text
# of a version, which a release makes of the records.
has_record() {
  grep -qE '^\.changes/(unreleased/[^/]+\.yaml|[a-z]+/v?[0-9][^/]*\.md)$' <<<"$1"
}
remedy='mise run change -- -j <changelog> -k <kind> -b "<text>"'

if [[ -n "$(git status --porcelain)" ]]; then
  files=$(git diff --name-only --diff-filter=d HEAD && git ls-files --others --exclude-standard)
  has_record "$files" || fail "the change in the working tree has no record: $remedy"
fi

since=${CHANGES_SINCE:-origin/main}
if git rev-parse --quiet --verify "$since^{commit}" >/dev/null; then
  commits=$(git rev-list --no-merges "$since..HEAD")
else
  # A branch that is new or was written over: nothing says where its commits begin.
  commits=$(git rev-list --no-merges --max-count=1 HEAD)
fi
for commit in $commits; do
  files=$(git diff-tree --no-commit-id --name-only -r --root --diff-filter=d "$commit")
  has_record "$files" || fail "commit $(git log -1 --format='%h "%s"' "$commit") has no record: $remedy"
done
exit "$failed"
