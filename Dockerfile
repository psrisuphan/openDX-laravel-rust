# syntax=docker/dockerfile:1
# Multi-stage build (design-notes §5): a release binary plus built assets on a small runtime image,
# which keeps cold starts fast on scale-to-zero hosting (NFR-11).

# cargo-chef splits dependency compilation into its own layer. BuildKit cache mounts are not exported
# to the CI layer cache, so without this every source change recompiled all dependencies from scratch.
FROM rust:1.99.0-bookworm AS chef
RUN cargo install cargo-chef --version 0.1.78 --locked
WORKDIR /app
COPY rust-toolchain.toml ./

FROM chef AS planner
COPY Cargo.toml Cargo.lock build.rs ./
COPY src src
RUN cargo chef prepare --recipe-path recipe.json

FROM chef AS server
# Reused from cache until Cargo.toml / Cargo.lock change.
COPY --from=planner /app/recipe.json recipe.json
RUN cargo chef cook --release --locked --recipe-path recipe.json
COPY Cargo.toml Cargo.lock build.rs ./
COPY src src
COPY database database
RUN cargo build --release --locked \
    && cp target/release/opendx /usr/local/bin/opendx

FROM node:24-bookworm-slim AS assets
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci
COPY vite.config.ts tsconfig.json ./
COPY resources resources
RUN npm run build

FROM debian:bookworm-slim AS runtime
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --home-dir /app --shell /usr/sbin/nologin opendx
WORKDIR /app

# The binary reads public/, resources/views/ and storage/ from its working directory at runtime.
COPY --from=server /usr/local/bin/opendx /app/opendx
COPY public /app/public
COPY --from=assets /app/public/build /app/public/build
COPY resources/views /app/resources/views
RUN mkdir -p storage/app storage/framework storage/logs && chown -R opendx:opendx storage

USER opendx
ENV APP_ENV=production \
    APP_DEBUG=false \
    LOG_CHANNEL=stderr \
    SERVER_HOST=0.0.0.0 \
    SERVER_PORT=8000
EXPOSE 8000

# Provide APP_KEY, APP_URL and DATABASE_URL at runtime; run `/app/opendx migrate --force` once per deploy.
CMD ["/app/opendx"]
