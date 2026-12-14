#!/usr/bin/env bash
# Tests of the release scripts (docs/releases.md): version.sh and changelog.sh, on a
# small repository made of copies of this one's version files. Needs git and jq
# (nothing is downloaded, GitHub isn't called).
#
#   .github/scripts/release.test.sh
set -euo pipefail

here=$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)
src=$(cd "$here/../.." && pwd)
root=$(mktemp -d "${TMPDIR:-/tmp}/release-test.XXXXXX")
trap 'rm -rf "${root:?}"' EXIT
export ROOT=$root/repo DATE=2026-01-05 GITHUB_REPOSITORY=owner/repo
unset FROM HEAD PRS_JSON GITHUB_SERVER_URL
failures=0

git() { command git -C "$ROOT" -c user.name=fixture -c user.email=fixture@localhost -c init.defaultBranch=main -c tag.gpgSign=false -c commit.gpgSign=false "$@"; }
version() { "$here/version.sh" "$@"; }
changelog() { "$here/changelog.sh" "$@"; }

ok() { echo "ok - $1"; }
fail() {
  echo "not ok - $1"
  shift
  printf '  %s\n' "$@"
  failures=$((failures + 1))
}
# same <name> <expected> <got>
same() {
  if [ "$2" = "$3" ]; then ok "$1"; else fail "$1" "expected:" "$2" "got:" "$3"; fi
}
# fails <name> <text in the output> <command…>: the command fails and says the text.
fails() {
  local name=$1 text=$2 output code=0
  shift 2
  output=$("$@" 2>&1) || code=$?
  if [ "$code" != 0 ] && grep -qF -- "$text" <<<"$output"; then ok "$name"; else fail "$name" "exit $code, output:" "$output"; fi
}
commit() {
  local path=$1 subject=$2
  mkdir -p "$ROOT/$(dirname "$path")"
  echo "$subject" >>"$ROOT/$path"
  git add -A
  git commit -q -m "$subject"
}

# This repository's version files, as they are.
files=(crates/api/Cargo.toml crates/domain/Cargo.toml crates/api-types/Cargo.toml
  app/package.json app/package-lock.json app/src-tauri/Cargo.toml app/src-tauri/tauri.conf.json
  Cargo.lock app/src-tauri/Cargo.lock)
for f in "${files[@]}"; do
  mkdir -p "$ROOT/$(dirname "$f")"
  cp "$src/$f" "$ROOT/$f"
done
current=$(version get)
git init -q
git add -A
git commit -q -m "Start"

# --- version.sh ---

if [[ $current =~ ^[0-9]+\.[0-9]+\.[0-9]+ ]]; then ok "this repository's files agree on a version ($current)"; else fail "a version" "$current"; fi

same "describe: no tag shows nothing" "" "$(version describe)"
same "next: with no tag, the code's version" "$current" "$(version next 2>/dev/null)"

version set 0.4.1 >/dev/null
same "set writes every file" "0.4.1" "$(version get)"
# Twelve places: four Cargo.toml, package.json, package-lock.json twice,
# tauri.conf.json, four in the locks.
same "set changes the twelve version lines, nothing else" "12 12" \
  "$(git diff --numstat | awk '{ a += $1; d += $2 } END { print a, d }')"
same "the lock files keep the other packages' versions" \
  "$(grep -c '^version = ' "$src/Cargo.lock")" "$(grep -c '^version = ' "$ROOT/Cargo.lock")"
same "package-lock.json stays JSON, both versions set" "0.4.1 0.4.1" \
  "$(jq -r '"\(.version) \(.packages[""].version)"' "$ROOT/app/package-lock.json")"
same "tauri.conf.json stays JSON" "0.4.1" "$(jq -r .version "$ROOT/app/src-tauri/tauri.conf.json")"
git commit -q -am "0.4.1"
git tag v0.4.1

same "describe: on the tag" "v0.4.1" "$(version describe)"

