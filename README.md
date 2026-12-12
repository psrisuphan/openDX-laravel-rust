# openDX (Laravel Rust edition)

*open Daily eXpenses*

openDX is an open-source web application for recording and tracking personal daily expenses. It is designed mobile-first and can be used from any device through a web browser or installed as a Progressive Web App.

This repository builds openDX with [Laravel Rust](https://laravel.com/rust). The Angular and ASP.NET Core edition is in [psrisuphan/openDX](https://github.com/psrisuphan/openDX). The shared database remains the planned design for interoperability.

> **Status:** The Rust application skeleton and local PostgreSQL setup are ready. Expense tracking and account features are planned.

## Planned features

- Record, edit, delete and restore expenses, with a 7-day trash
- Categories, tags, payment methods and receipt photos
- Pending expenses and recurring expenses (for example, monthly subscriptions)
- Daily, weekly, monthly and custom-range summaries with a category breakdown
- Multi-user accounts, each user sees only their own data
- Thai and English user interface

## Tech stack

| Layer | Technology |
|---|---|
| Framework | Laravel Rust 0.3.0 (beta), built on Axum and Tokio |
| Frontend | React with TypeScript, through Inertia |
| Database | PostgreSQL 17 for local development. A shared schema is planned with the Angular + ASP.NET Core edition. |
| File storage | Private S3-compatible object storage for receipt photos (`local` private disk in development) |

## Local development

Install [Rustup](https://rustup.rs/), Node.js 24 LTS, and Docker with Compose. The Rust toolchain is pinned in `rust-toolchain.toml`. Run the following from the project root.

```sh
cp .env.example .env
docker compose up -d --wait db
npm ci
cargo run -- key:generate
cargo run -- migrate
npm run dev
```

Open [localhost:8000](http://localhost:8000). The health endpoint is [localhost:8000/up](http://localhost:8000/up).

Compose exposes a development-only PostgreSQL instance on `127.0.0.1:55432`. Migrations create the framework cache tables plus the shared expense, attachment and authentication tables (`users`, `sessions`, `refresh_tokens`, `categories`, `transactions`, `attachments`). Use `docker compose stop db` to stop PostgreSQL and retain its data.

Receipt photos default to the private `local` disk (`storage/app/private`, served only via 10-minute signed URLs). To test against a local S3-compatible object store (or share a bucket with the .NET edition), run `docker compose --profile s3 up -d` (starts a localhost-only RustFS server on `127.0.0.1:9000` with a private `opendx` bucket) and set `FILESYSTEM_DISK=s3` plus the `AWS_*` variables in `.env`. Production deployments require `FILESYSTEM_DISK=s3` against a private bucket with `AWS_URL` unset.

```sh
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
npm run types:check
npm run check
npm run build
```

The bootstrap uses the [official Laravel Rust v0.3.0 starter](https://github.com/laravel/rust/releases/tag/v0.3.0).

## CI/CD

- **CI** (`.github/workflows/ci.yml`): every pull request and push to `master` runs the checks above against a PostgreSQL 17 service. `master` is protected, so it only accepts pull requests that pass this check.
- **CD** (`.github/workflows/cd.yml`): every pull request builds the production image from the `Dockerfile`. Each push to `master` publishes it to `ghcr.io/psrisuphan/opendx-rust` tagged `latest` and `sha-<commit>`.
- **Dependabot** (`.github/dependabot.yml`): opens one grouped pull request a week when a workflow action has a new version.

Run the image with `APP_KEY`, `APP_URL` and `DATABASE_URL` set, and run `/app/opendx migrate --force` once per deploy before starting the new version:

```sh
docker run --rm -p 8000:8000 --env-file .env.production ghcr.io/psrisuphan/opendx-rust:latest
```

## Documentation

| Document | Description |
|---|---|
| [Software Requirements Specification LR 1.1](docs/openDX_SRS_LaravelRust_v1.1.pdf) | Scope, functional and non-functional requirements for this edition (in Thai) |
| [Design notes](docs/designs/design-notes.md) | Design and implementation decisions for this edition (in Thai) |
| [Shared database](https://github.com/psrisuphan/openDX/blob/master/docs/designs/shared-database.md) | Rules both editions follow when sharing the database (in the openDX repository) |
| [Data model](https://github.com/psrisuphan/openDX/blob/master/docs/designs/data-model.md) | Database schema, owned by the openDX repository |

## License

This project is licensed under the [MIT License](LICENSE).
