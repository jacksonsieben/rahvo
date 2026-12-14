#!/usr/bin/env bash
# Rahvo's version (docs/releases.md): one number, written in every file that has it.
#
#   version.sh [get]          Prints the version. Fails, naming each file, if they differ.
#   version.sh check [vX.Y.Z] Fails if the files differ or, given a tag, if it isn't v<version>.
#   version.sh set X.Y.Z      Writes X.Y.Z in every file.
#   version.sh next [auto|patch|minor|major]
#                             The version the next release gets, from the last tag `v*`
#                             and what changed since (auto, the default: minor when a
#                             migration or an API type changed, else patch). Prints
#                             nothing when main has no commit since that tag. With no
#                             tag yet, the code's version.
#   version.sh describe       The version from the last tag `v*`, as `git describe
#                             --tags` shows it but with the commits after the tag as
#                             `+N`: `v0.3.0` on the tag, `v0.3.0+11` 11 commits after
#                             it. Prints nothing when there is no tag.
#
# The files: crates/{api,domain,api-types}/Cargo.toml, app/package.json,
# app/src-tauri/Cargo.toml and tauri.conf.json, and the lock files that repeat them
# (Cargo.lock, app/src-tauri/Cargo.lock, app/package-lock.json).
# ROOT (default: this repository) is where they are; HEAD (default: HEAD) is what `next`
# looks at. Needs git and jq.
set -euo pipefail

ROOT=${ROOT:-$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)}
HEAD=${HEAD:-HEAD}
semver='^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.-]+)?$'

# The paths that make a release `0.MINOR` (docs/releases.md, "Versions"): the
# database's schema and the API's request and response types.
minor_paths=(migrations/ crates/api-types/src/)

cargo_tomls=(crates/api/Cargo.toml crates/domain/Cargo.toml crates/api-types/Cargo.toml app/src-tauri/Cargo.toml)
# "<lock file>:<package>"
cargo_locks=(Cargo.lock:rahvo-api Cargo.lock:rahvo-domain Cargo.lock:api-types app/src-tauri/Cargo.lock:rahvo-desktop)

# The version in [package] of a Cargo.toml: its first `version = "…"` line.
toml_version() { sed -n 's/^version = "\(.*\)"$/\1/p' "$ROOT/$1" | head -1; }
# The version of a package of the workspace in a Cargo.lock.
lock_version() { awk -v name="$2" '$0 == "name = \"" name "\"" { getline; gsub(/^version = "|"$/, ""); print; exit }' "$ROOT/$1"; }

