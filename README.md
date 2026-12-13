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
# {"status":"ok","version":"0.1.0"}
```

The API applies its database migrations when it starts. Data lives in the
`postgres` Docker volume. The API is published on `127.0.0.1:8080` only (change
`RAHVO_PORT` in `.env`); to reach it from other devices, put a reverse proxy with
TLS in front of it.

Stop with `docker compose down` (add `-v` to also delete the data).

## API

| Method | Path | Answer |
|---|---|---|
| `GET` | `/health` | `200 {"status":"ok","version":…}` when the database is reachable, else `503` |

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
