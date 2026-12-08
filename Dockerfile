# syntax=docker/dockerfile:1.7

# ---------- Web build ----------
FROM node:22-bookworm-slim AS web
WORKDIR /web

COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci --no-audit --no-fund

COPY frontend/ ./
RUN npm run build

# ---------- Rust build ----------
FROM rust:1-bookworm AS backend
WORKDIR /src

COPY Cargo.toml Cargo.lock ./
# Build dependencies in their own layer so app-only changes stay fast.
RUN mkdir src \
    && printf 'fn main() {}\n' > src/main.rs \
    && cargo build --release --locked \
    && rm -rf src

COPY src ./src
RUN cargo build --release --locked

# ---------- Runtime ----------
FROM debian:bookworm-slim AS runtime

ENV DEBIAN_FRONTEND=noninteractive \
    MEDIAEND_MUSIC_DIR=/music \
    MEDIAEND_DATA_DIR=/data \
    MEDIAEND_STATIC_DIR=/app/static \
    MEDIAEND_PORT=8080 \
    MEDIAEND_THREADS=2 \
    MEDIAEND_TRANSCODE_JOBS=2 \
    MEDIAEND_CACHE_MAX_MB=4096 \
    MEDIAEND_TRANSCODE_BITRATE=192 \
    RUST_LOG=mediaend=info \
    MALLOC_ARENA_MAX=2 \
    LANG=C.UTF-8

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        ca-certificates \
        curl \
        ffmpeg \
        tini \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

RUN useradd --system --uid 10001 --create-home --home-dir /app \
        --shell /usr/sbin/nologin mediaend \
    && mkdir -p /music /data /app/static \
    && chown -R mediaend:mediaend /data /app

COPY --from=backend /src/target/release/mediaend /usr/local/bin/mediaend
COPY --from=web /web/dist /app/static

USER mediaend

EXPOSE 8080
VOLUME ["/music", "/data"]

HEALTHCHECK --interval=30s --timeout=5s --start-period=15s --retries=3 \
    CMD curl -fsS http://127.0.0.1:8080/api/health || exit 1

ENTRYPOINT ["/usr/bin/tini", "--"]
CMD ["mediaend"]
