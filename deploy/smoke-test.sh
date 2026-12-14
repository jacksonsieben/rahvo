#!/usr/bin/env bash
# Starts the image (the Dockerfile's last stage) next to a throwaway Postgres and checks
# that it answers as Rahvo does: the health check, the app's page and a JSON error.
# The Release workflow runs it before it pushes a release's image (docs/releases.md).
#
#   deploy/smoke-test.sh <image>      e.g. deploy/smoke-test.sh rahvo:release
#
# Needs docker and curl. Listens on 127.0.0.1:${SMOKE_PORT:-18080}; removes what it
# started, whatever happens.
set -euo pipefail

image=${1:?usage: deploy/smoke-test.sh <image>}
port=${SMOKE_PORT:-18080}
name=rahvo-smoke-$$
password=$(od -An -N16 -tx1 /dev/urandom | tr -d ' \n')
work=$(mktemp -d "${TMPDIR:-/tmp}/rahvo-smoke.XXXXXX")

cleanup() {
  local code=$?
  if [ "$code" != 0 ]; then
    echo "--- $name logs"
    docker logs "$name" 2>&1 | tail -n 100 || true
  fi
  docker rm -f "$name" "$name-db" >/dev/null 2>&1 || true
  docker network rm "$name" >/dev/null 2>&1 || true
  rm -rf "${work:?}"
  exit "$code"
}
trap cleanup EXIT

docker network create "$name" >/dev/null
docker run -d --name "$name-db" --network "$name" \
  -e POSTGRES_USER=rahvo -e POSTGRES_PASSWORD="$password" -e POSTGRES_DB=rahvo \
  postgres:18-alpine >/dev/null
for _ in $(seq 1 60); do
  docker exec "$name-db" pg_isready -U rahvo -d rahvo -h 127.0.0.1 >/dev/null 2>&1 && break
  sleep 1
done
docker exec "$name-db" pg_isready -U rahvo -d rahvo -h 127.0.0.1 >/dev/null

docker run -d --name "$name" --network "$name" -p "127.0.0.1:$port:8080" \
  -e DATABASE_URL="postgres://rahvo:$password@$name-db:5432/rahvo" \
  "$image" >/dev/null

base=http://127.0.0.1:$port
for _ in $(seq 1 60); do
  curl -fsS "$base/health" -o "$work/health.json" 2>/dev/null && break
  if [ "$(docker inspect -f '{{.State.Running}}' "$name")" != true ]; then
    echo "The container stopped." >&2
    exit 1
  fi
  sleep 1
done

check() {
  if eval "$2"; then echo "ok - $1"; else echo "not ok - $1" >&2; exit 1; fi
}

check "GET /health answers ok" "grep -q '\"status\":\"ok\"' '$work/health.json'"
curl -fsS -H 'Accept: text/html' "$base/" -o "$work/index.html"
check "GET / is the app" "grep -q '<title>Rahvo</title>' '$work/index.html' && grep -q '<div id=\"app\">' '$work/index.html'"
code=$(curl -s -o "$work/error.json" -w '%{http_code}' "$base/api/nope")
check "an unknown API route is a JSON 404" "[ '$code' = 404 ] && grep -q '\"code\":\"not_found\"' '$work/error.json'"
check "the container runs as a non-root user" "[ \"\$(docker exec '$name' id -u)\" != 0 ]"
echo "The image $image works."
