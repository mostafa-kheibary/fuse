# syntax=docker/dockerfile:1
# ---- admin panel (Svelte) ----
FROM node:22-slim AS admin
WORKDIR /admin
COPY admin/ ./
RUN if [ -f package.json ]; then npm install && npm run build; else mkdir -p dist; fi

# ---- themes (Svelte SSR build) ----
FROM node:22-slim AS themes
WORKDIR /app
COPY themes-tooling ./themes-tooling
COPY themes ./themes
RUN cd themes-tooling && npm install --omit=dev --no-audit --no-fund 2>/dev/null || (cd themes-tooling && npm install --no-audit --no-fund)
RUN for t in themes/*/theme.json; do node themes-tooling/build.mjs "$(dirname "$t")"; done

# ---- server (Rust) ----
FROM rust:1-bookworm AS build
RUN apt-get update && apt-get install -y --no-install-recommends build-essential cmake pkg-config libssl-dev && rm -rf /var/lib/apt/lists/*
WORKDIR /src
COPY Cargo.toml ./
COPY crates ./crates
RUN cargo build --release -p cms-server --features plugins,themes || cargo build --release -p cms-server

# ---- runtime ----
FROM debian:bookworm-slim
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl && rm -rf /var/lib/apt/lists/* \
    && useradd -r -u 10001 -m fuse
WORKDIR /app
COPY --from=build /src/target/release/cms-server /usr/local/bin/cms-server
COPY --from=admin /admin/dist ./admin/dist
COPY --from=admin /usr/local/bin/node /usr/local/bin/node
COPY plugins ./plugins
COPY --from=themes /app/themes ./themes
COPY --from=themes /app/themes-tooling ./themes-tooling
RUN mkdir -p data && chown -R fuse:fuse /app
USER fuse
ENV BIND_ADDR=0.0.0.0:3000 DATA_DIR=/app/data PLUGINS_DIR=/app/plugins THEMES_DIR=/app/themes ADMIN_DIR=/app/admin/dist
EXPOSE 3000
HEALTHCHECK --interval=30s --timeout=3s CMD curl -fs http://127.0.0.1:3000/healthz || exit 1
CMD ["cms-server"]