if version check v0.4.1 >/dev/null; then ok "check: the tag matches"; else fail "check: the tag matches" "$(version check v0.4.1 2>&1)"; fi
fails "check: a tag that isn't the version fails" "the code's version is 0.4.1" version check v0.4.2
fails "set refuses what isn't a version" "Not a version" version set 1.2
sed -i 's/"version": "0.4.1"/"version": "0.4.0"/' "$ROOT/app/package.json"
fails "check: app/package.json that differs fails, naming it" "app/package.json: 0.4.0" version check
git checkout -q -- .

same "next: nothing since the tag" "" "$(version next 2>/dev/null)"
commit docs/notes.md "Docs: a note (#10)"
same "describe: after the tag, +N" "v0.4.1+1" "$(version describe)"
same "next: a docs change is a patch" "0.4.2" "$(version next 2>/dev/null)"
same "next: minor when asked" "0.5.0" "$(version next minor 2>/dev/null)"
same "next: major when asked" "1.0.0" "$(version next major 2>/dev/null)"
commit migrations/0099_x.sql "API: a table (#11)"
same "next: a migration is a minor" "0.5.0" "$(version next 2>/dev/null)"
same "next: patch when asked, even with a migration" "0.4.2" "$(version next patch 2>/dev/null)"
git tag v0.5.0
commit crates/api-types/src/lib.rs "API: a new field (#12)"
same "next: an API type change is a minor" "0.6.0" "$(version next 2>/dev/null)"
commit docs/spec/x.md "Docs: the API's spec (#13)"
same "next: still minor with other changes after it" "0.6.0" "$(version next 2>/dev/null)"

# --- changelog.sh ---

git tag -d v0.5.0 >/dev/null
commit app/a "Month: the cascade (#20) (#21)"
commit app/b "Design: the release screen (#22) (#23)"
commit app/c "Import: the parser keeps the memo (#24) (#25)"
commit .github/x "CI: cache the browsers (#26)"
commit Cargo.lock "Bump serde from 1.0.1 to 1.0.2 (#27)"
commit CHANGELOG.md "Release v0.4.2 (#28)"
commit app/d "A direct commit, without a PR"
commit app/e "Merge pull request #29 from someone/branch"
commit app/f "Auth: sessions expire (#30)"
cat >"$root/prs.json" <<'JSON'
{"data": {"repository": {
  "pr10": {"number": 10, "title": "Docs: a note", "headRefName": "a", "author": {"login": "op"}, "labels": {"nodes": []}, "closingIssuesReferences": {"nodes": []}},
  "pr11": {"number": 11, "title": "API: a table", "headRefName": "b", "author": {"login": "op"}, "labels": {"nodes": []}, "closingIssuesReferences": {"nodes": []}},
  "pr21": {"number": 21, "title": "Month: the cascade (#20)", "headRefName": "c", "author": {"login": "op"}, "labels": {"nodes": []}, "closingIssuesReferences": {"nodes": [{"labels": {"nodes": [{"name": "enhancement"}]}}]}},
  "pr25": {"number": 25, "title": "Import: the parser keeps the memo (#24)", "headRefName": "d", "author": {"login": "op"}, "labels": {"nodes": []}, "closingIssuesReferences": {"nodes": [{"labels": {"nodes": [{"name": "bug"}, {"name": "p1"}]}}]}},
  "pr27": {"number": 27, "title": "Bump serde from 1.0.1 to 1.0.2", "headRefName": "dependabot/cargo/serde", "author": {"login": "dependabot"}, "labels": {"nodes": [{"name": "dependencies"}]}, "closingIssuesReferences": {"nodes": []}},
  "pr28": {"number": 28, "title": "Release v0.4.2", "headRefName": "release/next", "author": {"login": "rahvo-release"}, "labels": {"nodes": []}, "closingIssuesReferences": {"nodes": []}},
  "pr29": {"number": 29, "title": "Accounts: rename", "headRefName": "e", "author": {"login": "op"}, "labels": {"nodes": [{"name": "bug"}]}, "closingIssuesReferences": {"nodes": []}},
  "pr30": {"number": 30, "title": "Auth: sessions expire", "headRefName": "f", "author": {"login": "op"}, "labels": {"nodes": [{"name": "security"}, {"name": "bug"}]}, "closingIssuesReferences": {"nodes": []}}
}}}
JSON
export PRS_JSON=$root/prs.json
expected='## [0.5.0] - 2026-01-05

