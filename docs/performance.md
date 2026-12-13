# Performance Baseline

This document provides a methodology for benchmarking Pebble CMS and reference performance characteristics.

## Methodology

**Tool:** [oha](https://github.com/hatoo/oha) (or `wrk` / `hey` as alternatives)

**Reference dataset:**
- 100 published posts (about 500 words each, with a code block), each with 3 tags
- 20 published pages
- 50 tags
- About 50,000 rows already in `analytics_events`, so the numbers reflect a site that has seen traffic
- SQLite database: about 13 MB with that analytics history, about 1.3 MB without it

**Environment for the numbers below:** a 2.1 GHz Xeon cloud VM. Pebble is pinned to one core with `taskset -c 0` to approximate a 1 vCPU VPS, and `oha` runs on the other cores. It runs in production mode (`pebble deploy`) from a release build. Responses are gzip-compressed, as a browser would request them.

## Benchmark Commands

```bash
# Homepage
oha -n 10000 -c 50 http://127.0.0.1:8080/

# Post page
oha -n 10000 -c 50 http://127.0.0.1:8080/posts/example-post

# Posts listing (paginated)
oha -n 10000 -c 50 http://127.0.0.1:8080/posts

# Search
oha -n 5000 -c 25 "http://127.0.0.1:8080/search?q=rust"

# API: list posts
oha -n 10000 -c 50 http://127.0.0.1:8080/api/v1/posts

# Health check
oha -n 10000 -c 50 http://127.0.0.1:8080/health
```

## Reference Performance Table

Pebble 1.4 (development branch), 10,000 requests per route at 50 concurrent connections, after a 1,000-request warm-up:

| Endpoint | RPS | p50 (ms) | p99 (ms) | Notes |
|----------|-----|----------|----------|-------|
| `GET /health` | 19,172 | 2.8 | 3.8 | Baseline, no database or template work |
| `GET /` | 330 | 157 | 205 | Homepage with hero and post list |
| `GET /posts` | 376 | 140 | 159 | Paginated listing |
| `GET /posts/:slug` | 701 | 74 | 90 | Single post render |
| `GET /search?q=term` | 477 | 110 | 122 | FTS5 search |
| `GET /api/v1/posts` | 522 | 102 | 116 | JSON API, first page |

At 50 concurrent connections on one core, p50 is mostly queueing: a single request to `/posts/:slug` takes about 1.4 ms of CPU.

**Where the time goes.** Every public page currently inlines the full CSS bundle (about 130 KB, mostly theme definitions), so each HTML response is 140-155 KB before compression, and gzip takes most of the per-request CPU. Serving the stylesheet as a separate, cacheable file is planned for 1.4 and should raise the HTML routes well above these numbers.

> Results vary by hardware. Run the benchmarks on your target machine before sizing a deployment.

## Memory Profile

Measured during the benchmark run above:

| Metric | Value |
|--------|-------|
| RSS at startup | ~26 MB |
| RSS after the full run | ~36 MB |
| Peak RSS | ~39 MB |

SQLite operates within the configured `cache_size` (~64 MB page cache) and `mmap_size` (128 MB), so RSS grows with the working set on larger sites.

## Binary Size

| Build | Size |
|-------|------|
| Debug | ~330 MB |
| Release (with LTO + strip) | ~20 MB |

Release profile settings in `Cargo.toml`:
```toml
[profile.release]
lto = true
codegen-units = 1
strip = true
panic = "abort"
```

## Cold Start Time

Pebble starts in under 50 ms on the reference machine, measured from launch to the first successful `/health` response. The startup sequence:

1. Load and validate config (~1ms)
2. Open SQLite connection pool (~5ms)
3. Run pending migrations (if any)
4. Rebuild FTS index (~10-50ms depending on content volume)
5. Bind TCP listener and serve

## SQLite Tuning Rationale

Pebble applies the following PRAGMA settings for optimal performance:

| Setting | Value | Rationale |
|---------|-------|-----------|
| `journal_mode` | WAL | Concurrent reads during writes |
| `synchronous` | NORMAL | Safe with WAL, faster than FULL |
| `busy_timeout` | 5000ms | Wait instead of failing on lock contention |
| `journal_size_limit` | 64 MB | Cap WAL file growth |
| `mmap_size` | 128 MB | Memory-mapped I/O for faster reads |
| `cache_size` | -65536 (64 MB) | In-memory page cache |
| `foreign_keys` | ON | Enforce referential integrity |

These defaults work well for personal blogs with up to thousands of posts. For high-traffic deployments, consider placing the database on SSD storage and increasing `cache_size`.
