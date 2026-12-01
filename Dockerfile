# ── Stage 1: build everything (Rust server + Vite frontend) ──
FROM rust:1.89-bookworm AS rust-build
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    pkg-config \
    libssl-dev \
    && rm -rf /var/lib/apt/lists/*
COPY . .
ENV CARGO_NET_RETRY=10
RUN cargo build --release --features server --bin taikyokushogi-server

FROM node:22-bookworm AS web-build
WORKDIR /app/web
COPY web/package.json web/package-lock.json ./
RUN npm ci
COPY web/ .
# vite.config.ts resolves this source as ../docs/screenshots/full-view.png.
# Keep it in that location in the isolated frontend build stage; otherwise
# both CI's docker-build and release's container publish fail at npm run build.
COPY docs/screenshots/full-view.png /app/docs/screenshots/full-view.png
RUN npm run build

# ── Stage 2: runtime ──
FROM debian:bookworm-slim
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    curl \
    && rm -rf /var/lib/apt/lists/*
COPY --from=rust-build --chown=10001:10001 /app/target/release/taikyokushogi-server /app/taikyokushogi-server
COPY --from=web-build --chown=10001:10001 /app/web/dist /app/web/dist
ENV TAIKYOKU_DIST=/app/web/dist
ENV TAIKYOKU_BIND=0.0.0.0:8000
EXPOSE 8000
USER 10001:10001
HEALTHCHECK --interval=30s --timeout=3s --start-period=15s --retries=3 \
    CMD curl --fail --silent --show-error http://127.0.0.1:8000/api/health || exit 1
CMD ["./taikyokushogi-server"]
