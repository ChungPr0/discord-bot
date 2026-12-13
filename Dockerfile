# syntax=docker/dockerfile:1

# ==============================================================================
# Stage 1: Build Release Binary
# ==============================================================================
FROM rust:1-bookworm AS builder

WORKDIR /build

# Pre-compile and cache third-party dependencies
COPY Cargo.toml Cargo.lock ./
RUN mkdir -p src \
    && echo "" > src/lib.rs \
    && echo "fn main() {}" > src/main.rs \
    && cargo build --release --locked \
    && cargo clean --release -p discord-bot \
    && rm -rf src

# Compile application source
COPY locales ./locales
COPY src ./src
RUN touch src/lib.rs src/main.rs \
    && cargo build --release --locked

# ==============================================================================
# Stage 2: Minimal Runtime Image
# ==============================================================================
FROM debian:bookworm-slim

LABEL org.opencontainers.image.title="Discord Bot" \
      org.opencontainers.image.description="Lightweight multi-server Discord community and voice bot written in Rust"

RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates tzdata \
    && rm -rf /var/lib/apt/lists/*

ENV TZ=Asia/Ho_Chi_Minh
WORKDIR /app

RUN mkdir -p /app/data /app/logs

COPY --from=builder /build/target/release/discord-bot /app/discord-bot

STOPSIGNAL SIGTERM
ENTRYPOINT ["/app/discord-bot"]
