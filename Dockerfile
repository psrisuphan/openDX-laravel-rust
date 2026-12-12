# syntax=docker/dockerfile:1
# Multi-stage build (design-notes §5): a release binary plus built assets on a small runtime image,
# which keeps cold starts fast on scale-to-zero hosting (NFR-11).

FROM rust:1.99.0-bookworm AS server
WORKDIR /app
COPY rust-toolchain.toml Cargo.toml Cargo.lock build.rs ./
COPY src src
COPY database database
COPY resources resources
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked \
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
