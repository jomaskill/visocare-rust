# Laravel for Rust Application

This is a full-stack Laravel for Rust application with an Inertia + React + TypeScript + Tailwind frontend.

## Project Layout

- `src/app.rs` — Application configuration (`Application::configure()`), migrations, auth, routing, and middleware.
- `src/routes/` — Route definitions (`web.rs`, `api.rs`, `channels.rs`).
- `src/http/handlers/` — Request handlers organized by resource.
- `src/http/middleware/` — Application middleware (including `HandleInertiaRequests`).
- `src/models/` — Database models and factories.
- `src/config/` — Application configuration structs.
- `src/console/` — Console commands.
- `src/events/` & `src/listeners/` — Application events and listeners.
- `database/migrations/` — SQL migrations.
- `resources/js/pages/` — Inertia React page components.
- `tests/` — Feature and direct component tests (`#[laravel::test]`).

## Commands

- Run tests: `cargo test` (filter by name, e.g. `cargo test posts`)
- Run app commands: `laravel <command>` (e.g. `laravel route:list`, `laravel list`, `laravel migrate`), or `cargo run -- <command>` if the `laravel` CLI is not installed
- Lint Rust: `cargo clippy --all-targets`
- Format Rust: `cargo fmt`
- Typecheck frontend: `npm run types:check`
- Lint/format frontend: `npm run check` / `npm run check:fix`
- Build frontend assets: `npm run build` (or `npm run build:ssr` for SSR)

## Conventions

- Check the installed framework docs first. Never guess Laravel for Rust APIs from Laravel PHP or other Rust frameworks—use the `writing-laravel-rust-apps` skill to locate and read the exact Markdown docs for the installed `laravel-rust` version.
- Check sibling files before adding new code and match the application's existing patterns. Be disciplined about creating new folders—organize cleanly by domain, keep a model's factory and policy in the same file as the model, and group small sets of events or listeners together rather than splitting every type into its own file.
- Keep handlers lean and resource-oriented, using standard CRUD actions (`index`, `show`, `create`, `store`, `edit`, `update`, `destroy`). When an operation doesn't fit those verbs, create a focused sub-resource handler module rather than adding custom verb functions to an existing resource.
- Write expressive, direct, idiomatic Rust. Favor clear domain names, short cohesive functions, and shallow structure over layers of indirection (no speculative repositories or abstract wrappers). Use comments sparingly—only for a non-obvious *why*, never to narrate what the code does.
- Keep tests straightforward and focused on app behavior. Write HTTP feature tests (`app.get`, `app.post`, etc.) with subsystem fakes (`queue::fake`, `mail::fake`, etc.), and test jobs, listeners, and scheduled logic directly in their own test files. Verify changes with real tests rather than throwaway scripts, and do not test framework behavior itself.

## Porting from the Livewire app

This application is a port of the Livewire/Blade VisoCare app (`../viso`), and
it runs against that app's **existing production database** (Laravel Cloud
Postgres) while the port is underway. Two rules follow from that:

- **The PHP app owns the schema.** Every migration here creates a table only
  when it is missing (`tx.schema().has_table(..)`), so `migrate` is a no-op in
  production and still builds local and test databases. Never write a migration
  that alters or drops a table the PHP app maintains—port the column into the
  table's own create migration instead, so a fresh database matches production
  column for column.
  `mcp_tokens` and `mcp_calls` are the exception: this app owns them, the PHP
  app never reads them, and their migrations create them in production.
- **One migration per table, created whole.** Because production already has the
  final shape, there is no reason to replay the PHP app's column-by-column
  history. Reproduce the table's production shape in a single create migration,
  including columns a ported surface does not read yet.
- **Read nullable columns as nullable.** The PHP app's `timestamps()` columns
  allow `NULL` and production has rows without them, so a model on a
  PHP-owned table declares `created_at`/`updated_at` as `Option<Timestamp>`.

Sessions, cache and queues are **not** shared: Laravel PHP stores
`sessions.last_activity` and `cache.expiration` as unix integers where this
framework stores timestamps, and session payloads are not interchangeable. In
production those run on Redis (`SESSION_DRIVER`, `CACHE_STORE`,
`QUEUE_CONNECTION`); the database tables here exist for local work and tests.

Read the source of truth in `../viso` (Blade views, Livewire components, Flux
component stubs under `vendor/livewire/flux`) rather than guessing at markup,
classes or copy.

[`docs/PORT-PLAN.md`](docs/PORT-PLAN.md) lists every feature the PHP app has and
the order the port follows. Pick a piece from its tree and check its
dependencies are `done`.

Feature PRs leave `docs/PORT-PLAN.md` alone. Pieces are ported in parallel,
and every PR that edited the plan's tables conflicted with the others as soon
as one merged. Instead, one `docs(plan)` PR per batch marks the pieces `done`,
adds their rows to the done table and refreshes the starting points. For the
same reason, when a piece only needs to add an entry to a list other pieces
also grow (route imports, `mod` lists), give it a line of its own where the
language allows it rather than editing a shared line.

## Skills

Load the relevant skill under `.agents/skills/` when working on these areas:

- `writing-laravel-rust-apps` — Locating version-matched framework docs, application structure, resource handlers, action functions, and Rust style.
- `database-and-models` — Models, typed queries, relationships, forward-only migrations, schema builder, and factories.
- `validation-and-input` — Typed request bodies (`Valid<T>`), query structs (`Query<T>`), authorization hooks, and custom rules.
- `auth-and-authorization` — Session/request authentication, auth pages, `#[policy]` structs, and permission checks.
- `queues-and-workflows` — Queued jobs, durable workflows, events, listeners, and scheduled tasks.
- `testing-laravel-rust-apps` — Writing feature tests, database/factory/seeder setup, faking subsystems, and testing jobs and scheduled code directly.
- `inertia-frontend` — Building Inertia v3 + React + TypeScript pages, forms, shared props, and Vite Plus assets.
