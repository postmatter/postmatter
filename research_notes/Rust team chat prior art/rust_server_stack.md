# Rust server stack options for a small self-hosted team chat server

Reading notes for the report writer:

- Research date: 2026-12-18. Target: 100-200 users, a few million messages over years, single binary plus data directory.
- Source marking. Every finding carries a URL. Findings tagged **[search-snippet]** come from a search-result summary of that page, not a full read of it. Findings tagged **[not opened]** cite the canonical primary page for a fact I am stating from prior knowledge; the page was not opened in this session and the claim should be spot-checked before it is quoted as verified. Untagged findings were read from the page itself (only the axum changelog and the Litestream releases page were fully fetched).
- Version numbers move quickly. Re-check crates.io before pinning anything.

## HTTP/WebSocket framework

### Takeaway
axum 0.8.x (latest 0.8.9; no 0.9 released) with its built-in WebSocket support (tokio-tungstenite underneath) is the default choice; the framework will not be the bottleneck at 200 users. No published Rust per-connection memory benchmark was found, so this must be measured in-project.

### Cited Findings
- Latest axum release is 0.8.9. There is an "Unreleased" section in the changelog but no 0.9 section. Pending breaking changes listed there: `tower-log` no longer a default feature (#3928); nested-router fallbacks are merged (#3158); `#[from_request(via(...))]` uses the extractor's rejection type (#3261); `axum::serve` applies hyper's default `header_read_timeout` (#3478); `axum::serve` future output no longer includes `io::Result` (#3601) — [axum CHANGELOG](https://github.com/tokio-rs/axum/blob/main/axum/CHANGELOG.md)
- WebSockets over HTTP/2 are supported since axum 0.8.0 (#2894); routes must use `any(ws_endpoint)` instead of `get(ws_endpoint)` to enable them — [axum CHANGELOG](https://github.com/tokio-rs/axum/blob/main/axum/CHANGELOG.md)
- axum 0.8.0 upgraded tokio-tungstenite to 0.26; 0.8.3 allowed setting the read-buffer capacity on `WebSocketUpgrade`; 0.8.4 added `WebSocketUpgrade::selected_protocol`; 0.8.9 added `requested_protocols` / `set_selected_protocol` for subprotocol negotiation — [axum CHANGELOG](https://github.com/tokio-rs/axum/blob/main/axum/CHANGELOG.md)
- The axum changelog does not mention permessage-deflate anywhere — [axum CHANGELOG](https://github.com/tokio-rs/axum/blob/main/axum/CHANGELOG.md)
- axum 0.8.0 (announced 2025-01-01) changed path parameter syntax and made `ws::Message` use `Bytes` instead of `Vec<u8>` **[search-snippet]** — [Announcing axum 0.8.0](https://tokio.rs/blog/2025-01-01-announcing-axum-0-8-0)
- Debian accepted axum 0.8.9 into unstable in June 2026, consistent with 0.8.9 being current **[search-snippet]** — [Debian tracker](https://tracker.debian.org/rust-axum)
- tungstenite permessage-deflate history: support was added in one commit, reverted, and then re-proposed as draft PR #426. Whether it has merged was not confirmed **[search-snippet]** — [tungstenite-rs PR #426](https://github-redirect.dependabot.com/snapview/tungstenite-rs/pull/426)
- `yawc` (0.4.0 / 0.3.4 seen) advertises RFC 7692 permessage-deflate with context-takeover control; it is a separate WebSocket crate, not part of axum **[search-snippet]** — [yawc on docs.rs](https://docs.rs/crate/yawc/latest)
- Throughput micro-benchmark (100,000 "Hello, World!" messages, self-reported by the sockudo-ws author): sockudo-ws 10.2 ms, fastwebsockets 12.0 ms, tokio-tungstenite 34.8 ms. Single test, no memory data **[search-snippet]** — [sockudo-ws README](https://docs.rs/crate/sockudo-ws/latest/source/README.md)
- tokio-websockets publishes its own comparative benchmarks — **[search-snippet, numbers not read]** — [tokio-websockets benches](https://github.com/Gelbpunkt/tokio-websockets/blob/main/benches/README.md)
- General (unmeasured) guidance: 2-10 KB per idle WebSocket connection depending on framework and buffer sizes **[search-snippet]** — [websocket.org connection limits](https://websocket.org/guides/connection-limits/)
- Measured reference from a different runtime: Centrifugo (Go) reported about 27 KB RSS per connection at 200k idle connections, about 24 KB with a buffer-pool option **[search-snippet]** — [Centrifugo blog 2026-08-17](https://centrifugal.dev/blog/2026/08/17/tuning-idle-connections)
- Measured reference from Python: the `websockets` library documents 64 KiB per connection by default and about 14 KiB with compression disabled, which shows permessage-deflate state dominates per-connection memory **[search-snippet]** — [websockets memory docs](https://websockets.readthedocs.io/en/16.0/topics/memory.html)

### Inferences
- At 200 users with perhaps 3 devices each (about 600 sockets), even a pessimistic 64 KiB per connection is under 40 MB. Per-connection memory and WebSocket library throughput are irrelevant to the choice; pick on maintenance and ergonomics, which favours axum's built-in `ws`.
- permessage-deflate is the one real feature gap in the axum/tungstenite path. At this scale, skipping it is defensible: chat JSON frames are small, and compression costs memory per connection. If mobile bandwidth matters, alternatives are a compact encoding or a different WebSocket crate (yawc, fastwebsockets) behind a hyper upgrade.
- Fan-out pattern: the conventional design is one bounded `mpsc` per connection plus an in-process registry of channel-to-subscribers (or a single `tokio::sync::broadcast` with per-connection filtering). With 600 sockets, either works; the per-connection bounded mpsc gives explicit slow-consumer handling. This is design reasoning, not a sourced measurement.
- HTTP/2 matters mainly through the reverse proxy and for multiplexed REST calls; WebSocket-over-HTTP/2 is available but optional. WebTransport is unnecessary; SSE is a viable fallback (PocketBase uses it for realtime) but WebSocket covers all three client platforms.

### Gaps
- No published measurement of RSS per idle WebSocket for axum/tokio-tungstenite was found. Needs an in-project benchmark (open N idle sockets, diff RSS).
- Current status of permessage-deflate in tungstenite/tokio-tungstenite not confirmed (check snapview/tungstenite-rs releases).
- actix-web current version and maintenance status, fastwebsockets maintenance status, and axum HTTP throughput numbers (e.g. TechEmpower) were not researched in this session.

## Database: SQLite vs PostgreSQL, and Rust access layers

### Takeaway
SQLite in WAL mode comfortably exceeds this workload's write needs by several orders of magnitude and is the only option that meets the "single binary plus data directory" goal. Use rusqlite (0.38+; 0.40.1 seen on docs.rs) or sqlx 0.9 with a one-connection writer plus a read-only reader pool. Turso's Rust rewrite is still pre-1.0 and not production-ready.

### Cited Findings
- Single-row commit benchmark: WAL + `synchronous=NORMAL` about 63,849 commits/s with one reader; WAL + `synchronous=FULL` about 7,742/s; default rollback journal about 992/s. WAL+FULL fell below default mode at four readers **[search-snippet; member-only blog, hardware unknown]** — [levelup.gitconnected.com](https://levelup.gitconnected.com/sqlite-in-default-mode-starved-my-readers-and-wal-mode-had-its-own-trap-2f02d8b3dc82)
- Rust tuning progression: about 750 inserts/s with defaults, about 2,500/s after enabling WAL, about 25,000/s after adding `synchronous=NORMAL` **[search-snippet]** — [bnm3k blog](https://bnm3k.github.io/blog/sqlite-benchmarking-writes)
- Batched inserts (1,000-row batches): about 319,000 rows/s WAL+FULL, about 393,000 rows/s WAL+NORMAL **[search-snippet via aggregator]** — [benbjohnson/sqlite-bench](https://awesome.ecosyste.ms/api/v1/projects/github.com%2Fbenbjohnson%2Fsqlite-bench)
- Forward Email production config (Node, better-sqlite3): about 10,548 inserts/s, about 11,800/s with `wal_autocheckpoint=1000` **[search-snippet]** — [forwardemail/sqlite-benchmarks](https://github.com/forwardemail/sqlite-benchmarks)
- Access-layer overhead can dominate: through SQLAlchemy, throughput stayed at 3,000-3,800 rows/s across 11 pragma configurations **[search-snippet]** — [dev.to](https://dev.to/tanayk07/your-orm-is-the-bottleneck-11l2)
- In WAL mode with `synchronous=NORMAL`, commits do not sync the WAL; checkpoints are the sync point. `FULL` syncs the WAL on every commit **[search-snippet]** — [sqlite.org/wal.html](https://www.sqlite.org/wal.html)
- sqlx 0.9.0 was released with a changelog date of 2026-05-06; it adds smol and async-global-executor runtime support (async-std deprecated) and announces a repository transfer to a new GitHub organization. A 0.9.1 exists on docs.rs **[search-snippet]** — [SQLx 0.9.0 discussion](https://github.com/launchbadge/sqlx/discussions/4271)
- sqlx 0.9's SQLite driver is documented to let Cargo select a compatible `libsqlite3-sys` when used alongside rusqlite **[search-snippet]** — [sqlx 0.9.0 docs](https://docs.rs/crate/sqlx/latest)
- rusqlite 0.38.0 bumped bundled SQLCipher to 4.10.0 (SQLite 3.50.4) and disabled `u64`/`usize` `ToSql`/`FromSql` by default (breaking) **[search-snippet via aggregator]** — [newreleases.io rusqlite 0.38.0](https://newreleases.io/project/cargo/rusqlite/release/0.38.0)
- rusqlite 0.40.1 documentation exists on docs.rs (so 0.38 is not the latest); it includes a `backup` module wrapping the online backup API **[search-snippet; URL only]** — [rusqlite 0.40.1 backup module](https://docs.rs/rusqlite/0.40.1/rusqlite/backup/)
- Reader/writer split pattern in the wild: `sqlx-sqlite-conn-mgr` uses a write pool with `max_connections=1` (callers of `acquire_writer()` wait asynchronously) and a read pool opened with `read_only(true)`; koibumi-node does the same directly with sqlx **[search-snippet]** — [sqlx-sqlite-conn-mgr](https://docs.rs/crate/sqlx-sqlite-conn-mgr/0.8.6)
- Turso Database (the Rust rewrite): the official repository states libSQL is production-ready while Turso Database is not; the manual warns features may not work, may work incorrectly, or may panic, and that queries may return incorrect results; MVCC is experimental **[search-snippet]** — [tursodatabase/turso](https://github.com/tursodatabase/turso), [manual](https://github.com/tursodatabase/turso/blob/main/docs/manual.md)
- A Japanese guide dated 2026-10-16 reports Turso Database latest as v0.8.3 (2026-10-12), no 1.0 yet, libSQL in maintenance-only mode, and a Supabase acquisition announced 2026-10-02 **[search-snippet; single secondary source, acquisition claim NOT verified against a primary source]** — [issoh.co.jp](https://www.issoh.co.jp/md/tech/12088)
- STRICT tables enforce declared column types (available since SQLite 3.37) **[not opened]** — [sqlite.org/stricttables.html](https://www.sqlite.org/stricttables.html)
- Embedded-KV precedent: the Conduit family of Matrix homeservers (Tuwunel, continuwuity) use RocksDB as the only supported database **[search-snippet]** — [Tuwunel docs](https://matrix-construct.github.io/tuwunel/print.html)

### Inferences
- Workload sizing: 200 users sending even 50 messages/day each is 10,000 messages/day, about 0.1 writes/s average; a burst of 100 writes/s is still 250-600x below the lowest tuned single-row figure above (about 25,000/s). The single-writer limitation is a non-issue. "Web-scale" advice about Postgres for write concurrency does not apply.
- Reasonable pragma baseline to benchmark: `journal_mode=WAL`, `synchronous=NORMAL` (or `FULL` if losing the last few commits on power loss is unacceptable; the cited figures show FULL still gives thousands of commits/s), `foreign_keys=ON`, `busy_timeout` of a few seconds, plus STRICT tables. The specific `busy_timeout`/cache/mmap values are conventional practice, not sourced here.
- rusqlite vs sqlx: rusqlite is synchronous and exposes SQLite-specific APIs directly (backup API, FTS5 helpers, custom functions); it needs a dedicated writer thread or `spawn_blocking`. sqlx gives async plus compile-time-checked queries and built-in migrations, at the cost of an abstraction layer. Either supports the one-writer + N-readers split. For a SQLite-only project that wants the backup API and tight control, rusqlite on a writer thread is the leaner option; this is a judgement, not a measured result.
- PostgreSQL would add a second process, separate backup tooling and version upgrades, directly opposing the ops-simplicity requirement, for no benefit at this scale.
- Embedded KV stores (redb, fjall, RocksDB) would require hand-building secondary indexes, search and ad-hoc queries; they also lose the `sqlite3` CLI for inspection and repair. Not justified here.
- Turso Database and libSQL should be excluded as defaults: one is pre-1.0 by its own maintainers' statement, the other is reported as maintenance-only.

### Gaps
- diesel, sea-orm, tokio-rusqlite, deadpool-sqlite, refinery, rusqlite_migration: current versions and maintenance status not researched in this session.
- redb, fjall: current versions/benchmarks not researched.
- Exact latest rusqlite version and its bundled SQLite version not confirmed (0.40.1 seen only as a docs.rs URL).
- The Supabase/Turso acquisition claim rests on one secondary source.
- No benchmark found that combines an async Rust server, a single writer thread and realistic chat inserts with FTS triggers; must be measured in-project.

## Backup and replication for SQLite

### Takeaway
Litestream is actively developed (v0.5.21 released 15 December 2026) and is the standard continuous-backup sidecar; for a single-box deployment, `VACUUM INTO` or the online backup API (exposed by rusqlite) gives a built-in consistent snapshot with no extra process. LiteFS Cloud has been shut down and LiteFS is not the direction to bet on.

### Cited Findings
- Litestream latest releases: v0.5.21 (15 Dec), v0.5.20 (8 Dec), v0.5.19 (2 Dec), v0.5.18 (3 Nov), v0.5.17 (31 Aug) — the year is not shown on the page; given today's date these are read as 2026 — [Litestream releases](https://github.com/benbjohnson/litestream/releases)
- v0.5.21 adds a `litestream doctor` command (S3 region diagnosis), MCP tools for daemon control and restore previews, metrics for LTX files, `-exec` for restore follow mode, and still labels the SQLite VFS extension (read-only replica access) experimental. Upgrade note: S3 region handling now follows AWS SDK v2 precedence — [Litestream releases](https://github.com/benbjohnson/litestream/releases)
- v0.5.17-v0.5.20 items: restore of v0.3 WAL segments over 4 GB fixed; S3 throttling retries; validation metrics; TLS/CA config for S3 replicas; config from stdin; standalone S3 lease runner; self-healing L0 TXID gaps — [Litestream releases](https://github.com/benbjohnson/litestream/releases)
- Litestream v0.5.0 moved to the LTX format (ordered sets of pages instead of raw WAL segments), removed CGO, and cannot restore from old v0.3.x WAL segment files **[search-snippet]** — [Litestream v0.5.0 is Here](https://fly.io/blog/litestream-v050-is-here/)
- Litestream VFS (from v0.5.3) serves read-only queries straight from object storage, fetching pages on demand and polling for new LTX files; the docs recommend restore-to-local-disk for low-latency write-capable workloads **[search-snippet]** — [Litestream VFS docs](https://litestream.io/how-it-works/vfs/)
- `VACUUM INTO` is documented as an alternative to the backup API for backing up a live database; output is a compacted copy; the target must not exist or be empty; an interrupted run can leave an incomplete/corrupt output file; added in SQLite 3.27.0 **[search-snippet]** — [sqlite.org/lang_vacuum.html](https://sqlite.org/lang_vacuum.html)
- The Online Backup API is the original live-backup method; it uses fewer CPU cycles than `VACUUM INTO` and can run incrementally **[search-snippet]** — [sqlite.org/backup.html](https://sqlite.org/backup.html)
- `sqlite3_rsync ORIGIN REPLICA` makes the replica a consistent snapshot of a live origin, optionally over SSH; plain `rsync` can produce an inconsistent copy; both ends need `sqlite3_rsync`, and the bandwidth-efficient protocol requires 3.50.0+ on both sides **[search-snippet]** — [sqlite.org/rsync.html](https://www.sqlite.org/rsync.html)
- LiteFS Cloud was sunset by Fly.io (shutdown was postponed several months; a later forum reply says it happened); Fly pointed users to Litestream. The LiteFS docs page still calls LiteFS stable **[search-snippet]** — [Sunsetting LiteFS Cloud](https://community.fly.io/t/sunsetting-litefs-cloud/20829), [LiteFS docs](https://fly.io/docs/litefs/)
- continuwuity (RocksDB) exposes RocksDB's backup engine for online backups, i.e. reference servers build backup into the server **[search-snippet]** — [continuwuity docs](https://continuwuity.org/print)

### Inferences
- Recommended layering: (1) built-in admin command/endpoint that produces a consistent snapshot via `VACUUM INTO` or the backup API into the data directory, then the whole data directory (snapshot + attachments + config) is copied with ordinary tools; (2) optional Litestream sidecar for continuous off-box replication and point-in-time restore. Because the server must not require Litestream, it remains a single binary.
- Attachments: if blobs are stored content-addressed and immutable (write-once files named by hash), they can be backed up with plain `rsync`/`rclone`/restic at any time without consistency concerns; back up the database snapshot first, then blobs, so every referenced blob exists in the backup (extra unreferenced blobs are harmless).
- Restore procedure is then: stop server, place the snapshot DB file and blob directory, start server. With Litestream: `litestream restore` to a local file, then start. This should be a tested, scripted step in CI.
- LiteFS (FUSE-based multi-node replication) solves a problem (multi-region read replicas) this project does not have.

### Gaps
- LiteFS's actual development activity in 2026 not verified against its repository.
- Litestream restore-time and replication-lag numbers not found.
- No source found describing a combined DB + attachment backup procedure for a chat server; the ordering argument above is reasoning.

## Full-text search

### Takeaway
SQLite FTS5 is the fitting default: it lives in the same file and transaction as the messages. Mattermost's own documented thresholds for needing a dedicated search engine start around 2-2.5 million posts on Postgres, and Zulip runs on Postgres built-in FTS, so an embedded index is in line with prior art at this scale. No published FTS5 benchmark at 1-10 million rows was found; it must be measured.

### Cited Findings
- Mattermost: database search "starts to show performance degradation at around 2 million posts" (on a 32 GB RAM / 4 CPU server); Elasticsearch recommended above about 2.5 million posts and described as required above 5 million to avoid search and at-mention timeouts **[search-snippet]** — [Mattermost enterprise search](https://docs.mattermost.com/deployment-guide/scale/enterprise-search), [Elasticsearch setup](https://docs.mattermost.com/deployment-guide/scale/elasticsearch-setup)
- Zulip: default full-text search uses PostgreSQL's built-in FTS and supports English only; PGroonga is an optional integration for multi-language search including Japanese and Chinese; the search index for new messages is updated in the background after delivery **[search-snippet]** — [Zulip full-text search docs](https://zulip.readthedocs.io/en/latest/subsystems/full-text-search.html)
- Campfire (37signals/ONCE): a Rails blog post describes its SQLite FTS index callbacks as "lovingly lifted from Campfire", indicating Campfire maintains an FTS5 index from model callbacks **[search-snippet; secondary source, Campfire schema itself not read]** — [za.chari.as](https://za.chari.as/sqlite-full-text-search-in-rails)
- The Lounge (IRC web client) added an SQLite FTS index for message search, another chat-on-FTS precedent **[search-snippet]** — [thelounge PR #4767](https://www.github.com/thelounge/thelounge/pull/4767)
- FTS5 trigram measurement (SQLite 3.51.0, 50,000 Japanese sentences, warm cache): trigram `MATCH` about 2.56 ms vs 32.8 ms for `LIKE` on a plain table (about 13x); FTS5 database 17.6 MB vs 6.7 MB plain (about 2.6x). One setup, small corpus **[search-snippet]** — [issoh.co.jp FTS5 article](https://www.issoh.co.jp/tech/details/9314/)
- The trigram tokenizer cannot match queries shorter than three characters; the default `unicode61` tokenizer does not segment Japanese/CJK text **[search-snippet]** — [issoh.co.jp FTS5 article](https://www.issoh.co.jp/tech/details/9314/)
- FTS5 provides built-in `unicode61`, `ascii`, `porter` and `trigram` tokenizers, a `bm25()` ranking function, and external-content and contentless table modes **[not opened]** — [sqlite.org/fts5.html](https://sqlite.org/fts5.html)
- Tantivy: 0.27.0 is the newest version number found (release date unconfirmed); readers use little anonymous memory because index data is mmapped **[search-snippet]** — [tantivy docs](https://docsearch.algolia.com/mcp/docs/repo/quickwit-oss/tantivy), [tantivy ARCHITECTURE.md](https://docs.rs/crate/tantivy/0.19.2/source/ARCHITECTURE.md)
- Turso argues FTS5 has "caveats and shortcomings" and integrates Tantivy into its engine; this is a vendor position, not an independent measurement **[search-snippet]** — [Turso: Beyond FTS5](https://turso.tech/blog/beyond-fts5)

### Inferences
- A few million short chat messages is within the range where comparable products run on database-native search (Mattermost's degradation threshold is for Postgres `tsvector`/GIN on shared hardware, not FTS5, so it is only a rough analogue).
- Suggested FTS5 shape to prototype: an external-content FTS5 table over the messages table (avoids storing the text twice), kept in sync by triggers or by the writer in the same transaction; `unicode61 remove_diacritics 2` as the default tokenizer; `bm25()` blended with recency for ranking; filter by channel membership via join.
- CJK and substring search is the main weakness. Options: a second trigram FTS5 table (larger index, about 2.6x in the one measurement above, and no sub-3-character queries), or a custom tokenizer. Decide based on whether the user base needs CJK.
- Tantivy would give better relevance, stemming for many languages and faster queries at large scale, but adds a second on-disk index that must be kept consistent with the database and included in backup/restore. That cost is not justified at this scale; keep it as a documented escape hatch behind a search trait. Meilisearch/Elasticsearch violate the single-binary goal.

### Gaps
- No FTS5 latency or index-size benchmark at 1-10 million rows was found. Needs a synthetic-corpus benchmark early in the project.
- Campfire's actual FTS5 table definition (tokenizer, external-content or not) was not read from its source.
- No direct Tantivy vs FTS5 comparison on index size or RAM found.

## File and image storage

### Takeaway
Local-filesystem, content-addressed blob storage inside the data directory fits the ops goal; thumbnails can be generated in pure Rust with the `image` crate (with explicit decode limits) plus `fast_image_resize`. Format coverage for HEIC and safe-decoding practice need a dedicated follow-up.

### Cited Findings
- `fast_image_resize` (5.2.x on docs.rs, 5.3.0 packaged in Debian) publishes per-architecture benchmarks against the `image` crate, `resize` and libvips **[search-snippet]** — [fast_image_resize benchmarks](https://docs.rs/crate/fast_image_resize/5.2.2/source/benchmarks-wasm32.md), [Debian source](https://sources.debian.org/src/rust-fast-image-resize/5.3.0-1/benchmarks-arm64.md)
- An image-rs issue cites those benchmarks as showing `image`'s resize about 5x slower than libvips and fast_image_resize's fallback, and about 20x slower than fast_image_resize's AVX2 path (third-party reading of the tables; version-specific) **[search-snippet]** — [image-rs issue #2223](https://www.github.com/image-rs/image/issues/2223)
- The `image` crate has a `Limits` struct (max width, max height, max allocation); the default includes `max_alloc` of 512 MiB, and `no_limits()` disables all limits **[search-snippet]** — [image crate io/limits](https://docs.rs/image/0.25.1/image/io/index.html)
- Practice seen in another project: read the header first and reject images above a fixed pixel cap (64 MP) before full decode, because crafted headers can trigger multi-GB allocations **[search-snippet]** — [kreuzberg image_decode.rs](https://docs.rs/crate/kreuzberg/4.9.8/source/src/utils/image_decode.rs)
- Placeholder crates: `blurhash` 0.2.3 (pure Rust, optional `image` feature); `thumbhash` 0.1.0; `fast-thumbhash` 0.1.0 claims 12x speedup, perceptually but not bit-identical (self-reported) **[search-snippet]** — [blurhash](https://docs.rs/crate/blurhash/latest), [thumbhash](https://docs.rs/crate/thumbhash/latest/source/src/lib.rs), [fast-thumbhash](https://docs.rs/crate/fast-thumbhash/0.1.0)
- Stoat/Revolt uses a separate file server and an S3-compatible store for uploads **[search-snippet]** — [stoatchat/self-hosted](https://github.com/stoatchat/self-hosted)

### Inferences
- Content-addressed layout (`blobs/ab/cd/<sha256>`), write-once, with metadata rows in SQLite, gives free deduplication, immutable files (cacheable with `Cache-Control: immutable` and hash-derived ETags) and trivially safe file-level backup. An S3-compatible backend can sit behind the same trait later; it should not be in v1.
- Re-encoding every upload into server-generated thumbnails/previews also strips EXIF from derived images; stripping metadata from the original requires either re-encoding it or a metadata-rewrite step. Whether originals are preserved byte-for-byte is a product decision to raise in requirements (GPS EXIF leakage vs. fidelity).
- Set explicit `Limits` far below the 512 MiB default, cap pixel count before decode, run decode/resize on a blocking thread pool with a concurrency limit, and never serve user uploads from the app origin with a sniffable content type.
- Thumbnail CPU cost is irrelevant at 200 users; `fast_image_resize` is a cheap win but the plain `image` crate would also do. libvips bindings would break the static single-binary goal.

### Gaps
- HEIC (iPhone default) decoding in pure Rust, AVIF/WebP encode/decode support matrix in current `image` releases, current `image` crate version, EXIF-stripping crates, and range-request/static-serving crates (e.g. tower-http `ServeFile`) were not researched in this session. HEIC is likely to need client-side conversion or a C library; this is unverified.
- No sourced comparison of thumbhash vs blurhash quality/size.

## Auth

### Takeaway
Only version signals for webauthn-rs were gathered; the rest of this layer was not researched in this session and needs a follow-up pass.

### Cited Findings
- webauthn-rs: docs.rs shows 0.5.5 as latest, while Debian's tracker reports upstream 0.6.2 available; Debian packaged 0.5.5-1 (migrated to testing 2026-12-03). The sources conflict on the current version **[search-snippet]** — [webauthn-rs docs.rs](https://docs.rs/crate/webauthn-rs/latest); contradicted by [Debian tracker](https://tracker.debian.org/rust-webauthn-rs)

### Inferences
- For first-party web/iOS/Android clients talking to one server, opaque random session tokens stored hashed in SQLite (revocable per device, looked up per request at negligible cost) are simpler and safer than JWTs, whose main advantage (stateless verification across services) does not apply to a single-process server. This is design reasoning, not sourced.
- Invite-link onboarding, password + argon2id as baseline, with OIDC and passkeys as later additions behind the same session model, is a sensible v1 ordering; unsourced.

### Gaps
- argon2 (RustCrypto) current version and recommended parameters, `openidconnect` crate version/status, session-vs-JWT prior art in Mattermost/Zulip/Campfire, and invite-link designs were not researched.

## ID generation

### Takeaway
Only Discord's snowflake approach was confirmed in this session; the comparison of UUIDv7/ULID/per-channel sequences rests on reasoning and needs sourcing.

### Cited Findings
- Discord uses 64-bit snowflake IDs with the timestamp in the high bits, returned as strings in the HTTP API to avoid integer overflow in some languages; pagination uses `before`/`after` IDs with `limit`, and a snowflake can be synthesised from a timestamp to use as a pagination boundary **[search-snippet]** — [Discord API reference](https://docs.discord.com/developers/reference.md)
- Developers report Discord's paginated endpoints behave inconsistently (e.g. needing `after=0` to start) **[search-snippet]** — [discord-api-docs discussion #6789](https://github.com/discord/discord-api-docs/discussions/6789)

### Inferences
- With a single writer process, a monotonically increasing 64-bit integer is free: SQLite's `INTEGER PRIMARY KEY` rowid is the cheapest and most compact key, gives total order, and makes `WHERE id > ?` the sync cursor. Distributed-ID schemes (snowflake worker bits, UUIDv7, ULID) solve multi-writer coordination this server does not have, and 16-byte keys enlarge every index.
- A global server-assigned event sequence (or per-channel sequence) is the property that simplifies client sync ("give me everything after N"); time-ordered random IDs do not give gap detection. A client-generated idempotency key (UUID) on message send is still useful for retry de-duplication.
- 64-bit integers must be serialised as strings in JSON (or kept below 2^53) for JavaScript clients, as Discord does.

### Gaps
- No sources gathered on UUIDv7 vs ULID vs integer keys in SQLite (index size, insert locality), or on how Mattermost, Zulip, Slack or Matrix assign message IDs and sync cursors. Zulip's integer message IDs and event-queue model would be worth reading.

## API description and codegen

### Takeaway
utoipa (5.5.0 seen, OpenAPI 3.1, `utoipa-axum` bindings) is the most visible code-first OpenAPI option for axum; the rest of this question was not researched.

### Cited Findings
- utoipa's docs.rs "latest" page lists 5.5.0; it supports OpenAPI 3.1, is framework-agnostic, and provides `utoipa-axum` bindings that recognise path/query parameters and request/response bodies **[search-snippet; may not be the current release]** — [utoipa on docs.rs](https://docs.rs/crate/utoipa/latest), [juhaku/utoipa](https://github.com/juhaku/utoipa)

### Inferences
- Because three clients (TypeScript, Swift, Kotlin) must stay in sync with one server, a machine-readable contract checked in CI is worth more than the choice of generator. OpenAPI covers REST; WebSocket event payloads can be described as JSON Schema generated from the same Rust types (e.g. via `schemars`) and referenced from an AsyncAPI document or simply from the OpenAPI components section. Unsourced design reasoning.

### Gaps
- aide, dropshot, typeshare, specta, ts-rs, protobuf/Connect, AsyncAPI tooling, and the quality of Swift/Kotlin OpenAPI generators were not researched. utoipa's maintenance cadence in 2026 not checked.

## Push notifications from Rust

### Takeaway
The Rust push ecosystem is thin and slow-moving: `a2` (APNs) last published 0.10.0 in May 2024, `web-push` is at 0.11.0 (Feb 2025), and FCM HTTP v1 has several small, fragmented crates with no clear leader. Plan for thin in-house clients over `reqwest`/`hyper` as a fallback.

### Cited Findings
- `a2` (APNs): latest crates.io release found is 0.10.0, dated 2024-05-05; supports certificate and token (.p8) auth; requires Tokio 1.x. The reown (WalletConnect) fork's repo was last pushed April 2025 per an ecosyste.ms snapshot **[search-snippet]** — [a2 on lib.rs](https://lib.rs/crates/a2), [reown-com/a2 snapshot](https://awesome.ecosyste.ms/projects/github.com%2Freown-com%2Fa2)
- The a2 README warns the client must be reused: opening a connection per request risks Apple treating it as denial of service **[search-snippet]** — [a2 README](https://docs.rs/crate/a2/0.10.0/source/README.md)
- `web-push`: latest found 0.11.0, dated 2025-02-22 (previous 0.10.2); VAPID support; uses Mozilla's `ece` crate; needs OpenSSL to compile unless the vendored feature is used **[search-snippet]** — [web-push on lib.rs](https://lib.rs/crates/web-push), [web-push docs.rs](https://docs.rs/crate/web-push/latest)
- `web-push-native` (0.4.0) exists as an alternative Web Push implementation **[search-snippet; URL only]** — [web-push-native](https://docs.rs/web-push-native)
- FCM HTTP v1 crates found: `fcm_v1` 0.3.0 (last release 2023-04-22); `firebae-cm` 0.4.2; `fcm-rs` 0.2.0; `fcm_http1` 0.1.0; and `rj76/fcm-rust`, a fork rewritten for HTTP v1 that is installed from git rather than crates.io **[search-snippet]** — [fcm_v1](https://lib.rs/crates/fcm_v1), [firebae-cm](https://docs.rs/crate/firebae-cm/latest), [fcm-rs](https://docs.rs/crate/fcm-rs/latest/source/src/client.rs), [rj76/fcm-rust](https://github.com/rj76/fcm-rust)
- Stoat/Revolt runs push notifications as a separate service fed by RabbitMQ **[search-snippet]** — [stoatchat/self-hosted](https://github.com/stoatchat/self-hosted)

### Inferences
- APNs and FCM v1 are both "sign a JWT, POST JSON over HTTP/2" protocols. Given stale crates, writing roughly a few hundred lines per provider on top of `reqwest` + a JWT crate is a legitimate, more maintainable choice than depending on a crate last published in 2023-2024. `web-push`'s OpenSSL build dependency conflicts with a static musl/rustls build and deserves evaluation against `web-push-native`.
- Self-hosted push has a structural problem independent of crates: APNs/FCM credentials are tied to the app's publisher, so self-hosters of a shared App Store app cannot use their own keys. Mattermost solves this with a hosted push proxy. This is from prior knowledge, not sourced here, and should be raised as a requirements question.

### Gaps
- No 2026 release activity confirmed for any push crate; crates.io pages were not opened directly.
- Download counts and open-issue health not checked.
- Mattermost push-proxy and ntfy/UnifiedPush designs not researched.

## Observability and ops

### Takeaway
Not researched in this session beyond one relevant axum change; recommendations here are conventional practice and unsourced.

### Cited Findings
- In the unreleased axum changes, `tower-log` stops being a default feature and `axum::serve` gains hyper's default header-read timeout; `axum::serve(...).with_graceful_shutdown(...)` is the graceful-shutdown entry point — [axum CHANGELOG](https://github.com/tokio-rs/axum/blob/main/axum/CHANGELOG.md)
- PocketBase (ops-simplicity reference) can build without CGO by using the pure-Go `modernc.org/sqlite` driver, runs SQLite in WAL mode, and keeps everything in one data directory **[search-snippet; from README mirrors and reviews]** — [PocketBase README mirror](https://github.com/irshad/pocketbase), [OSTechnix review](https://ostechnix.com/pocketbase-single-file-go-backend/)

### Inferences
- Conventional stack (unsourced): `tracing` + `tracing-subscriber` JSON logs; a Prometheus text endpoint via `metrics` + `metrics-exporter-prometheus`; web client assets embedded with `rust-embed`; static musl build with `rustls` and bundled SQLite; TLS terminated by a reverse proxy (Caddy) by default with optional built-in ACME; config from one TOML file plus environment overrides. Each of these should be version-checked before adoption.
- Bundled SQLite (rusqlite `bundled` feature) keeps the binary self-contained and pins the SQLite version, which matters for FTS5 and `sqlite3_rsync` compatibility.

### Gaps
- Current versions/maintenance of tracing, metrics exporters, rust-embed, include_dir, rustls-acme/instant-acme; typical musl static binary sizes; musl allocator performance caveats (commonly mitigated with mimalloc/jemalloc) — none researched.

## Reference implementations

### Takeaway
The existing Rust chat servers split into two camps: multi-service stacks with external databases (Stoat/Revolt, Lemmy) and embedded-database single binaries (the Conduit family on RocksDB). None found pairs Rust with SQLite for team chat, so PocketBase and Campfire are the closest ops models.

### Cited Findings
- Stoat (formerly Revolt) backend: MongoDB for accounts/servers/messages, Redis for events and presence, RabbitMQ for internal messaging, S3-compatible storage for uploads; split into several Rust services (REST API, events WebSocket server, file server, proxy, scheduled tasks, push daemon). AGPL-3.0 **[search-snippet]** — [stoatchat/self-hosted](https://github.com/stoatchat/self-hosted), [revoltchat/backend](https://www.Github.com/revoltchat/backend)
- `revolt-database` 0.9.4 lists both `rocket ^0.5.1` and `axum ^0.7.5` as optional dependencies; which framework serves the production API today was not confirmed **[search-snippet]** — [revolt-database on docs.rs](https://docs.rs/crate/revolt-database/0.9.4)
- Tuwunel is described as the official successor to conduwuit; RocksDB is its only supported database; Conduit databases migrate in place on first boot. continuwuity is the community continuation of the archived conduwuit; described as a single stateful binary with an embedded database **[search-snippet]** — [matrix-construct/tuwunel](https://github.com/matrix-construct/tuwunel), [continuwuity](https://continuwuity.org/print)
- Lemmy: actix-web, Diesel with diesel-async and deadpool, PostgreSQL only; runs pending migrations at startup **[search-snippet]** — [lemmy_db_schema on docs.rs](https://docs.rs/crate/lemmy_db_schema/latest), [phiresky on Lemmy performance](https://phiresky.github.io/blog/2023/improving-lemmy-performance)
- PocketBase: single Go executable, embedded SQLite in WAL mode, realtime over Server-Sent Events, vertical scaling only; a claim of "10,000+ persistent realtime connections" on cheap VPSes appears in secondary sources without methodology **[search-snippet; unverified claim]** — [PocketBase README mirror](https://github.com/irshad/pocketbase), [dev.to review](https://dev.to/pickuma/pocketbase-review-a-backend-database-and-auth-in-one-go-binary-1jh4)

### Inferences
- Stoat is the counter-example for this project's goals: five-plus services and three stateful dependencies make backup and migration a multi-system exercise. Its split (API / events / files / push) is still a useful map of module boundaries inside one binary.
- The Conduit family shows a single Rust binary with an embedded store is viable for chat, and that "migrate in place on first boot" plus built-in online backup are expected features. Their RocksDB choice reflects Matrix's key-value-shaped, write-heavy federation workload, not this project's relational one.
- Running migrations automatically at startup (Lemmy, Tuwunel, PocketBase) is the common pattern for self-hosted servers and matches the single-binary goal.

### Gaps
- No "lessons learned" write-ups from these projects were read (e.g. Conduit's earlier SQLite/sled backends and why they were dropped; phiresky's Lemmy performance post was found but not read).
- No existing single-binary Rust + SQLite team chat server was identified; a targeted search (GitHub topics) was not performed.
- Campfire's architecture (Rails + SQLite, single container) was not read from primary sources in this session.

## Published benchmarks summary

### Takeaway
Usable published numbers exist for SQLite write throughput; none were found for Rust WebSocket memory per connection, axum request throughput, or FTS5 at millions of rows. Those three need in-project benchmarks from the first milestone.

### Cited Findings
- SQLite single-row commits: about 25,000/s (Rust, WAL+NORMAL) and about 63,849/s (WAL+NORMAL, one reader); about 7,742/s with WAL+FULL **[search-snippet]** — [bnm3k](https://bnm3k.github.io/blog/sqlite-benchmarking-writes), [levelup.gitconnected.com](https://levelup.gitconnected.com/sqlite-in-default-mode-starved-my-readers-and-wal-mode-had-its-own-trap-2f02d8b3dc82)
- SQLite batched inserts: 319,000-393,000 rows/s in 1,000-row transactions **[search-snippet]** — [sqlite-bench](https://awesome.ecosyste.ms/api/v1/projects/github.com%2Fbenbjohnson%2Fsqlite-bench)
- FTS5 trigram: about 2.56 ms per `MATCH` on 50,000 rows; index about 2.6x the plain table **[search-snippet]** — [issoh.co.jp](https://www.issoh.co.jp/tech/details/9314/)
- WebSocket memory (non-Rust): about 24-27 KB RSS/connection (Go, Centrifugo, 200k idle); 14-64 KiB/connection (Python `websockets`, without/with compression) **[search-snippet]** — [Centrifugo](https://centrifugal.dev/blog/2026/08/17/tuning-idle-connections), [websockets docs](https://websockets.readthedocs.io/en/16.0/topics/memory.html)
- WebSocket library throughput (self-reported micro-benchmark): tokio-tungstenite about 3x slower than fastwebsockets on 100k tiny messages **[search-snippet]** — [sockudo-ws README](https://docs.rs/crate/sockudo-ws/latest/source/README.md)
- Mattermost search degradation threshold: about 2 million posts on Postgres **[search-snippet]** — [Mattermost enterprise search](https://docs.mattermost.com/deployment-guide/scale/enterprise-search)

### Inferences
- Evidence-backed default stack: axum 0.8 + built-in WebSocket; SQLite (bundled, WAL, STRICT) via rusqlite or sqlx 0.9 with one writer and a read-only pool; FTS5 external-content index; content-addressed blobs on local disk; built-in snapshot (`VACUUM INTO`/backup API) plus optional Litestream 0.5.x; integer message IDs/sequence; utoipa for OpenAPI. The auth, push, codegen and observability layers have the weakest evidence in these notes and need a second research pass before being fixed.
- Project benchmarks to stand up at the first milestone: (1) RSS per idle and per active WebSocket; (2) message-send latency p50/p99 including FTS update and fan-out to N subscribers; (3) FTS5 query latency and index size at 1M and 10M synthetic messages for unicode61 and trigram; (4) backup and restore wall time at 1M messages plus 10 GB of blobs.

### Gaps
- axum/actix HTTP throughput numbers (TechEmpower or similar) were not gathered.
- All benchmark figures above come from search summaries of third-party posts with differing hardware; none were reproduced or read in full.
