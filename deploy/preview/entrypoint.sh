#!/bin/sh
# The preview container (Dockerfile target `preview`): Postgres, then the API,
# which applies the migrations and serves the app, then the fake data of
# seed.sql. Next to them, a pretend OpenID Connect provider ("Example ID"), to
# try signing in with one, a pretend Enable Banking, to try connecting a bank,
# a pretend Trading 212, to try connecting investments, a pretend Edenred, to
# try connecting a meal card, and a pretend mail
# server, which keeps what it is sent at /preview-mailbox/ to try confirming an
# email. SIGTERM stops them all. Never for real data.
set -eu

# The postgres image's own entrypoint creates the database on the first start.
docker-entrypoint.sh postgres -c listen_addresses=127.0.0.1 &
pg=$!
api=
provider=
bank=
broker=
edenred=
mailbox=

stop() {
  trap - TERM INT
  if [ -n "$api" ]; then kill -TERM "$api" 2>/dev/null || true; fi
  if [ -n "$provider" ]; then kill -TERM "$provider" 2>/dev/null || true; fi
  if [ -n "$bank" ]; then kill -TERM "$bank" 2>/dev/null || true; fi
  if [ -n "$broker" ]; then kill -TERM "$broker" 2>/dev/null || true; fi
  if [ -n "$edenred" ]; then kill -TERM "$edenred" 2>/dev/null || true; fi
  if [ -n "$mailbox" ]; then kill -TERM "$mailbox" 2>/dev/null || true; fi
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

preview-trading212 &
broker=$!

preview-edenred &
edenred=$!

preview-mailbox /usr/share/rahvo/web/preview-mailbox &
mailbox=$!

# The pretend bank writes a throwaway key and master key here, then listens.
keys=$(mktemp -d)
preview-bank "$keys" &
bank=$!
until [ -s "$keys/master.key" ]; do
  kill -0 "$bank" 2>/dev/null || { echo "rahvo-preview: the pretend bank stopped" >&2; stop 1; }
  sleep 1
done

# As in crates/api/examples/preview_provider.rs, preview_bank.rs,
# preview_trading212.rs, preview_edenred.rs and preview_mailbox.rs; nothing
# here is a secret.
# Sign-up is open, as it needs a mail server: try it, the code goes to the mailbox.
RAHVO_OIDC_ISSUER=http://127.0.0.1:8081 \
RAHVO_OIDC_NAME='Example ID' \
RAHVO_OIDC_CLIENT_ID=rahvo-preview \
RAHVO_OIDC_CLIENT_SECRET='rahvo preview only' \
RAHVO_ENABLEBANKING_URL=http://127.0.0.1:8082 \
RAHVO_ENABLEBANKING_APP_ID=00000000-0000-4000-8000-0000000000eb \
RAHVO_ENABLEBANKING_KEY_FILE="$keys/key.pem" \
RAHVO_SECRET_KEY_FILE="$keys/master.key" \
RAHVO_TRADING212_URL=http://127.0.0.1:8083 \
RAHVO_EDENRED_ENABLED=true \
RAHVO_EDENRED_URL=http://127.0.0.1:8084/edenred-customer/v2 \
RAHVO_SMTP_HOST=127.0.0.1 \
RAHVO_SMTP_PORT=2525 \
RAHVO_SMTP_SECURITY=none \
RAHVO_SMTP_FROM='Rahvo <no-reply@rahvo.app>' \
RAHVO_SIGN_UP=open \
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
