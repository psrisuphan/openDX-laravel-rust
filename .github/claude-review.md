# Pull request review rules

Rules for the automated Claude review of pull requests (`.github/workflows/claude-review.yml`).
Requirement IDs refer to the SRS in `docs/requirements.html` and design notes in `docs/designs/design-notes.md`.

## What to report

- Report only problems a careful maintainer would want fixed before merging: real bugs, security issues,
  broken invariants below, and clear violations of the conventions below. Skip style preferences and
  anything the formatter/linters already enforce (`cargo fmt`, `cargo clippy -D warnings`, `vp check`, `tsc`).
- Each finding: the file and line, what goes wrong, a concrete input or state that triggers it, and the fix.
- Do not repeat findings that an earlier Claude review comment on this pull request already raised.
- If nothing is worth reporting, say so in one line.

## Invariants (must never break)

- **User isolation (BR-07)**: every query and mutation is scoped by the session user's `user_id`.
- **Optimistic concurrency (NFR-09)**: edits pass `xmin` as `version` and update with
  `WHERE id = … AND user_id = … AND xmin = …::xid`; 0 rows updated is a form validation error, never HTTP 409
  (Inertia reserves 409 for asset versioning).
- **Shared database** (schema shared with the ASP.NET Core edition): `transactions.effective_at` is a
  generated column and is never written; IDs are UUID v7 generated in application code; writing `email` / `name`
  also writes lowercase `normalized_email` / `normalized_name`; migrations stay backward-compatible.
- **Lazy processing (BR-06)**: trash purging and recurring generation run lazily on page loads / login, not only on a schedule.
- **Secrets and logging (NFR-13, NFR-15)**: never commit secrets (`.env`, `APP_KEY`); never log passwords,
  session IDs, CSRF tokens, or transaction `note` contents.
- **Accessibility (NFR-01, NFR-14)**: labels on all inputs, touch targets at least 44×44 px (`min-h-11`), WCAG 2.1 AA contrast.

## Architecture conventions

- Backend layers: `src/http/handlers/` is the HTTP/Inertia boundary only (no SQL, no business rules);
  `src/<domain>/service.rs` holds business rules, validation and concurrency; `src/<domain>/repository.rs`
  holds SQL only, always scoped by `user_id`; `src/<domain>/model.rs` holds types; `catalog.rs` holds domain constants.
- Frontend: `resources/js/pages/*.tsx` stay declarative with no inline calculations or business logic;
  logic lives in paired `.ts` modules; shared UI lives in `resources/js/components/`; repeated styles live in
  `resources/css/app.css` (`@layer components`).
- Share rules instead of copying them: validation rules, constants, query helpers and components are defined once.
- UI in Phases 1–6 is an intentional minimal scaffold; do not ask for visual polish.

## Git and pull request conventions

- Conventional Commits in English with lowercase imperative subjects (`feat:`, `fix:`, `chore:`, `docs:`).
- No agent attribution or credit trailers in commits or pull request descriptions.
- Pull requests cite SRS requirement IDs or commit hashes and include verification results.