### Added

- Month: the cascade (#20) (#21)

### Changed

- API: a table (#11)
- API: a new field (#12)
- A direct commit, without a PR

### Fixed

- Import: the parser keeps the memo (#24) (#25)
- Accounts: rename (#29)

### Security

- Auth: sessions expire (#30)

### Design

- Design: the release screen (#22) (#23)

### Docs

- Docs: a note (#10)
- Docs: the API'"'"'s spec (#13)

### CI and releases

- CI: cache the browsers (#26)

### Dependencies

- Bump serde from 1.0.1 to 1.0.2 (#27)'
same "section: every PR since the tag, by type, release PRs left out" "$expected" "$(changelog section 0.5.0)"

rm -f "$ROOT/CHANGELOG.md"
changelog write 0.5.0 >/dev/null
same "write: a new CHANGELOG.md starts with its title" "# Changelog" "$(head -1 "$ROOT/CHANGELOG.md")"
if grep -qF 'keepachangelog.com' "$ROOT/CHANGELOG.md" && grep -qF 'semver.org' "$ROOT/CHANGELOG.md"; then
  ok "write: a new CHANGELOG.md names Keep a Changelog and SemVer"
else
  fail "write: Keep a Changelog and SemVer" "$(cat "$ROOT/CHANGELOG.md")"
fi
same "write: the link compares with the last tag" \
  "[0.5.0]: https://github.com/owner/repo/compare/v0.4.1...v0.5.0" "$(tail -1 "$ROOT/CHANGELOG.md")"
same "notes: the section written, without its heading" "$(sed 1,2d <<<"$expected")" "$(changelog notes 0.5.0)"
git add -A
git commit -q -m "Release v0.5.0 (#31)"
git tag v0.5.0
commit app/g "Month: one more (#32)"
changelog write 0.5.1 >/dev/null
same "write: the newest section comes first" "## [0.5.1] - 2026-01-05 ## [0.5.0] - 2026-01-05" \
  "$(grep '^## ' "$ROOT/CHANGELOG.md" | tr '\n' ' ' | sed 's/ $//')"
same "write: the newest link comes first, at the bottom" \
  "[0.5.1]: https://github.com/owner/repo/compare/v0.5.0...v0.5.1 [0.5.0]: https://github.com/owner/repo/compare/v0.4.1...v0.5.0" \
  "$(grep '^\[' "$ROOT/CHANGELOG.md" | tr '\n' ' ' | sed 's/ $//')"
same "notes: the newest section stops before the next" "### Changed

- Month: one more (#32)" "$(changelog notes 0.5.1)"
same "notes: the last section stops before the links" "$(sed 1,2d <<<"$expected")" "$(changelog notes 0.5.0)"
fails "write: a version already there fails" "already has 0.5.1" changelog write 0.5.1
fails "notes: a version not there fails" "no section 0.9.0" changelog notes 0.9.0
same "section: nothing since the tag says so" $'## [0.5.2] - 2026-01-05\n\nNo changes.' \
  "$(HEAD=v0.5.0 FROM=v0.5.0 changelog section 0.5.2)"

# The very first release: no tag, so the link is the tag's page.
rm -f "$ROOT/CHANGELOG.md"
git tag -d v0.4.1 v0.5.0 >/dev/null
changelog write 0.1.0 >/dev/null
same "write: with no tag yet, the link is the release's tag" \
  "[0.1.0]: https://github.com/owner/repo/releases/tag/v0.1.0" "$(tail -1 "$ROOT/CHANGELOG.md")"

if [ "$failures" -gt 0 ]; then
  echo "$failures failed."
  exit 1
fi
echo "Every release script test passed."
