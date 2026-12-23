# AGENTS.md

How to work on Rahvo. Read [VISION](docs/VISION.md), [ROADMAP](docs/ROADMAP.md),
the [ADRs](docs/adr/) and the [specs](docs/spec/) before changing behaviour; when
they disagree with the code, the docs win until they are changed.

## Layout

| Path | What |
|---|---|
| `crates/domain` | `rahvo-domain`: the domain rules. Pure: no database, network, file, clock or async runtime, so the Tauri app can use it too (ADR 0001). CI fails if it gains an I/O dependency |
| `crates/api` | `rahvo-api`: the axum JSON API |
| `crates/api-types` | `api-types`: the API's request and response types, exported to TypeScript in `app/src/lib/api/generated/` |
| `app/` | The Svelte 5 app and its Tauri 2 shell (`app/src-tauri`, a workspace of its own); see `app/README.md` |
| `migrations/` | Postgres migrations (sqlx), embedded in the API and applied when it starts |
| `compose.yml`, `compose.banks.yml`, `Dockerfile`, `.env.example` | Running and self-hosting |
| `docs/` | Vision, roadmap, ADRs, specs, [releases](docs/releases.md), and `docs/design/<feature>/` mockups |
| `.github/scripts/` | `version.sh` and `changelog.sh`, which the weekly Release PR uses ([releases](docs/releases.md)) |

## The design gate

An issue labelled `needs-design` gets **only** a pull request with mockups in
`docs/design/<feature>/` (HTML pages that open in a browser, with the states and
the open questions). No implementation code in that PR.

Implementation of that feature starts only once the issue carries
`design-approved`. **Only the operator adds that label**; an agent never adds,
removes or works around it. If an issue looks like it needs a design and has
neither label, ask.

## Public repository

The repository is public. Never put any of these in an issue, PR, commit,
comment, code, test fixture or log you paste:

- IP addresses, machine hostnames, tailnet names, internal infrastructure domains
- e-mail addresses, SSH users, account names on other services
- secrets of any kind: passwords, tokens, API keys, real `.env` values

Use placeholders: `<host>`, `<domain>`, `<password>`. The public domain
`rahvo.app` may appear. Test data is invented, never copied from a real bank
account. `.env` is git-ignored; only `.env.example`, with empty secrets, is
committed.

## Rules of the code

- **Every row belongs to a user** (VISION principle 8). Every table after `users`
  has `user_id uuid NOT NULL REFERENCES users (id)`, and every query filters on
  it. `crates/api/tests/db.rs` fails when a table lacks it. The two exceptions
  hold nobody's data: `data_key`, the server's own encryption key, and
  `reference_rates`, the exchange rates the European Central Bank publishes.
- **What opens a bank connection is encrypted** (session ids and account `uid`s):
  through `vault.rs`, in a `bytea` column named `…_sealed` listed in
  `SEALED_COLUMNS`. No API response or log has one.
- **Migrations are append-only.** Never edit a merged migration; add a new one
  named `NNNN_what.sql` with the next number.
- **Errors are JSON**, always `{"error": {"code", "message"}}` through
  `rahvo_api::ApiError`. `code` is stable snake_case; internal details are logged,
  never sent.
- **The record layer is insert-only** and totals are derived, never stored
  ([spec 01](docs/spec/01-domain.md)).
- Money is an integer in minor units (`amount_minor`), never a float.
- **API bodies are typed in `api-types`**, never ad hoc in a handler, so the app's
  TypeScript matches. After changing one, run `cargo test -p api-types` and commit
  the regenerated `app/src/lib/api/generated/`.
- Domain rules go in `rahvo-domain` with unit tests; the API only does I/O around
  them.
- **Pull requests don't change the version nor `CHANGELOG.md`**: the weekly
  Release PR does ([releases](docs/releases.md)). The PR's title is its
  changelog line, so write it for someone who uses Rahvo.
- Use `sqlx::query` / `query_as` with binds, not the compile-time `query!`
  macros, so building needs no database.

## Commands

The tests in `crates/api/tests/db.rs` need Postgres through `DATABASE_URL`, with a
role that may create databases (each test gets its own). A throwaway one:

```sh
docker run -d --rm --name rahvo-test-pg -e POSTGRES_PASSWORD=rahvo \
  -p 127.0.0.1:5432:5432 postgres:18-alpine
export DATABASE_URL=postgres://postgres:rahvo@127.0.0.1:5432/postgres
```

| What | Command |
|---|---|
| Format | `cargo fmt --all` (CI: `cargo fmt --all --check`) |
| Lint | `cargo clippy --workspace --all-targets -- -D warnings` |
| All tests | `cargo test --workspace` (needs `DATABASE_URL`) |
| Tests without a database | `cargo test -p rahvo-domain` and `cargo test -p rahvo-api --lib --test http` |
| Build | `cargo build --release -p rahvo-api` |
| App | `cd app && npm ci && npm run lint && npm run check && npm test` |
| Run everything | `docker compose up -d --build` |
| Release scripts | `.github/scripts/release.test.sh` |

CI (`.github/workflows/ci.yml`) runs format, lint and every test against a
Postgres service, checks that `rahvo-domain` has no I/O dependency, and builds
the compose stack and calls `/health`.
