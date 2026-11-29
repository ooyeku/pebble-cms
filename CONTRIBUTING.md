# Contributing to Pebble

Thanks for your interest in Pebble! Bug reports, theme fixes, docs improvements and code are all welcome.

## Ground rules

- **Small and focused.** Each pull request should do one thing. If you're planning something large (a new feature, a new dependency, a schema change), open an issue first so we can agree on the approach before you invest time.
- **Keep the pebble small.** Pebble is a single binary with an embedded SQLite database. Changes that add a runtime dependency, an external service, or a JavaScript build step are unlikely to be accepted.
- **Be kind.** Assume good intent and keep feedback about the code.

## Getting set up

You need a Rust toolchain at or above the MSRV in `Cargo.toml` (currently 1.89).

```bash
git clone https://github.com/ooyeku/pebble-cms
cd pebble-cms
cargo run -- init /tmp/pebble-dev
cargo run -- -c /tmp/pebble-dev/pebble.toml serve
```

Open http://localhost:3000/admin and create an account.

## Project layout

| Path | What lives there |
| --- | --- |
| `src/cli/` | One module per `pebble` subcommand |
| `src/web/handlers/` | HTTP handlers: `public`, `api`, `htmx`, `auth`, and `admin/` (one module per admin area) |
| `src/web/routes.rs` | Route tables |
| `src/services/` | Business logic (content, media, auth, analytics, ...) |
| `src/db/migrations/` | Numbered SQL migrations, each with a `_rollback.sql` |
| `templates/` | Tera templates, CSS and JS, all embedded into the binary at compile time |

## Before you open a pull request

CI runs these commands, so run them locally first:

```bash
cargo fmt
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

Also:

- **Add tests** for bug fixes and new behavior. Service-level tests go in `tests/integration_tests.rs`, and HTTP handler tests in `src/tests.rs`.
- **Database changes** need a new numbered migration *and* a matching rollback file. Never edit a migration that has already been released.
- **Template or CSS changes:** check the change in at least two themes, in both light and dark mode.
- **Update `CHANGELOG.md`** under `[Unreleased]` for anything a user would notice.
- **Update the docs** (`README.md`, `docs/usage.md`) when you change a command, config option or API endpoint.

## Good first contributions

- Look for issues labeled [`good first issue`](https://github.com/ooyeku/pebble-cms/labels/good%20first%20issue).
- Theme polish: spacing, contrast and mobile layout in any of the 15 themes.
- Docs: anything that confused you while getting started is worth fixing.

## Reporting security issues

Please **don't** open a public issue for security vulnerabilities. Use GitHub's [private vulnerability reporting](https://github.com/ooyeku/pebble-cms/security/advisories/new) instead.

## License

By contributing, you agree that your contributions are licensed under the [MIT License](LICENSE).
