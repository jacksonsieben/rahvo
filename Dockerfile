# Rahvo in one image: the API, which also serves the compiled app, on port 8080.
#
#   docker build -t rahvo .                              # the image (last stage)
#   docker build --target preview -t rahvo:preview .     # Postgres + fake data inside
#
# Published by CI as ghcr.io/jacksonsieben/rahvo (.github/workflows/image.yml),
# built for linux/amd64 there and never on the server.
#
# Configuration comes from the environment (.env.example); DATABASE_URL can also
# come from a file, DATABASE_URL_FILE (Docker secrets). Usually run through
# compose.yml, which also starts Postgres.

# 1. Dependencies, compiled from the manifests alone on stand-in sources, so a
#    change to the code doesn't compile them again.
FROM rust:1-alpine AS dependencies
# linux-headers: for aws-lc, the cryptography library, compiled here from C.
RUN apk add --no-cache musl-dev linux-headers
WORKDIR /src
COPY Cargo.* ./
COPY crates/domain/Cargo.toml crates/domain/
COPY crates/api/Cargo.toml crates/api/
COPY crates/api-types/Cargo.toml crates/api-types/
RUN mkdir -p crates/domain/src crates/api/src crates/api-types/src \
 && touch crates/domain/src/lib.rs crates/api/src/lib.rs crates/api-types/src/lib.rs \
 && echo 'fn main() {}' > crates/api/src/main.rs \
 && cargo build --release --locked -p rahvo-api \
 && cargo clean --release -p rahvo-api -p rahvo-domain -p api-types \
 && rm -r crates/domain/src crates/api/src crates/api-types/src

# 2. The API. The migrations are embedded in the binary.
FROM dependencies AS build
COPY crates crates
COPY migrations migrations
RUN cargo build --release --locked -p rahvo-api

#    And the pretend sign-in provider, bank, Trading 212, Edenred and mail server, for the
#    preview only.
FROM build AS preview-provider
RUN cargo build --release --locked -p rahvo-api \
    --example preview_provider --example preview_bank --example preview_trading212 \
    --example preview_edenred --example preview_mailbox

# 3. The app, built for the API's own origin (no VITE_API_URL). The TypeScript
#    API types are committed, so this needs no Rust.
FROM node:24-alpine AS app
WORKDIR /app
COPY app/package.json app/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY app/ ./
RUN npm run build

# 4. preview: Postgres, the API and the app in one container, filled with fake
#    data, for the per-PR previews. Nothing in it is private: Postgres listens on
#    127.0.0.1 inside the container only and trusts it. Never for real data.
FROM postgres:18-alpine AS preview
COPY --from=build /src/target/release/rahvo-api /usr/local/bin/rahvo-api
COPY --from=app /app/dist /usr/share/rahvo/web
COPY --from=preview-provider /src/target/release/examples/preview_provider /usr/local/bin/preview-provider
COPY deploy/preview/provider.html /usr/share/rahvo/web/preview-provider.html
COPY --from=preview-provider /src/target/release/examples/preview_bank /usr/local/bin/preview-bank
COPY --from=preview-provider /src/target/release/examples/preview_trading212 /usr/local/bin/preview-trading212
COPY --from=preview-provider /src/target/release/examples/preview_edenred /usr/local/bin/preview-edenred
COPY deploy/preview/bank.html /usr/share/rahvo/web/preview-bank.html
COPY --from=preview-provider /src/target/release/examples/preview_mailbox /usr/local/bin/preview-mailbox
# The pretend mail server writes what it took here, as /preview-mailbox/.
RUN install -d -o postgres -g postgres /usr/share/rahvo/web/preview-mailbox
COPY deploy/preview/entrypoint.sh /usr/local/bin/rahvo-preview
COPY deploy/preview/seed.sql /usr/share/rahvo/seed.sql
ENV POSTGRES_USER=rahvo \
    POSTGRES_DB=rahvo \
    POSTGRES_HOST_AUTH_METHOD=trust \
    DATABASE_URL=postgres://rahvo@127.0.0.1:5432/rahvo \
    RAHVO_LISTEN=0.0.0.0:8080 \
    RAHVO_WEB_DIR=/usr/share/rahvo/web \
    RUST_LOG=info
USER postgres
EXPOSE 8080
HEALTHCHECK --interval=10s --timeout=3s --start-period=30s --retries=3 \
  CMD wget -q -O /dev/null http://127.0.0.1:8080/health || exit 1
ENTRYPOINT ["/usr/local/bin/rahvo-preview"]

# 5. The image: Alpine for busybox wget (the health check), a non-root user.
#    pg_dump (the major version of compose.yml's Postgres) for rahvo-backup, the
#    encrypted backup that a scheduler runs in the container (README, "Back up").
#    The backup folder belongs to rahvo, so a new volume mounted there does too.
FROM alpine:3.23 AS runtime
RUN apk add --no-cache ca-certificates postgresql18-client \
 && addgroup -S -g 10001 rahvo \
 && adduser -S -D -H -u 10001 -G rahvo -s /sbin/nologin rahvo \
 && install -d -m 700 -o rahvo -g rahvo /var/lib/rahvo /var/lib/rahvo/backups
COPY --from=build /src/target/release/rahvo-api /usr/local/bin/rahvo-api
COPY --chmod=755 deploy/rahvo-backup.sh /usr/local/bin/rahvo-backup
COPY --from=app /app/dist /usr/share/rahvo/web
USER rahvo:rahvo
ENV RAHVO_LISTEN=0.0.0.0:8080 \
    RAHVO_WEB_DIR=/usr/share/rahvo/web
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=3s --start-period=10s --retries=3 \
  CMD wget -q -O /dev/null http://127.0.0.1:8080/health || exit 1
ENTRYPOINT ["/usr/local/bin/rahvo-api"]
