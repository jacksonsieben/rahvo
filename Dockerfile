# The API: a static binary on Alpine, listening on 8080.
#
#   docker build -t rahvo-api .
#
# Configuration comes from the environment (.env.example). Usually run through
# compose.yml, which also starts Postgres.

# 1. Dependencies, compiled from the manifests alone on stand-in sources, so a
#    change to the code doesn't compile them again.
FROM rust:1-alpine AS dependencies
RUN apk add --no-cache musl-dev
WORKDIR /src
COPY Cargo.* ./
COPY crates/domain/Cargo.toml crates/domain/
COPY crates/api/Cargo.toml crates/api/
COPY crates/api-types/Cargo.toml crates/api-types/
RUN mkdir -p crates/domain/src crates/api/src crates/api-types/src \
 && touch crates/domain/src/lib.rs crates/api/src/lib.rs crates/api-types/src/lib.rs \
 && echo 'fn main() {}' > crates/api/src/main.rs \
 && cargo build --release -p rahvo-api \
 && cargo clean --release -p rahvo-api -p rahvo-domain -p api-types \
 && rm -r crates/domain/src crates/api/src crates/api-types/src

# 2. The API. The migrations are embedded in the binary.
FROM dependencies AS build
COPY crates crates
COPY migrations migrations
RUN cargo build --release -p rahvo-api

# 3. The image: Alpine for busybox wget (the health check), a non-root user.
FROM alpine:3.23
RUN apk add --no-cache ca-certificates \
 && addgroup -S -g 10001 rahvo \
 && adduser -S -D -H -u 10001 -G rahvo -s /sbin/nologin rahvo
COPY --from=build /src/target/release/rahvo-api /usr/local/bin/rahvo-api
USER rahvo:rahvo
ENV RAHVO_LISTEN=0.0.0.0:8080
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=3s --start-period=10s --retries=3 \
  CMD wget -q -O /dev/null http://127.0.0.1:8080/health || exit 1
ENTRYPOINT ["/usr/local/bin/rahvo-api"]
