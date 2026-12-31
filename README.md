# Rahvo

Self-hosted personal finance built around **traceability**: for every euro,
where it came from, where it went, when, and what for.

It runs at **<https://rahvo.app>**, where creating an account is closed for now.
To use Rahvo yourself, [run your own](#run-it).

![The month: what is free to spend now, and the cascade from the income down to it](docs/screenshots/month.png)

![Analytics: what was spent by category, compared with the usual, and month by month](docs/screenshots/analytics.png)

The data in the screenshots is invented.

## What works today

- **Banks**: connect accounts through Enable Banking; transactions and balances
  arrive on their own several times a day. You can also write them by hand.
- **Transfers**: money moved between your own accounts is matched, and doesn't
  count as spent or earned. When Rahvo isn't sure, it asks, and can make a rule
  from your answer.
- **The month**: it starts when your salary arrives. Income, minus what is fixed,
  saved and expected, shows what is free now; the result carries into the next
  month.
- **Categories**: your own, set by hand, by rules or from suggestions.
- **Analytics**: where the money went, what is changing, and where the month will
  land.
- **Credit cards**: statements and their payment, what you still owe, and
  purchases in instalments.
- **Investments**: what your Trading 212 account holds, what it is worth, and its
  dividends.
- **Accounts**: sign in with email and password, Google, GitHub or your own
  OpenID Connect provider.
- **The app**: in the browser, on a phone or a computer, in English and
  Portuguese (Brazil).

## Run it

Needs Docker with compose.

```sh
cp .env.example .env
# edit .env: set POSTGRES_PASSWORD to a long random value (openssl rand -hex 24)
docker compose up -d --build
curl http://127.0.0.1:8080/health
# {"status":"ok"}
```

The API applies its database migrations when it starts. Data lives in the
`postgres` Docker volume. The API is published on `127.0.0.1:8080` only (change
`RAHVO_PORT` in `.env`); to reach it from other devices, put a reverse proxy with
TLS in front of it.

Stop with `docker compose down` (add `-v` to also delete the data).

The API also serves the app: open `http://127.0.0.1:8080/` in a browser.

## Image

One image, `ghcr.io/jacksonsieben/rahvo`, carries the API and the compiled app
on port 8080, with a container health check on `GET /health`. CI builds it for
linux/amd64; it is never built on the server. The package is public:

| Tag | |
|---|---|
| `<version>`, e.g. `0.2.3` | A release ([docs/releases.md](docs/releases.md)) |
| `<major>.<minor>`, e.g. `0.2` | The newest `0.2.x` |
| `latest` | The newest release |
| `main`, `sha-<commit>` | Built from `main`, not released |

| Variable | |
|---|---|
| `DATABASE_URL` or `DATABASE_URL_FILE` | Required. The `_FILE` form names a file holding the URL (Docker secrets, e.g. `/run/secrets/database_url`). Set one, not both |
| `RAHVO_LISTEN` | Default `0.0.0.0:8080` |
| `RAHVO_WEB_DIR` | The app the API serves; set by the image |
| `RAHVO_SIGN_UP` | `closed` (default) or `open`: whether people may create their own account. Open needs [email](#email) |
| `RAHVO_SMTP_HOST`, `RAHVO_SMTP_FROM` | [Email](#email): the SMTP server, and the sender, e.g. `Rahvo <no-reply@<domain>>` |
| `RAHVO_SMTP_PORT`, `RAHVO_SMTP_SECURITY` | Default `587` and `starttls`; `tls` for port 465 (its default there); `none` only to a server on the same machine |
| `RAHVO_SMTP_USERNAME`, `RAHVO_SMTP_PASSWORD` | The SMTP login, both or neither |
| `RAHVO_SMTP_REPLY_TO` | Optional: where a reply to Rahvo's email goes |
| `RAHVO_GOOGLE_CLIENT_ID`, `RAHVO_GOOGLE_CLIENT_SECRET` | [Sign in with Google](#sign-in-with-a-provider) |
| `RAHVO_GITHUB_CLIENT_ID`, `RAHVO_GITHUB_CLIENT_SECRET` | Sign in with GitHub |
| `RAHVO_OIDC_ISSUER`, `RAHVO_OIDC_CLIENT_ID`, `RAHVO_OIDC_CLIENT_SECRET`, `RAHVO_OIDC_NAME` | Sign in with any OpenID Connect provider; the name is for the button |
| `RAHVO_ENABLEBANKING_APP_ID`, `RAHVO_ENABLEBANKING_KEY_FILE`, `RAHVO_SECRET_KEY_FILE` | [Connect banks](#connect-banks): all three. `RAHVO_SECRET_KEY_FILE` alone: [Connect Trading 212](#connect-trading-212) |
| `RAHVO_EDENRED_ENABLED` | `true` turns on connecting Edenred meal cards ([spec 10](docs/spec/10-edenred.md)). They sync four times a day, never from 01:00 to 06:59 in Lisbon, when Edenred is in maintenance. Off by default: it signs in as Edenred's own app does, through an API Edenred doesn't offer. It needs `RAHVO_SECRET_KEY_FILE` too |
| `RAHVO_PUBLIC_URL` | The address people open Rahvo at. Only needed when the reverse proxy doesn't pass on `Host` and `X-Forwarded-Proto` |
| `RUST_LOG` | Default `info` |

The client secrets and `RAHVO_SMTP_PASSWORD` also have a `_FILE` form.

```sh
docker run -d -p 127.0.0.1:8080:8080 \
  -v ./database_url:/run/secrets/database_url:ro \
  -e DATABASE_URL_FILE=/run/secrets/database_url \
  ghcr.io/jacksonsieben/rahvo:latest
```

### Exchange rates

While somebody has accounts in more than one currency, the server fetches the
European Central Bank's public reference rates (`www.ecb.europa.eu`) at most
every six hours, to recognise a transfer between them. Nothing about anybody is
sent. Without them everything else works.

### Email

Rahvo sends one kind of email: a 6-digit code that confirms an account's address,
in English or Portuguese (Brazil), whichever the person uses. It sends it through
your SMTP server or provider (`RAHVO_SMTP_*` above), from an address on your own
domain. Use a sender your provider has verified, with SPF, DKIM and DMARC set
in your DNS as it says, or the codes land in spam.

With email, every account confirms its address before it uses Rahvo: the API
answers `email_unconfirmed` to everything but the confirmation until then. That
includes accounts made before the server had email, the next time they open
Rahvo. Without email, sign-up stays closed whatever `RAHVO_SIGN_UP` says, and
the accounts the admin adds use Rahvo as before. The log says at start which it
is, and whether the SMTP server answered.

### Sign in with a provider

Besides email and password, people can sign in with Google, GitHub or an OpenID
Connect provider such as your own Authentik, Keycloak or Pocket ID. Register
Rahvo there with this redirect address, then set the client id and secret:

```
https://<domain>/api/oauth/google/callback
https://<domain>/api/oauth/github/callback
https://<domain>/api/oauth/oidc/callback
```

A provider opens an account that exists already, found by the email that the
provider has confirmed. It never creates one, also with sign-up open. An account
that someone made through sign-up opens once its email is confirmed with the
code Rahvo sent to it; until then a provider leaves it out. Signing in with a
provider that confirms the account's email also confirms it for Rahvo. An OpenID
Connect provider must send `email_verified: true` and have a certificate of a
public authority. The Android and desktop apps don't offer
providers yet.

### Connect banks

Rahvo reads bank accounts through [Enable Banking](https://enablebanking.com),
as an application of your own. Without one, Rahvo works in **restricted mode**:
no bank can be connected, the app says why, and everything else works. With
one, you connect a bank from the app, under **Accounts**.

1. Register an application in Enable Banking's control panel, with the redirect
   address `https://<domain>/api/connections/callback`, and download its private
   key.
2. Next to `compose.yml`, save that key and a new master key:

   ```sh
   mkdir -p secrets && chmod 700 secrets
   mv <downloaded key>.pem secrets/enablebanking.pem
   openssl rand -base64 32 > secrets/master.key
   chmod 644 secrets/enablebanking.pem secrets/master.key
   ```

   The container runs as its own user, so it must be able to read both files;
   the closed folder keeps other users of the server out.
3. In `.env`, set `RAHVO_ENABLEBANKING_APP_ID` to the application's id and
   uncomment `COMPOSE_FILE`.
4. `docker compose up -d`. The log says whether Enable Banking knows the
   application.

**Without a contract with Enable Banking**, a production application only reaches
accounts that you linked to it yourself: in the control panel, open the
application and link each bank account there first. Then connect the same bank in
Rahvo. An account you didn't link is refused, and so is anybody else's.

The private key and the master key are only read from files, kept in memory, and
never stored in the database, logged or sent to the app.

**The master key** encrypts the key in the database that encrypts what opens your
bank connections and your Trading 212 keys. Keep a copy of both files away from the server and away from
the backups of the database.

```sh
# A new master key
openssl rand -base64 32 > secrets/master.new.key
chmod 644 secrets/master.new.key
docker compose stop api
docker compose run --rm -v ./secrets/master.new.key:/run/secrets/new:ro \
  api rotate-master-key /run/secrets/new
mv secrets/master.new.key secrets/master.key
docker compose up -d

# Encrypt every bank connection again with a new key
docker compose run --rm api rotate-data-key

# The master key is lost: make a new one, then
docker compose run --rm api forget-data-key
docker compose up -d
```

After `forget-data-key` every bank has to be connected again, and every
Trading 212 account needs its key again. No account or transaction is lost.

### Connect Trading 212

A Trading 212 account (Invest or Stocks ISA) connects with an API key that you
make in the Trading 212 app and paste into Rahvo, under **Accounts**. Rahvo only
reads: leave the permission to execute orders off. The key is encrypted in the
database and never shown again.

The server needs only the [master key](#connect-banks) for this, not Enable
Banking. If you don't connect banks:

1. Next to `compose.yml`, make the master key:

   ```sh
   mkdir -p secrets && chmod 700 secrets
   openssl rand -base64 32 > secrets/master.key
   chmod 644 secrets/master.key
   ```

2. In `.env`, set `COMPOSE_FILE=compose.yml:compose.trading212.yml`.
3. `docker compose up -d`.

With `compose.banks.yml` the server has the master key already: there is nothing
to add.

### Back up

Backups are encrypted to a key pair that you make **away from the server**: the
server only has the public key, so whoever takes the server can't read them. The
encryption is hybrid (X-Wing: X25519 with ML-KEM-768), so a backup copied today
stays closed to a future quantum computer.

```sh
# On your own computer, once. Keep rahvo-backup.key safe: without it no backup opens.
(umask 077; docker run --rm ghcr.io/jacksonsieben/rahvo:latest backup-keygen > rahvo-backup.key)
grep -o 'rahvo-backup-public-1:.*' rahvo-backup.key > rahvo-backup.pub

# On the server, with rahvo-backup.pub next to compose.yml. Run it in bash:
# pipefail makes it fail when the dump does.
set -o pipefail
docker compose exec -T postgres pg_dump -U rahvo -Fc rahvo \
  | docker compose run --rm --no-deps -T -v ./rahvo-backup.pub:/backup.pub:ro \
      api backup-encrypt /backup.pub > rahvo.backup
```

To restore, decrypt on your own computer. Use the result only if the command ends
without an error: a backup that was changed or cut short fails at that point.

```sh
docker run --rm -i --user "$(id -u)" -v ./rahvo-backup.key:/backup.key:ro \
  ghcr.io/jacksonsieben/rahvo:latest backup-decrypt /backup.key \
  < rahvo.backup > rahvo.dump

# On the new server, before its first start
docker compose up -d --wait postgres
docker compose exec -T postgres pg_restore -U rahvo -d rahvo < rahvo.dump
docker compose up -d
```

Then delete `rahvo.dump`: it is not encrypted. The backup doesn't have
`secrets/` or `.env`.

**On a schedule**, the image has `rahvo-backup`, the same backup made inside the
API's container, for a scheduler that runs commands there (Coolify's scheduled
tasks, or cron with `docker compose exec -T api rahvo-backup`). It writes
`rahvo-<UTC time>.backup` and keeps the newest few; copy that folder off the
server (a volume backup to S3, rsync).

| Variable | |
|---|---|
| `RAHVO_BACKUP_PUBLIC_KEY` | the `rahvo-backup-public-1:…` line, or a file that has it (required) |
| `RAHVO_BACKUP_DIR` | where the backups go (`/var/lib/rahvo/backups`; mount a volume there) |
| `RAHVO_BACKUP_KEEP` | how many to keep (`2`) |

How the production instance runs, and what its operator does by hand, is in
[docs/production.md](docs/production.md).

### Post-quantum TLS

Rahvo calls Enable Banking and the sign-in providers with the hybrid key exchange
X25519MLKEM768 when they support it, and X25519 otherwise. Between your devices
and Rahvo, TLS is your reverse proxy's:

| Proxy | |
|---|---|
| Caddy | On by default since 2.10 |
| Traefik | On by default when built with Go 1.24 or later, unless `curvePreferences` is set |
| nginx | With OpenSSL 3.5 or later: `ssl_ecdh_curve X25519MLKEM768:X25519:prime256v1;` |

With OpenSSL 3.5 or later, this connects only if it works:

```sh
openssl s_client -connect <domain>:443 -groups X25519MLKEM768 </dev/null
```

### Preview

The Dockerfile's `preview` target is a whole Rahvo in one container: Postgres,
the API and the app, filled with the invented data of
[`deploy/preview/seed.sql`](deploy/preview/seed.sql). It needs no configuration
and keeps nothing: never put real data in it. CI smoke-tests it on every pull
request and publishes it as `preview-pr-<number>` (and `preview` from `main`),
for the per-PR previews. A pretend provider, "Example ID", is there to try
signing in with one, a pretend Trading 212 with the invented keys of
[`preview_trading212.rs`](crates/api/examples/preview_trading212.rs), a pretend
Edenred with the invented login of
[`preview_edenred.rs`](crates/api/examples/preview_edenred.rs), and a
pretend mail server: sign-up is open, and the email with the code is at
`/preview-mailbox/` instead of anyone's inbox.

```sh
docker build --target preview -t rahvo:preview .
docker run --rm -p 127.0.0.1:8080:8080 rahvo:preview
# http://127.0.0.1:8080/
```

## API

| Method | Path | Answer |
|---|---|---|
| `GET` | `/api/open-banking` | Signed in. `200 {"configured": false, "trading212": false, "edenred": false, …}`: whether this server can connect banks, Trading 212 and Edenred |
| `POST` | `/api/trading212/connections` | Signed in. Checks a Trading 212 key and connects its account: `201` with the connection |
| `PUT` | `/api/trading212/connections/<id>/key` | Replaces the key with another one of the same account |
| `DELETE` | `/api/trading212/connections/<id>` | Erases the key; the account and what it brought stay |
| `POST` | `/api/trading212/values` | Reads what the investments are worth, at most once a minute |
| `POST` | `/api/edenred/setup` | Signed in. Edenred e-mail and password: `200 {"setup_id", "sent_to", "expires_at"}`, and Edenred e-mails a code. With `connection_id`, that connection signs in again |
| `POST` | `/api/edenred/setup/<id>/code` | The code from that e-mail: `200` |
| `POST` | `/api/edenred/setup/<id>/pin` | The Edenred app's PIN: `201` with the connection and one account per meal card |
| `POST` | `/api/edenred/setup/<id>/resend` | Asks Edenred for a new code |
| `DELETE` | `/api/edenred/setup/<id>` | Ends the setup: `204` |
| `DELETE` | `/api/edenred/connections/<id>` | Erases the token, the PIN and the e-mail; the accounts and what they brought stay |
| `GET` | `/api/oauth/<provider>/start`, `…/callback` | `303`: pages the browser opens to sign in with a provider |
| `GET` | `/health` | `200 {"status":"ok"}` when the database is reachable, else `503` |

Every error has the same shape:

```json
{ "error": { "code": "not_found", "message": "No route for GET /nope" } }
```

## Where it is going

[VISION](docs/VISION.md) says what Rahvo is for and the principles behind it;
the [ROADMAP](docs/ROADMAP.md) has the milestones. M0 to M6 are done. Net worth
is not built yet.

## Develop

Rust (stable) and, for the database tests, a Postgres. The commands, the
project's rules and how to contribute with agents are in [AGENTS.md](AGENTS.md).

```sh
cargo test -p rahvo-domain                      # no database needed
DATABASE_URL=postgres://… cargo test --workspace # everything
```

## License

[AGPL-3.0](LICENSE).
