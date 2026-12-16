# Rahvo

Self-hosted personal finance built around **traceability**: for every euro,
where it came from, where it went, when, and what for. See
[VISION](docs/VISION.md) and the [ROADMAP](docs/ROADMAP.md).

Early days: the API skeleton (M0) is here; bank sync, the month and the app come
next.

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
| `RAHVO_SIGN_UP` | `closed` (default) or `open`: whether people may create their own account |
| `RAHVO_GOOGLE_CLIENT_ID`, `RAHVO_GOOGLE_CLIENT_SECRET` | [Sign in with Google](#sign-in-with-a-provider) |
| `RAHVO_GITHUB_CLIENT_ID`, `RAHVO_GITHUB_CLIENT_SECRET` | Sign in with GitHub |
| `RAHVO_OIDC_ISSUER`, `RAHVO_OIDC_CLIENT_ID`, `RAHVO_OIDC_CLIENT_SECRET`, `RAHVO_OIDC_NAME` | Sign in with any OpenID Connect provider; the name is for the button |
| `RAHVO_PUBLIC_URL` | The address people open Rahvo at. Only needed when the reverse proxy doesn't pass on `Host` and `X-Forwarded-Proto` |
| `RUST_LOG` | Default `info` |

The client secrets also have a `_FILE` form.

```sh
docker run -d -p 127.0.0.1:8080:8080 \
  -v ./database_url:/run/secrets/database_url:ro \
  -e DATABASE_URL_FILE=/run/secrets/database_url \
  ghcr.io/jacksonsieben/rahvo:latest
```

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
provider has confirmed. It never creates one, also with sign-up open. Accounts
that people made themselves through sign-up are left out: Rahvo doesn't check
their email. An OpenID Connect provider must send `email_verified: true` and have
a certificate of a public authority. The Android and desktop apps don't offer
providers yet.

### Preview

The Dockerfile's `preview` target is a whole Rahvo in one container: Postgres,
the API and the app, filled with the invented data of
[`deploy/preview/seed.sql`](deploy/preview/seed.sql). It needs no configuration
and keeps nothing: never put real data in it. CI smoke-tests it on every pull
request and publishes it as `preview-pr-<number>` (and `preview` from `main`),
for the per-PR previews. A pretend provider, "Example ID", is there to try
signing in with one.

```sh
docker build --target preview -t rahvo:preview .
docker run --rm -p 127.0.0.1:8080:8080 rahvo:preview
# http://127.0.0.1:8080/
```

## API

| Method | Path | Answer |
|---|---|---|
| `GET` | `/api/oauth/<provider>/start`, `…/callback` | `303`: pages the browser opens to sign in with a provider |
| `GET` | `/health` | `200 {"status":"ok"}` when the database is reachable, else `503` |

Every error has the same shape:

```json
{ "error": { "code": "not_found", "message": "No route for GET /nope" } }
```

## Develop

Rust (stable) and, for the database tests, a Postgres. The commands, the
project's rules and how to contribute with agents are in [AGENTS.md](AGENTS.md).

```sh
cargo test -p rahvo-domain                      # no database needed
DATABASE_URL=postgres://… cargo test --workspace # everything
```

## License

[AGPL-3.0](LICENSE).
