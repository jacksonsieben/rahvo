#!/usr/bin/env bash
# The changelog (docs/releases.md, "Changelog"), in the Keep a Changelog format
# (https://keepachangelog.com/en/1.1.0/): made at release time from the pull requests
# merged since the last tag, never edited by pull requests themselves.
#
#   changelog.sh section <version>  Prints the section of <version>: every PR merged
#                                   on main since the last tag `v*`, by its title,
#                                   grouped by type.
#   changelog.sh write <version>    Puts that section at the top of CHANGELOG.md, and
#                                   its compare link with the others at the bottom.
#   changelog.sh notes <version>    Prints the section of <version> from CHANGELOG.md,
#                                   without its heading (the GitHub Release's notes).
#
# The PRs are the first-parent commits of main whose subject ends with `(#<number>)`
# (squash merges) or starts with `Merge pull request #<number>`; a commit without one is
# listed by its subject. Their titles, labels and the labels of the issues they close
# come from GitHub in one GraphQL call (needs gh and GITHUB_REPOSITORY), or from
# PRS_JSON, a file with that call's answer, to try it offline. Release PRs
# (`Release v…`, branch `release/next`) are left out.
#
# Types, in this order (the first that matches):
#   Dependencies     label `dependencies`, or by Dependabot
#   Security         label `security` on the PR or on an issue it closes
#   Fixed            label `bug` on the PR or on an issue it closes
#   Design           title `Design: …`
#   Docs             title `Docs: …`
#   CI and releases  title `CI: …`, `Release: …`, `Deploy: …`
#   Added            label `enhancement` or `feature` on the PR or on an issue it closes
#   Changed          everything else
# and listed as Added, Changed, Fixed, Security, Design, Docs, CI and releases,
# Dependencies.
#
# ROOT (default: this repository), FROM (default: the last tag `v*` before HEAD),
# HEAD (default: HEAD), DATE (default: today, UTC), GITHUB_REPOSITORY (default:
# jacksonsieben/rahvo, for the compare links).
set -euo pipefail

