#!/bin/sh
# The preview container (Dockerfile target `preview`): Postgres, then the API,
# which applies the migrations and serves the app, then the fake data of
# seed.sql. Next to them, a pretend OpenID Connect provider ("Example ID"), to
# try signing in with one. SIGTERM stops them all. Never for real data.
set -eu

# The postgres image's own entrypoint creates the database on the first start.
docker-entrypoint.sh postgres -c listen_addresses=127.0.0.1 &
pg=$!
api=
provider=

stop() {
  trap - TERM INT
  if [ -n "$api" ]; then kill -TERM "$api" 2>/dev/null || true; fi
  if [ -n "$provider" ]; then kill -TERM "$provider" 2>/dev/null || true; fi
  kill -TERM "$pg" 2>/dev/null || true
  wait
  exit "${1:-0}"
}
trap 'stop 0' TERM INT

# Its first start runs on a socket only; this waits for the real server.
until pg_isready -q -h 127.0.0.1 -U "$POSTGRES_USER" -d "$POSTGRES_DB"; do
  kill -0 "$pg" 2>/dev/null || { echo "rahvo-preview: Postgres stopped" >&2; exit 1; }
  sleep 1
done

preview-provider &
provider=$!

# As in crates/api/examples/preview_provider.rs; nothing here is a secret.
RAHVO_OIDC_ISSUER=http://127.0.0.1:8081 \
RAHVO_OIDC_NAME='Example ID' \
RAHVO_OIDC_CLIENT_ID=rahvo-preview \
RAHVO_OIDC_CLIENT_SECRET='rahvo preview only' \
  rahvo-api &
api=$!

until wget -q -O /dev/null http://127.0.0.1:8080/health; do
  kill -0 "$api" 2>/dev/null || { echo "rahvo-preview: the API stopped" >&2; stop 1; }
  sleep 1
done

psql -q -v ON_ERROR_STOP=1 -h 127.0.0.1 -U "$POSTGRES_USER" -d "$POSTGRES_DB" \
  -f /usr/share/rahvo/seed.sql
echo "rahvo-preview: ready, with fake data"

status=0
wait "$api" || status=$?
echo "rahvo-preview: the API exited ($status)" >&2
stop "$status"
