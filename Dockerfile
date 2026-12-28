# syntax=docker/dockerfile:1

FROM rust:1-bookworm AS builder
WORKDIR /app

COPY Cargo.toml Cargo.lock* ./
COPY crates/routine-core/Cargo.toml crates/routine-core/Cargo.toml
COPY crates/routine-server/Cargo.toml crates/routine-server/Cargo.toml
COPY crates/routine-desktop/Cargo.toml crates/routine-desktop/Cargo.toml

# Pre-build dependencies for caching (routine-desktop kept as stub so server image stays headless)
RUN mkdir -p crates/routine-core/src crates/routine-server/src crates/routine-desktop/src && \
    echo "pub fn _stub() {}" > crates/routine-core/src/lib.rs && \
    echo "pub fn _stub() {}" > crates/routine-server/src/lib.rs && \
    echo "fn main() {}" > crates/routine-server/src/main.rs && \
    echo "fn main() {}" > crates/routine-desktop/src/main.rs && \
    cargo build --release -p routine-server && \
    rm -rf crates/routine-core/src crates/routine-server/src

COPY crates/routine-core crates/routine-core
COPY crates/routine-server crates/routine-server

RUN touch crates/routine-core/src/lib.rs crates/routine-server/src/lib.rs crates/routine-server/src/main.rs && \
    cargo build --release -p routine-server

FROM debian:bookworm-slim AS runtime
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates sqlite3 && rm -rf /var/lib/apt/lists/*
WORKDIR /app

COPY --from=builder /app/target/release/routine-server /usr/local/bin/routine-server
RUN mkdir -p /data

ENV BIND_ADDR=0.0.0.0:8080
ENV DATABASE_URL=sqlite:///data/routine.db?mode=rwc
EXPOSE 8080

CMD ["routine-server"]