ROOT=${ROOT:-$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)}
HEAD=${HEAD:-HEAD}
DATE=${DATE:-$(date -u +%F)}
REPO_URL=${GITHUB_SERVER_URL:-https://github.com}/${GITHUB_REPOSITORY:-jacksonsieben/rahvo}
file=$ROOT/CHANGELOG.md

git_() { git -C "$ROOT" "$@"; }

# The tag the release starts from: FROM, or the last tag `v*` before HEAD.
last_tag() {
  if [ -n "${FROM:-}" ]; then
    echo "$FROM"
  else
    git_ describe --tags --abbrev=0 --match 'v*' "$HEAD" 2>/dev/null || true
  fi
}

# The commits since the last tag, as JSON: [{number, subject}], oldest first.
commits() {
  local last range
  last=$(last_tag)
  range=${last:+$last..}$HEAD
  git_ log --first-parent --reverse --format=%s "$range" | jq -R -s '
    split("\n") | map(select(length > 0)) | map(
      (capture("\\(#(?<n>[0-9]+)\\)$") // capture("^Merge pull request #(?<n>[0-9]+) ") // {n: null}) as $m
      | {number: ($m.n | if . then tonumber else null end), subject: .})'
}

# GitHub's data for those PRs: {"data": {"repository": {"pr<n>": {...}}}}.
prs() {
  local numbers=$1
  if [ -n "${PRS_JSON:-}" ]; then
    cat "$PRS_JSON"
    return
  fi
  if [ -z "$numbers" ]; then
    echo '{"data":{"repository":{}}}'
    return
  fi
  local fields='number title headRefName author { login } labels(first: 20) { nodes { name } }
    closingIssuesReferences(first: 10) { nodes { labels(first: 20) { nodes { name } } } }'
  local query="query(\$owner: String!, \$repo: String!) { repository(owner: \$owner, name: \$repo) {"
  local n
  for n in $numbers; do query+=" pr$n: pullRequest(number: $n) { $fields }"; done
  query+=" } }"
  gh api graphql -F owner="${GITHUB_REPOSITORY%%/*}" -F repo="${GITHUB_REPOSITORY#*/}" -f query="$query"
}

section() {
  local version=${1:?usage: changelog.sh section <version>} list numbers
  list=$(commits)
  numbers=$(jq -r '.[].number | select(. != null)' <<<"$list" | tr '\n' ' ')
  prs "$numbers" | jq -r --argjson commits "$list" --arg version "$version" --arg date "$DATE" '
    (.data.repository // {}) as $prs
    | [ $commits[]
        | . as $c
        | ($prs["pr\($c.number)"] // {}) as $pr
        | {
            title: ($pr.title // ($c.subject | sub("\\s*\\(#[0-9]+\\)$"; ""))),
            number: $c.number,
            branch: ($pr.headRefName // ""),
            author: ($pr.author.login // ""),
            labels: ([$pr.labels.nodes[]?.name] + [$pr.closingIssuesReferences.nodes[]?.labels.nodes[]?.name])
          }
        | select((.title | test("^Release v[0-9]")) or .branch == "release/next" | not)
        | . + {type: (
            if (.labels | index("dependencies")) or (.author | test("^dependabot")) then "Dependencies"
            elif .labels | index("security") then "Security"
            elif .labels | index("bug") then "Fixed"
            elif .title | test("^Design:") then "Design"
            elif .title | test("^Docs:") then "Docs"
            elif .title | test("^(CI|Release|Deploy):") then "CI and releases"
            elif (.labels | index("enhancement")) or (.labels | index("feature")) then "Added"
            else "Changed" end)}
      ] as $entries
    | ["Added", "Changed", "Fixed", "Security", "Design", "Docs", "CI and releases", "Dependencies"] as $order
    | "## [\($version)] - \($date)\n"
      + (if ($entries | length) == 0 then "\nNo changes.\n" else "" end)
      + ([ $order[] as $t
           | [$entries[] | select(.type == $t)]
           | select(length > 0)
           | "\n### \($t)\n\n"
             + (map("- \(.title)" + (if .number then " (#\(.number))" else "" end)) | join("\n"))
             + "\n"
         ] | join(""))'
}

# The link of <version>'s heading: what changed since the last tag, or the tag itself.
link() {
  local version=$1 last
  last=$(last_tag)
  if [ -n "$last" ]; then
    echo "[$version]: $REPO_URL/compare/$last...v$version"
  else
    echo "[$version]: $REPO_URL/releases/tag/v$version"
  fi
}

write() {
  local version=${1:?usage: changelog.sh write <version>} new ref tmp
  new=$(section "$version")
  ref=$(link "$version")
  if [ ! -f "$file" ]; then
    printf '%s\n' '# Changelog' '' \
      'All notable changes to Rahvo, made at release time from the titles of the pull' \
      'requests merged since the previous release (docs/releases.md).' '' \
      'The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),' \
      'and Rahvo adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).' >"$file"
  fi
  if grep -qF "## [$version] " "$file"; then
    echo "CHANGELOG.md already has $version." >&2
    return 1
  fi
  tmp=$(mktemp)
  # The new section goes before the first one, after the title and its paragraphs; its
  # link before the first link (newest first), or at the end.
  awk -v new="$new" -v ref="$ref" '
    !done && /^## / { print new; print ""; done = 1 }
    !linked && /^\[[^]]+\]: / { print ref; linked = 1 }
    1
    END {
      if (!done) { print ""; print new }
      if (!linked) { print ""; print ref }
    }' "$file" >"$tmp"
  cat "$tmp" >"$file"
  rm -f "$tmp"
  echo "CHANGELOG.md: $version added."
}

notes() {
  local version=${1:?usage: changelog.sh notes <version>} out
  out=$(awk -v head="## [$version] " '
    index($0, head) == 1 { on = 1; next }
    on && /^## / { exit }
    on && /^\[[^]]+\]: / { exit }
    on' "$file")
  if [ -z "$out" ]; then
    echo "CHANGELOG.md has no section $version." >&2
    return 1
  fi
  # Without the blank lines around it.
  sed -e '/./,$!d' <<<"$out" | sed -e ':a' -e '/^\n*$/{$d;N;ba' -e '}'
}

case "${1:-}" in
  section) section "${2:-}" ;;
  write) write "${2:-}" ;;
  notes) notes "${2:-}" ;;
  *) sed -n '2,/^set -euo/p' "${BASH_SOURCE[0]}" | grep '^#' >&2; exit 2 ;;
esac
