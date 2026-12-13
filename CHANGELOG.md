# Changelog

All notable changes to Pebble are documented here. The format follows
[Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and Pebble uses
[Semantic Versioning](https://semver.org/).

## [Unreleased]

### Added

- Recursive and Literata fonts are embedded in the binary and served from `/fonts/`; static builds copy them to `dist/fonts`.
- Code blocks on public pages show their language and a Copy button.
- The admin dashboard is now a "Desk" that lists drafts, scheduled posts and recent posts.

### Changed

- New look for the public site and the admin.
- CSS is no longer inlined into every page. Each theme has its own stylesheet at `/css/site-<theme>.css`, linked with a content hash and cached for a year, so a typical page drops from about 140 KB to under 10 KB. Scripts are versioned the same way.
- The built-in themes are now `pebble` (default), `basalt`, `chalk` and `folio`. The fifteen older theme names still work and map to the closest new theme.
- The post and page editors are a single writing column with a settings drawer, live preview toggle, word count and title that grows as you type.
- Upgraded to axum 0.8 and axum-extra 0.10. There is no change in behavior.
- Dynamic responses use gzip level 4 instead of 6, which roughly halves compression CPU for slightly larger responses.
- The README comparison now covers WriteFreely, Ghost, Bludit and Hugo/Zola.
- `docs/performance.md` now has measured numbers instead of placeholders.
- The usage and deployment guides now cover the install script, verified manual downloads, and `cargo install pebble-cms`, and the deployment guide's upgrade steps start with a backup.

### Fixed

- Post pages no longer get slower as analytics history grows. The per-view session check scanned every earlier event for the post. Migration 012 adds an index for it.
- The editor's Markdown toolbar rendered as plain text instead of buttons.
- Editing a post cleared its tags because the tag field was not prefilled.
- Ctrl+S in the admin could submit the sign-out form instead of the editor.

### Removed

- The unverified WCAG 2.1 AA claim in the crate description.

### Security

- Updated `serde_json` to 1.0.157 for RUSTSEC-2026-0649, RUSTSEC-2026-0650 and RUSTSEC-2026-0659.

## [1.3.0] - 2026-11-28

### Added

- `CHANGELOG.md`, `CONTRIBUTING.md`, and GitHub issue and pull request templates.
- `install.sh` one-line installer that downloads the latest release binary and verifies its checksum.
- The release workflow now publishes the crate to crates.io after the GitHub release is created.

### Changed

- The admin handlers are split from one large `web/handlers/admin.rs` into one module per area. This is internal only and does not change behavior.
- **Minimum supported Rust version is now 1.89** (was 1.88), because the patched `rusqlite` requires it. The Docker build image is updated to match.

### Fixed

- A `clippy::needless_bool` lint that newer stable toolchains reject.

### Security

- Updated dependencies to fix 17 RustSec advisories, including:
  - mutation-XSS and CSS `url()` escaping bugs in `ammonia`, the HTML sanitizer
  - a C SQLite CVE, by moving to `rusqlite` 0.42 / `libsqlite3-sys` 0.40
  - advisories in `zip` (now 9.x), `tokio`, `url`, `cookie`, `rand`, `anyhow` and `zstd`

## [1.2.1] - 2026-10-07

### Added

- CI workflow (fmt, clippy, tests on Linux and macOS, MSRV check, weekly `cargo audit`).
- Release workflow that builds Linux and macOS binaries (amd64 and arm64) with SHA-256 checksums.

### Fixed

- Security advisories in `ammonia`, `quick-xml`, and other dependencies.
- Platform-dependent cast in the `doctor` disk-space check.
- A flaky login lockout test and clippy warnings on Linux.

## [1.2.0] - 2026-06-13

### Added

- API tokens can be scoped **read** or **read & write**.
- Write endpoints: `POST`, `PUT` and `DELETE` for `/api/v1/posts` and `/api/v1/pages`.

### Changed

- Backups and content versioning are more robust, and slugs are validated.

## [1.1.0] - 2026-04-30

### Changed

- Static builds no longer cap the amount of content, and `static_mode` is enabled.
- Documentation was reorganized, and content management saw several improvements.

## [1.0.0] - 2026-03-02

### Added

- Request timeouts. htmx is now self-hosted instead of loaded from a CDN.

### Fixed

- Several bugs found while hardening for 1.0. Documentation was expanded.

## [0.8.0] - 2026-02-20

### Added

- Signed, time-limited draft preview links.
- Content series with previous/next navigation.
- API tokens and webhooks with HMAC signing and retries.
- `snippet` shortcode.
- `pebble doctor`, Docker support, and `pebble migrate rollback`.

### Changed

- The crate was renamed to `pebble-cms`.

## [0.7.0] - 2026-02-08

### Added

- Content versioning with history, diff and restore.
- Audit logging.
- The theme catalog grew to 15 themes.

### Changed

- Content updates now run in transactions.

## [0.6.0] - 2026-02-03

### Added

- Privacy-respecting analytics with a dashboard and real-time view.
- `pebble rerender`.

## [0.5.0] - 2026-01-25

### Added

- Analytics pageview tracking, a database health dashboard, and media shortcodes.
- Multi-site registry.

### Security

- HTML sanitization and input validation.

## [0.2.0] - 2026-01-20

### Added

- Image optimization with WebP conversion and responsive variants.
- `backup`, `build` and `import` commands.
- Scheduled publishing, homepage customization, and theme customization.

### Security

- CSRF protection, login rate limiting, and security headers.

## [0.1.0] - 2026-01-18

- Initial release.

[Unreleased]: https://github.com/ooyeku/pebble-cms/compare/v1.3.0...HEAD
[1.3.0]: https://github.com/ooyeku/pebble-cms/compare/v1.2.1...v1.3.0
[1.2.1]: https://github.com/ooyeku/pebble-cms/releases/tag/v1.2.1
[1.2.0]: https://crates.io/crates/pebble-cms/1.2.0
[1.1.0]: https://crates.io/crates/pebble-cms/1.1.0
[1.0.0]: https://crates.io/crates/pebble-cms/1.0.0
[0.8.0]: https://github.com/ooyeku/pebble-cms/commits/master
[0.7.0]: https://github.com/ooyeku/pebble-cms/commits/master
[0.6.0]: https://github.com/ooyeku/pebble-cms/commits/master
[0.5.0]: https://github.com/ooyeku/pebble-cms/commits/master
[0.2.0]: https://github.com/ooyeku/pebble-cms/commits/master
[0.1.0]: https://github.com/ooyeku/pebble-cms/commits/master
