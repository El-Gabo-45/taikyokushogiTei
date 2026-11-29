# ── Stage 1: build everything (Rust server + Vite frontend) ──
FROM rust:1.85-bookworm AS rust-build
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY . .
RUN cargo build --release --bin taikyokushogi-server

FROM node:22-bookworm AS web-build
WORKDIR /app/web
COPY web/package.json web/package-lock.json ./
RUN npm ci
COPY web/ .
RUN npm run build

# ── Stage 2: runtime ──
FROM debian:bookworm-slim
WORKDIR /app
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=rust-build /app/target/release/taikyokushogi-server /app/taikyokushogi-server
COPY --from=web-build /app/web/dist /app/web/dist
ENV TAIKYOKU_DIST=/app/web/dist
ENV TAIKYOKU_BIND=0.0.0.0:8000
EXPOSE 8000
CMD ["./taikyokushogi-server"]
