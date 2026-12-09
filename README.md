# openDX (Laravel Rust edition)

*open Daily eXpenses*

openDX is an open-source web application for recording and tracking personal daily expenses. It is designed mobile-first and can be used from any device through a web browser or installed as a Progressive Web App.

This repository builds openDX with [Laravel Rust](https://laravel.com/rust). The original edition, built with Angular and ASP.NET Core, is in [psrisuphan/openDX](https://github.com/psrisuphan/openDX). Both editions share one database, so a user can sign in to either app with the same account and see the same data.

> **Status:** Requirements and design only. No application code yet.

## Features

- Record, edit, delete and restore expenses, with a 7-day trash
- Categories, tags, payment methods and receipt photos
- Pending expenses and recurring expenses (for example, monthly subscriptions)
- Daily, weekly, monthly and custom-range summaries with a category breakdown
- Multi-user accounts, each user sees only their own data
- Thai and English user interface

## Tech stack

| Layer | Technology |
|---|---|
| Framework | Laravel Rust 0.x (beta), built on Axum and Tokio |
| Frontend | React with TypeScript, through Inertia |
| Database | PostgreSQL, shared with the Angular + ASP.NET Core edition |
| File storage | S3-compatible object storage (receipt photos), shared bucket |

## Documentation

| Document | Description |
|---|---|
| [Software Requirements Specification LR 1.1](docs/openDX_SRS_LaravelRust_v1.1.pdf) | Scope, functional and non-functional requirements for this edition (in Thai) |
| [Design notes](docs/designs/design-notes.md) | Design and implementation decisions for this edition (in Thai) |
| [Shared database](https://github.com/psrisuphan/openDX/blob/master/docs/designs/shared-database.md) | Rules both editions follow when sharing the database (in the openDX repository) |
| [Data model](https://github.com/psrisuphan/openDX/blob/master/docs/designs/data-model.md) | Database schema, owned by the openDX repository |

## License

This project is licensed under the [MIT License](LICENSE).
