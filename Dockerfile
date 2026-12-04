# syntax=docker/dockerfile:1
# Fuse CMS server image: the Rust server, the admin UI and the Node theme renderer.
# Everything the server writes (SQLite database, media, installed plugins and themes) is under /app/data:
# mount a volume there.

# ---- admin UI (apps/admin -> static files) ----
FROM node:22-slim AS admin
WORKDIR /app
COPY package.json package-lock.json ./
COPY apps/admin/package.json apps/admin/
COPY packages packages
RUN npm ci --no-audit --no-fund
COPY apps/admin apps/admin
RUN npm run build:admin

# ---- theme tooling with production dependencies only (used by the server at runtime) ----
FROM node:22-slim AS tooling
WORKDIR /app
COPY package.json package-lock.json ./
COPY apps/admin/package.json apps/admin/
COPY packages packages
RUN npm ci --omit=dev --workspace @fuse-cms/theme-tooling --no-audit --no-fund

# ---- server (Rust) ----
FROM rust:1-bookworm AS server
RUN apt-get update && apt-get install -y --no-install-recommends build-essential cmake pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY crates crates
COPY types types
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p cms-server \
    && cp target/release/cms-server /usr/local/bin/cms-server

# ---- runtime ----
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl && rm -rf /var/lib/apt/lists/* \
    && useradd -r -u 10001 -m fuse
WORKDIR /app
COPY --from=server /usr/local/bin/cms-server /usr/local/bin/cms-server
COPY --from=admin /usr/local/bin/node /usr/local/bin/node
COPY --from=admin /app/apps/admin/dist ./admin
COPY --from=tooling /app/node_modules ./node_modules
COPY --from=tooling /app/packages ./packages
RUN mkdir -p data && chown -R fuse:fuse /app
USER fuse
ENV BIND_ADDR=0.0.0.0:3000 \
    DATA_DIR=/app/data \
    ADMIN_DIR=/app/admin \
    FUSE_SSR_WORKER=/app/packages/theme-tooling/ssr-worker.mjs
VOLUME /app/data
EXPOSE 3000
HEALTHCHECK --interval=30s --timeout=3s CMD curl -fs http://127.0.0.1:3000/healthz || exit 1
CMD ["cms-server"]