# Every place, as "<where>\t<version>".
versions() {
  local f lock
  for f in "${cargo_tomls[@]}"; do
    printf '%s\t%s\n' "$f" "$(toml_version "$f")"
  done
  printf 'app/package.json\t%s\n' "$(jq -r .version "$ROOT/app/package.json")"
  printf 'app/package-lock.json\t%s\n' "$(jq -r .version "$ROOT/app/package-lock.json")"
  printf 'app/package-lock.json (packages[""])\t%s\n' "$(jq -r '.packages[""].version' "$ROOT/app/package-lock.json")"
  printf 'app/src-tauri/tauri.conf.json\t%s\n' "$(jq -r .version "$ROOT/app/src-tauri/tauri.conf.json")"
  for lock in "${cargo_locks[@]}"; do
    printf '%s (%s)\t%s\n' "${lock%%:*}" "${lock#*:}" "$(lock_version "${lock%%:*}" "${lock#*:}")"
  done
}

get() {
  local all source
  all=$(versions)
  source=$(head -1 <<<"$all" | cut -f2)
  if [ -z "$source" ] || [ "$(cut -f2 <<<"$all" | sort -u | wc -l)" != 1 ]; then
    echo "The version differs between files (they must all have the same; .github/scripts/version.sh set X.Y.Z writes it):" >&2
    sed 's/\t/: /; s/: $/: (none)/' <<<"$all" | sed 's/^/  /' >&2
    return 1
  fi
  echo "$source"
}

check() {
  local version tag=${1:-}
  version=$(get)
  if [ -n "$tag" ] && [ "$tag" != "v$version" ]; then
    echo "The tag is $tag, but the code's version is $version: tag v$version, or change the version first." >&2
    return 1
  fi
  echo "Version $version in every file${tag:+, and the tag $tag matches}."
}

# Rewrites a file through awk, keeping its mode.
rewrite() {
  local file=$ROOT/$1 tmp
  shift
  tmp=$(mktemp)
  awk "$@" "$file" >"$tmp"
  cat "$tmp" >"$file"
  rm -f "$tmp"
}

set_version() {
  local v=${1:?usage: version.sh set X.Y.Z}
  [[ $v =~ $semver ]] || { echo "Not a version (X.Y.Z): $v" >&2; return 1; }
  local f
  for f in "${cargo_tomls[@]}"; do
    rewrite "$f" -v v="$v" '!done && /^version = "/ { $0 = "version = \"" v "\""; done = 1 } 1'
  done
  # The first top-level `"version"` of package.json, tauri.conf.json and
  # package-lock.json is the package's; in the lock, the one right under `"": {` is
  # packages[""]'s.
  for f in app/package.json app/src-tauri/tauri.conf.json; do
    rewrite "$f" -v v="$v" '!done && /^  "version": "/ { sub(/"version": "[^"]*"/, "\"version\": \"" v "\""); done = 1 } 1'
  done
  rewrite app/package-lock.json -v v="$v" '
    !top && /^  "version": "/ { sub(/"version": "[^"]*"/, "\"version\": \"" v "\""); top = 1 }
    /^    "": \{$/ { root = 1 }
    root && /^      "version": "/ { sub(/"version": "[^"]*"/, "\"version\": \"" v "\""); root = 0 }
    1'
  local lock name
  for lock in "${cargo_locks[@]}"; do
    name=${lock#*:}
    rewrite "${lock%%:*}" -v v="$v" -v name="$name" '
      $0 == "name = \"" name "\"" { print; getline; $0 = "version = \"" v "\"" }
      1'
  done
  check >/dev/null
  echo "Version $v in every file."
}

git_() { git -C "$ROOT" "$@"; }

# The last tag `v*`, with the commits after it as a `+N` build part. `git describe`
# would append `-N-g<sha>`; the commit is shown apart, so it is left out.
describe() {
  local out base count
  out=$(git_ describe --tags --match 'v*' "$HEAD" 2>/dev/null) || return 0
  if [[ $out =~ ^(.+)-([0-9]+)-g[0-9a-f]+$ ]]; then
    base=${BASH_REMATCH[1]}
    count=${BASH_REMATCH[2]}
    echo "$base+$count"
  else
    echo "$out"
  fi
}

next() {
  local bump=${1:-auto} last base major minor patch changed
  last=$(git_ describe --tags --abbrev=0 --match 'v*' "$HEAD" 2>/dev/null || true)
  if [ -z "$last" ]; then
    echo "No tag v* yet: the first release is the code's version." >&2
    get
    return
  fi
  if [ "$(git_ rev-list --count "$last..$HEAD")" = 0 ]; then
    echo "Nothing since $last." >&2
    return 0
  fi
  base=${last#v}
  base=${base%%-*}
  IFS=. read -r major minor patch <<<"$base"
  if [ "$bump" = auto ]; then
    changed=$(git_ diff --name-only "$last" "$HEAD" -- "${minor_paths[@]}")
    if [ -n "$changed" ]; then
      bump=minor
      echo "Since $last, a migration or an API type changed: minor." >&2
      sed 's/^/  /' <<<"$changed" >&2
    else
      bump=patch
      echo "Since $last, no migration nor API type changed: patch." >&2
    fi
  fi
  case "$bump" in
    patch) echo "$major.$minor.$((patch + 1))" ;;
    minor) echo "$major.$((minor + 1)).0" ;;
    major) echo "$((major + 1)).0.0" ;;
    *) echo "Unknown bump: $bump (auto, patch, minor or major)" >&2; return 1 ;;
  esac
}

case "${1:-get}" in
  get) get ;;
  check) check "${2:-}" ;;
  set) set_version "${2:-}" ;;
  next) next "${2:-auto}" ;;
  describe) describe ;;
  *) sed -n '2,/^set -euo/p' "${BASH_SOURCE[0]}" | grep '^#' >&2; exit 2 ;;
esac
