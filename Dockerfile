# ---------- Web build ----------
FROM node:22-bookworm-slim AS web
WORKDIR /web

# 使用国内 npm 镜像加速
RUN npm config set registry https://registry.npmmirror.com

COPY frontend/package.json frontend/package-lock.json ./
RUN npm ci --no-audit --no-fund

COPY frontend/ ./
RUN npm run build

# ---------- Rust build ----------
# 构建阶段仍用 rust:1-bookworm 保证完整工具链，不影响最终镜像体积
FROM rust:1-bookworm AS backend
WORKDIR /src

# 配置 Cargo 使用清华 crates.io 镜像
RUN mkdir -p ~/.cargo \
    && cat > ~/.cargo/config.toml <<'EOF'
[source.crates-io]
replace-with = "tuna"

[source.tuna]
registry = "https://mirrors.tuna.tsinghua.edu.cn/crates.io-index"
EOF

COPY Cargo.toml Cargo.lock ./
# 预构建依赖，保持缓存层
RUN mkdir src \
    && printf 'fn main() {}\n' > src/main.rs \
    && cargo build --release --locked \
    && rm -rf src

COPY src ./src
RUN cargo build --release --locked

# ---------- Runtime ----------
# 运行阶段改用 debian:bookworm-slim（比完整 debian 小很多），并换清华 APT 源
FROM debian:bookworm-slim AS runtime

# Debian 12 slim 使用 DEB822 格式源文件，替换为清华源
RUN sed -i \
    -e 's|http://deb.debian.org/debian|https://mirrors.tuna.tsinghua.edu.cn/debian|g' \
    -e 's|http://security.debian.org/debian-security|https://mirrors.tuna.tsinghua.edu.cn/debian-security|g' \
    /etc/apt/sources.list.d/debian.sources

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

# 安装运行时必需包；ffmpeg 较大但无法避免（转码依赖）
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