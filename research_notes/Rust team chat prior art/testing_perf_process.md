# Development process, test automation and continuous performance testing for a small Rust team-chat server

Research date: 2026-12-18.

**Evidence legend (applies to every bullet):**
- **[V]** = verified this session against the cited page, the crates.io API or the GitHub releases API.
- **[S]** = seen only in a search-result summary this session (page not opened); treat as probably right, re-check before quoting.
- **[U]** = NOT verified this session; stated from the researcher's prior knowledge (cutoff mid-2026). The URL is the canonical place to check, not a page that was read. Do not present these as confirmed.

Version numbers marked [V] come from `crates.io/api/v1/crates/<name>` (max stable version, last-updated date) or `api.github.com/repos/<repo>/releases/latest`, queried 2026-12-18.

---

## 1. Performance regression testing in Rust and continuous benchmarking in CI

### Takeaway
Use two kinds of benchmark with different jobs: deterministic instruction-count benchmarks (Gungraun, the renamed iai-callgrind) as the hard PR gate because they are stable on shared CI runners, and wall-clock benchmarks (criterion or divan) plus the end-to-end load test as trend-tracked signals, gated only with statistical thresholds or on a dedicated quiet machine. Bencher (self-hostable, open source) or CodSpeed (hosted) supply the history, PR comments and alerting; for a tiny team a committed JSON baseline plus a script is a legitimate zero-dependency alternative.

### Cited Findings

**Harnesses**
- Gungraun is the successor to iai-callgrind: its README calls Iai-Callgrind its "predecessor", ships a migration guide, and credits the original idea to bheisler's `iai`. Current version 0.20.1; the `gungraun` crate was created 2025-08-02 (so the rename dates to roughly August 2025; no announcement post was found). [V] — [gungraun repo](https://github.com/gungraun/gungraun), [crates.io API](https://crates.io/api/v1/crates/gungraun)
- Gungraun runs each benchmark once under Valgrind (Callgrind, Cachegrind, DHAT, Memcheck) or Linux perf; reports instruction counts, estimated cycles and other metrics; README states it "can take accurate measurements with Valgrind even in virtualized CI environments" and aims to make results "comparable between different systems". It cannot run on Windows or on targets without Valgrind/Linux perf. [V] — [gungraun repo](https://github.com/gungraun/gungraun)
- The old `iai-callgrind` crate still exists on crates.io at 0.16.2 with a last-updated date of 2026-12-04, so it has not simply been frozen; which crate receives fixes should be checked before pinning. [V for the version/date, cause unknown] — [crates.io API](https://crates.io/api/v1/crates/iai-callgrind)
- rust-lang/compiler-builtins switched from `iai-callgrind`/`iai-callgrind-runner` to `gungraun`/`gungraun-runner`. [S] — [compiler-builtins PR 1033](https://github.com/rust-lang/compiler-builtins/pull/1033/files)
- criterion is at 0.8.2 (updated 2026-02-04); divan is at 0.1.21 with its last release on 2025-04-10, i.e. no release in ~20 months. [V] — [criterion](https://crates.io/api/v1/crates/criterion), [divan](https://crates.io/api/v1/crates/divan)
- Gungraun has built-in regression limits (fail the bench run when a metric grows beyond a configured percentage). [U] — the repo README fetched this session did not mention it; check [Gungraun guide](https://gungraun.github.io/gungraun/latest/html/)

**Why instruction counts**
- rustc-perf's rationale (Rust internals thread, 2019): instruction counts are "a high-quality proxy measurement for wall time", correlate highly with it and have low variance; cycles track wall time better but are high-variance. In one tiny-change test most instruction-count results were within ±0.2%, with outliers at +1.3%/−1.1%. Acknowledged blind spots: cache misses, branch mispredictions, slow instructions such as integer division. [S] — [internals.rust-lang.org thread](https://internals.rust-lang.org/t/what-is-perf-rust-lang-org-measuring-and-why-is-instructions-u-the-default/9815)
- Wall-time noise in that context was put at roughly 5%. [S] — same thread family; see also [Kobzol, "Exploring the Rust compiler benchmark suite"](https://kobzol.github.io/rust/rustc/2023/08/18/rustc-benchmark-suite.html)
- General write-up on why CI wall-clock benchmarks are unreliable and how Cachegrind-style counting helps. [S, title only] — [pythonspeed.com](https://pythonspeed.com/articles/consistent-benchmarking-in-ci)

**Tracking services**
- Bencher (v0.6.21, released 2026-12-18) is a continuous-benchmarking tool with a `bencher run` CLI, GitHub Action, PR comments via `--github-actions`, and adapters for Rust criterion/iai/libtest bench output; it lists Gungraun/Iai-Callgrind as supported. [V version; S features] — [bencher releases](https://api.github.com/repos/bencherdev/bencher/releases/latest), [Bencher docs](https://bencher.dev/docs/), [criterion-in-CI guide](https://bencher.dev/learn/track-in-ci/rust/criterion/)
- Bencher threshold tests: `percentage`, `z_score`, `t_test`, `log_normal`, `iqr`, `delta_iqr`, `static`, and `changepoint` (Changepoint is a paid "Bencher Plus" feature). z-score wants ">= 30" historical samples; "With a short history, a z-score understates the spread". Parameters: `--threshold-min-sample-size`, `--threshold-max-sample-size`, `--threshold-window`. CI is failed with `--error-on-alert`. A benchmark can be excluded from alerting with a `_bencher_ignore` name suffix. For a per-benchmark fixed limit the docs suggest a Percentage test with boundary and max sample size 1; `static` suits fixed ranges such as coverage. [V] — [Bencher thresholds](https://bencher.dev/docs/explanation/thresholds/)
- Bencher offers a "Bare Metal" runner product (appeared only as a nav link; details not read). [V that the link exists] — [Bencher thresholds page nav](https://bencher.dev/docs/explanation/thresholds/)
- CodSpeed: `cargo-codspeed` is at 6.2.0 (updated 2026-12-18); compat crates exist for criterion, divan and bencher (`codspeed-criterion-compat`, `codspeed-divan-compat`) that are no-ops outside CodSpeed; CI flow is `cargo codspeed build` then `cargo codspeed run` under `CodSpeedHQ/action`; modes include CPU simulation (instrumentation), wall time and memory. The "<1% variance" figure is the vendor's own claim with no methodology found. [V version; S the rest] — [codspeed-rust](https://github.com/codspeedhq/codspeed-rust), [CodSpeed divan docs](https://codspeed.io/docs/benchmarks/rust/divan)
- `benchmark-action/github-action-benchmark` is at v1.22.2 (2026-09-15); it stores results in a gh-pages branch and can alert/fail at a configured ratio. [V version; U behaviour] — [repo](https://github.com/benchmark-action/github-action-benchmark)

**How other projects do it**
- TigerBeetle publishes a "devhub" page for main-branch metrics and additionally a dashboard on nyrkio.com (change-point detection); coverage (kcov) was also added to DevHub. [S] — [devhub](https://tigerbeetle.github.io/tigerbeetle/), [TigerBeetle newsletter](https://tigerbeetle.com/newsletters/2025-09-12-august-in-tigerland)
- A FOSDEM 2026 talk ("continuous perf engineering") notes projects commonly run benchmarks daily in CI but nobody looks at the results. [S] — [FOSDEM transcript](https://ftp.fau.de/fosdem/2026/h1301/YNB7KR-continuous-perf-engineering.vtt)
- rustc-perf benchmarks every merged PR on dedicated hardware, uses `instructions:u` as the default metric and posts a perf summary on the PR. [U beyond the cited thread] — [perf.rust-lang.org](https://perf.rust-lang.org/), [rustc-perf](https://github.com/rust-lang/rustc-perf)
- Astral's ruff and uv use CodSpeed in CI. [U] — check [ruff on CodSpeed](https://codspeed.io/astral-sh/ruff)

### Inferences
- Recommended stack for this project: (a) Gungraun benches for hot pure-CPU paths (message serialisation, permission checks, markdown/emoji parsing, sync-diff computation), gated on PRs at something like +3–5% instructions; (b) a small criterion suite for local investigation only; (c) the end-to-end load test (section 2) as the number that actually matters, run on every merge to main with results stored over time.
- Divan's lack of a release since April 2025 is a maintenance risk signal; criterion (released 2026) or Gungraun are safer defaults. This is an inference from release dates, not a statement that divan is abandoned.
- Gungraun needs Valgrind, so it runs in Linux CI, not natively on the developer's macOS machine (the Gungraun page did not confirm macOS support). Plan for "bench gate runs in CI/Linux container; local runs are wall-clock".
- Instruction counts miss I/O, syscalls, lock contention and SQLite fsync cost — exactly what dominates a chat server. They are a guard against accidental CPU regressions, not a substitute for the load test.
- Shared GitHub runners: only gate on (i) instruction counts, (ii) deterministic counters (allocations per request, SQL statements per request, bytes per frame, binary size), and (iii) wall-clock comparisons done as base-vs-head in the same job with a wide margin. Absolute latency budgets belong on a fixed machine (a cheap dedicated VPS matching the target spec, or the owner's own box as a self-hosted runner).
- Self-hosted runner caveats: never attach one to a public repo that accepts fork PRs (arbitrary code execution); pin CPU governor, run one job at a time, and record hardware identity with each result so a hardware change does not look like a regression.
- With a few dozen benchmarks and a short history, Bencher's `percentage` test is the pragmatic start; move to `t_test`/`z_score` after ~30 samples.
- A no-service fallback is viable at this scale: commit `perf/baseline.json`, have `xtask perf` compare and fail, and update the baseline in the same PR with a justification line. It keeps the stack simple and makes perf changes reviewable in diffs.

### Gaps
- No primary source was read for how tokio, ripgrep, Zed or uv/ruff track performance over time; the Astral/rustc-perf bullets above are unverified.
- TigerBeetle's own description of its CI benchmarking trade-offs (matklad) was not located.
- No independent measurement of CodSpeed's or Gungraun's run-to-run variance on GitHub-hosted runners was found.
- Gungraun's macOS/aarch64 status and its regression-limit configuration were not confirmed.
- Current pricing/free-tier terms for Bencher Cloud and CodSpeed were not checked.

---

## 2. Load testing an HTTP + WebSocket chat workload

### Takeaway
No off-the-shelf tool models chat sync semantics well; Mattermost reached the same conclusion and wrote its own simulator. For this project, a small custom tokio load generator that reuses the server's own protocol types (and doubles as the protocol conformance client) is the best fit, with k6 as the ready-made option for scripted scenarios and oha for raw HTTP endpoint checks.

### Cited Findings

**Tools**
- k6 is at v2.4.0 (2026-11-12). `k6/websockets` is the recommended WebSocket module: it follows the WebSocket living-standard API and uses a global event loop, so "a single VU [can] have multiple concurrent connections". `k6/experimental/websockets` is deprecated in its favour; the legacy `k6/ws` module still exists with a per-connection local event loop. The docs page does not state the version in which `k6/websockets` graduated, and a "next" docs page still describes the API as not fully implemented. [V] — [k6 releases](https://api.github.com/repos/grafana/k6/releases/latest), [k6/websockets docs](https://grafana.com/docs/k6/latest/javascript-api/k6-websockets/), [k6/ws docs](https://grafana.com/docs/k6/latest/javascript-api/k6-ws/)
- Goose (Rust, Locust-inspired, reqwest-based) is at 0.19.3 (updated 2026-12-11). Its "WebSocket" feature is a controller for steering a running test (default port 5117), not a way to generate WebSocket load; no evidence was found that it can load-test WebSocket endpoints natively. [V version; S feature scope] — [goose crate](https://crates.io/api/v1/crates/goose), [goose docs.rs](https://docs.rs/goose/latest/src/goose/lib.rs.html), [book.goose.rs](https://book.goose.rs)
- oha (Rust HTTP load generator) is at 1.17.0 (2026-11-14). [V] — [oha crate](https://crates.io/api/v1/crates/oha)
- Gatling and Artillery both support WebSocket scenarios; wrk/bombardier are HTTP-only. [U] — [Gatling WebSocket docs](https://docs.gatling.io/reference/script/protocols/websocket/), [Artillery WebSocket engine](https://www.artillery.io/docs/reference/engines/websocket)

**Mattermost methodology**
- mattermost-load-test-ng (v1.33.0, 2026-10-02) is a set of Go tools that simulate real-world usage at HTTP and WebSocket level; Mattermost built it in preference to JMeter, Gatling and k6 "for better simulation and finer control". [V] — [releases](https://api.github.com/repos/mattermost/mattermost-load-test-ng/releases/latest), [Mattermost blog](https://developers.mattermost.com/blog/improving-performance-through-load-testing/)
- Each simulated user repeatedly picks an action at random weighted by a frequency table derived from server-side metrics and client telemetry; e.g. switching channel is twice as likely as creating a post and four times as likely as replying in a thread. [V] — [Mattermost blog](https://developers.mattermost.com/blog/improving-performance-through-load-testing/)
- Two test types: **bounded** (fixed user count; "particularly useful when running performance comparisons between two clusters/builds") and **unbounded** (ramp users until monitored metrics cross thresholds, back off, converge on an equilibrium = supported-user estimate). Example thresholds: 100 ms average request duration (blog), server P99 latency over 2 s (FAQ). Monitored: request duration average and percentiles, error rate, client timeout rate. [V] — [load-test-ng FAQ](https://github.com/mattermost/mattermost-load-test-ng/blob/master/docs/faq.md), [Mattermost blog](https://developers.mattermost.com/blog/improving-performance-through-load-testing/)
- Load-generator capacity: recommended maximum 2000 simulated users per agent on a c5.xlarge (4 vCPU, 8 GB); agents need raised file-descriptor limits. Run-to-run comparison is done via Grafana dashboard snapshots. [V] — [load-test-ng FAQ](https://github.com/mattermost/mattermost-load-test-ng/blob/master/docs/faq.md)
- The blog reports load testing also surfaced data races, crashes, deadlocks and memory leaks, not only slowness. [V] — [Mattermost blog](https://developers.mattermost.com/blog/improving-performance-through-load-testing/)

**Measurement pitfalls**
- In a 2026 Campfire benchmarking write-up the author publishes "socket numbers ... with the driver's own cost beside them" and notes fan-out tail latencies above 1,000 sockets partly measure the client, not the server. [V via page summary] — [Campfire, Measured](https://intertwingly.net/blog/2026/09/05/Campfire-Measured.html)
- PocketBase's official benchmarks run the generator on the same VPS as the server and note this "can slightly affect app performance". [S] — [pocketbase/benchmarks](https://github.com/pocketbase/benchmarks)
- Coordinated omission (closed-loop generators under-report tail latency when the server stalls) is the classic trap; open-model/constant-arrival-rate executors avoid it. [U] — [k6 open vs closed models](https://grafana.com/docs/k6/latest/using-k6/scenarios/concepts/open-vs-closed/)

### Inferences
- Build `loadgen` as a workspace crate (tokio + the project's own client/protocol crate). Benefits: same language as the server, shares wire types so it cannot drift, runs in `cargo test` as a bounded smoke scenario, and is trivially run by an AI agent. 200 users is far below where the generator itself becomes a bottleneck, so one process on the CI runner suffices. Adopt Mattermost's bounded/unbounded split: bounded-200 on every merge (regression comparison), unbounded "find the knee" weekly or before releases (headroom tracking; target headroom e.g. >=10x the 200-user design point).
- Workload model to script (weights to be tuned from real telemetry once it exists, as Mattermost does):
  - connected-idle: N sockets open, heartbeats only (measures RSS per connection and idle CPU);
  - steady chat: weighted actions — read/switch channel > post > thread reply > react > edit/delete; typing and presence chatter;
  - fan-out: one post into a channel with all 200 members connected (measures send-to-last-deliver);
  - reconnect storm: drop all sockets, everyone reconnects and resyncs within a few seconds (server restart/deploy scenario — the most likely real-world spike for a single-node system);
  - cold sync / history scroll: paginate back through a large channel;
  - search under write load;
  - image upload + thumbnail generation concurrent with chat (the likeliest memory spike);
  - soak: hours-long steady run watching RSS slope, fd count, WAL size.
- Metrics to record each run: send-to-deliver latency p50/p95/p99/max (timestamp embedded in payload, measured at receiving sockets); HTTP latency per endpoint class; error and timeout rates; server RSS (idle, per connection, peak), CPU seconds per 1,000 messages, fds; cold start to first successful request; reconnect-storm time-to-all-synced; binary size; DB bytes per 1,000 messages and WAL high-water mark; generator's own CPU (to detect a saturated client).
- Seed datasets as fixtures (e.g. "empty", "1 year of a 200-user team" ~ millions of messages) so search and history numbers reflect a grown database, not a fresh one.
- Use oha only for sanity checks on single endpoints; use k6 only if a non-Rust, shareable scenario script is wanted. Goose is a poor fit because the realtime path is the product.

### Gaps
- No Discord, Zulip or Matrix load-testing write-ups were retrieved this session.
- Mattermost's full action-frequency table is an image in the blog and was not extracted; the load-test-ng repo's `docs/` (coordinator, simulative controller) was not read beyond the FAQ.
- k6's exact graduation version for `k6/websockets` and its built-in `ws_*` metric names were not confirmed.

---

## 3. Concrete performance budgets and real-world reference numbers

### Takeaway
Hard published numbers for comparable systems are scarce and mostly vendor sizing guidance; the best anchors found are Campfire's official sizing (2,000 concurrent users on 1 GB / 1 CPU) and a 2026 third-party measurement of ~129 MB for 1,000 idle WebSockets in a compiled Campfire port versus 568 MB under Rails. A Rust server for 200 users should therefore budget tens of megabytes, not hundreds; the budgets below are the researcher's proposals, not measured facts.

### Cited Findings
- Campfire (37signals ONCE; v1.10.0; free, MIT) official sizing table: 2,000 concurrent users → 1 GB RAM / 1 CPU; 4,000 → 2 GB / 2 CPU; 6,000 → 2 GB / 4 CPU; 8,000 → 4 GB / 8 CPU. No derivation is given. [V, page text extracted directly] — [once.com/campfire](https://once.com/campfire)
  - Conflict: a search-engine snippet for the same page showed an older table (250 users → 2 GB / 1 CPU up to 10,000 → 64 GB / 32 CPU) and version 1.4.3. The live page on 2026-12-18 shows the figures above; the snippet appears to be a stale copy, and it shows 37signals revised the guidance by roughly an order of magnitude. — [once.com/campfire](https://once.com/campfire)
- Campfire uses SQLite with `default_transaction_mode: immediate` (single writer) and is tied to one machine by it. [S] — [Campfire on Spinel](https://intertwingly.net/blog/2026/08/25/Campfire-on-Spinel.html)
- Third-party measurement (Sam Ruby, Sept 2026, 6-core/12-thread box) comparing deployed Rails Campfire with a compiled "Roundhouse" binary of the same app: memory (PSS) 1,925 MB vs 164 MB; cold start to a page 4,524 ms vs 364 ms; 1,000 idle WebSockets: 0.010 cores for both, 568 MB vs 129 MB. [V via page summary by a small model; single source, re-read before quoting; other throughput figures on that page were ambiguous in the summary and are omitted] — [Campfire, Measured](https://intertwingly.net/blog/2026/09/05/Campfire-Measured.html)
- Mattermost example alert thresholds: 100 ms average request duration; P99 > 2 s treated as degradation. [V] — [Mattermost blog](https://developers.mattermost.com/blog/improving-performance-through-load-testing/), [load-test-ng FAQ](https://github.com/mattermost/mattermost-load-test-ng/blob/master/docs/faq.md)
- Ergo IRC (Go): the manual states a belief that it "should scale comfortably to 10,000 clients and 2,000 clients per channel" — a design goal, no memory figures published. [S] — [Ergo MANUAL.md](https://github.com/ergochat/ergo/blob/master/docs/MANUAL.md)
- PocketBase (Go + SQLite): official benchmark repo covers Hetzner CAX11 (2 vCPU, 4 GB) and CAX41; query performance differed little between them (I/O bound). A claim of "10,000+ persistent realtime connections" on a 2 vCPU / 4 GB VPS circulates in secondary sources but was not confirmed in PocketBase's own docs. [S; the 10k claim is unverified] — [pocketbase/benchmarks](https://github.com/pocketbase/benchmarks)
- Conduit (Rust Matrix homeserver): comparison sites give 70–100 MB idle RSS versus 800 MB–1 GB for Synapse; these are low-quality, mutually inconsistent sources (another says 20–100 MB). [S, weak] — [selfhosting.sh comparison](https://selfhosting.sh/compare/conduit-vs-synapse/)

### Inferences
Proposed starting budgets (researcher's proposal; calibrate after the walking skeleton exists, then ratchet — budgets only tighten unless an ADR says otherwise). Reference machine: 1 shared vCPU, 1 GB RAM, SSD.

| Metric | Proposed budget | Gate type |
|---|---|---|
| RSS, idle, fresh start | <= 30 MB | hard, CI |
| RSS, 200 connected idle users | <= 60 MB | hard, CI |
| RSS, 200 users steady chat incl. image uploads | <= 150 MB peak (fits 512 MB VPS with OS and page cache) | hard, CI |
| Incremental RSS per idle WebSocket | <= 50 KB | trend + hard at 2x |
| Idle CPU with 200 connected | < 1% of one core | trend |
| Send-to-deliver latency, same region, 200-member channel | p50 <= 10 ms, p99 <= 50 ms server-side | fixed-machine gate; relative gate on shared CI |
| REST read endpoints (channel list, history page of 50) | p99 <= 25 ms server-side | same |
| Message post (durable commit) | p99 <= 30 ms | same |
| Full-text search on 1M-message DB | p95 <= 100 ms | same |
| Reconnect storm, 200 clients | all resynced <= 5 s, zero errors | hard |
| Cold start to first served request | <= 200 ms (<= 1 s with 1M-message DB incl. migration check) | hard |
| Release binary size (stripped) | <= 20 MB | hard, deterministic |
| SQL statements per request (per endpoint) | fixed count, snapshot-tested | hard, deterministic |
| Allocations / bytes on wire per message event | snapshot or +5% | hard, deterministic |
| DB growth | <= ~1 KB per plain-text message including indexes and FTS | trend |
| Sustained throughput headroom | >= 10x expected peak (e.g. 200 msgs/s) with budgets held | weekly |

- Rationale: Campfire's guidance implies ~0.5 MB per concurrent user in Ruby; the compiled-port measurement implies ~130 KB per idle WebSocket including app baseline. A purpose-built Rust server should be well under both, so 200 users is a very light load and the budgets are about preventing bloat, not about achieving scale.
- Deterministic gates (binary size, query counts, allocations, wire bytes) are the highest-value CI gates because they never flake and catch the usual regressions (N+1 queries, payload bloat, dependency creep).
- Client-side budgets should exist too (web bundle size, time-to-interactive, app cold start) — see section 6.

### Gaps
- No measured RSS-per-connection or latency figures were found for Ergo, Conduit/continuwuity/tuwunel, PocketBase realtime, Zulip or Mattermost at 100–200 users.
- No source establishes what latency users perceive as "instant" for chat; the latency budgets are engineering judgement.
- The proposed numbers are untested against any prototype.

---

## 4. Server test strategy (Rust API server + SQLite + sync protocol)

### Takeaway
Put most of the weight on fast in-process integration tests that drive the real router against a real SQLite database through one `check`-style helper, add a small set of black-box tests against the real binary (protocol conformance, upgrade, backup/restore, crash), and use property tests for the sync protocol's invariants. Full deterministic simulation testing is disproportionate for a single-node SQLite server; a "DST-lite" discipline (injectable clock/RNG, seeded model-based tests) captures most of the value.

### Cited Findings

**Principles (matklad, "How to Test")**
- Test features at the boundary, not code: "Can you re-use the test suite if your entire software is replaced with an opaque neural network?" Introduce a `check` function that encapsulates the API under test so API changes touch one place. "Work hard on making adding new tests trivial." Keep tests fast by pushing I/O to the caller. Prefer data-driven and expect/snapshot tests; gate slow tests behind an environment variable and run them in CI; print per-test times; put automation checks (formatting, docs) into tests; use a merge bot so main is always green. [V] — [matklad, How to Test](https://matklad.github.io/2021/05/31/how-to-test.html)

**Tool versions (crates.io / GitHub, 2026-12-18)** [V]
- cargo-nextest 0.9.154 (2026-12-14) — [crate](https://crates.io/api/v1/crates/cargo-nextest), [nexte.st](https://nexte.st)
- insta 1.49.0 — [crate](https://crates.io/api/v1/crates/insta), [insta.rs](https://insta.rs)
- proptest 1.12.0; bolero 0.13.7 — [proptest](https://crates.io/api/v1/crates/proptest), [bolero](https://crates.io/api/v1/crates/bolero)
- turmoil 0.7.2 (2026-04-24); madsim 0.2.34 (last update 2025-10-11); shuttle 0.9.12; loom 0.7.3 — [turmoil](https://crates.io/api/v1/crates/turmoil), [madsim](https://crates.io/api/v1/crates/madsim), [shuttle](https://crates.io/api/v1/crates/shuttle), [loom](https://crates.io/api/v1/crates/loom)
- cargo-fuzz 0.13.2 — [crate](https://crates.io/api/v1/crates/cargo-fuzz)
- cargo-llvm-cov 0.9.4 — [crate](https://crates.io/api/v1/crates/cargo-llvm-cov)
- cargo-mutants 27.1.0 (2026-06-02) — [crate](https://crates.io/api/v1/crates/cargo-mutants)
- cargo-deny 0.22.3; cargo-audit 0.23.0; cargo-vet 0.10.5; cargo-semver-checks 0.52.0 — [cargo-deny](https://crates.io/api/v1/crates/cargo-deny), [cargo-audit](https://crates.io/api/v1/crates/cargo-audit), [cargo-vet](https://crates.io/api/v1/crates/cargo-vet), [cargo-semver-checks](https://crates.io/api/v1/crates/cargo-semver-checks)
- axum 0.8.9; rusqlite 0.44.0; sqlx 0.9.1 — [axum](https://crates.io/api/v1/crates/axum), [rusqlite](https://crates.io/api/v1/crates/rusqlite), [sqlx](https://crates.io/api/v1/crates/sqlx)

**Simulation testing**
- Turmoil (tokio-rs) gives deterministic execution by running multiple hosts in one thread with a simulated network controlled manually or by a seeded RNG; the README says "This is very experimental"; filesystem simulation is unstable behind a feature flag; an axum example exists in the repo. [S] — [turmoil repo](https://github.com/tokio-rs/turmoil)
- madsim has had no crates.io update since 2025-10-11. [V] — [madsim crate](https://crates.io/api/v1/crates/madsim)
- JetBrains RustRover 2026.1 added native cargo-nextest integration (signal that nextest is the mainstream runner). [S] — [JetBrains blog](https://blog.jetbrains.com/rust/2026/04/03/rustrover-2026-1-professional-testing-with-native-cargo-nextest-integration/)
- cargo-mutants appears on the Thoughtworks Technology Radar. [S] — [Thoughtworks Radar](https://www.thoughtworks.com/radar/tools/cargo-mutants)

**SQLite durability facts that tests must encode**
- Committed transactions survive an application crash (`kill -9`) "regardless of the synchronous setting or journal mode"; durability across power loss/OS crash depends on `synchronous`. In WAL mode, `synchronous=FULL` syncs the WAL after each commit; with `synchronous=NORMAL` a committed transaction "might roll back following a power loss or system crash" (database remains consistent). [S] — [sqlite.org WAL docs](https://www.sqlite.org/wal.html), [agwa.name, SQLite durability](https://www.agwa.name/blog/post/sqlite_durability)
- On macOS plain fsync does not force data to stable storage; SQLite's `fullfsync` pragma enables the real flush and is off by default. Some wrappers change the `synchronous` default when enabling WAL (reported for a popular Go driver; second-hand). [S] — [agwa.name](https://www.agwa.name/blog/post/sqlite_durability)

**Standard practice, not re-verified this session** [U]
- axum routers can be tested in-process with `tower::ServiceExt::oneshot` without binding a socket; WebSocket tests need a real listener (bind `127.0.0.1:0`) and a client such as tokio-tungstenite. — [axum testing example](https://github.com/tokio-rs/axum/tree/main/examples/testing), [axum testing-websockets example](https://github.com/tokio-rs/axum/tree/main/examples/testing-websockets)
- nextest runs each test in its own process, supports retries/flaky detection, per-test timeouts, JUnit output, and `--partition` for CI sharding and archive/reuse of builds. — [nexte.st](https://nexte.st)
- cargo-llvm-cov integrates with nextest (`cargo llvm-cov nextest`). — [cargo-llvm-cov repo](https://github.com/taiki-e/cargo-llvm-cov)
- cargo-mutants supports `--in-diff` to mutate only lines changed in a PR. — [mutants.rs](https://mutants.rs)
- SQLite online backup API / `VACUUM INTO` produce a consistent snapshot of a live database; `PRAGMA integrity_check` and `PRAGMA foreign_key_check` validate one. — [sqlite.org backup](https://www.sqlite.org/backup.html), [sqlite.org VACUUM INTO](https://www.sqlite.org/lang_vacuum.html)
- FoundationDB/TigerBeetle/Antithesis-style DST and the sled "simulation testing for the rest of us" argument. — [sled simulation guide](https://sled.rs/simulation.html), [TigerBeetle VOPR docs](https://github.com/tigerbeetle/tigerbeetle/blob/main/docs/internals/vopr.md), [Antithesis DST primer](https://antithesis.com/docs/resources/deterministic_simulation_testing/)

### Inferences

Proposed layered suite (fast to slow):

| Layer | What | Tools | When |
|---|---|---|---|
| L0 static | fmt, clippy `-D warnings`, cargo-deny (advisories, licences, bans, duplicate deps), MSRV pinned via `rust-toolchain.toml` | rustfmt, clippy, cargo-deny | every PR, < 1 min |
| L1 unit/property | pure logic: permission rules, markdown/emoji/mention parsing, ID/cursor encoding, sync diffing | std tests, proptest, insta | every PR |
| L2 in-process API | real router + real SQLite (fresh DB per test) driven via a `TestApp`/`check` helper; includes auth, pagination, search, uploads; snapshot JSON responses with redactions; assert SQL statement count per request | axum `oneshot`, insta, nextest | every PR; target whole L0–L2 < 60–90 s |
| L3 realtime/protocol | server on ephemeral port, N scripted WebSocket clients; conformance suite (section 5); model-based property test of sync | tokio-tungstenite, proptest | every PR |
| L4 black-box binary | start the release binary: upgrade-from-every-version, backup/restore round trip, kill -9 chaos, bounded load test with budgets, cold-start time, binary size | xtask + loadgen | every merge to main (or PR label) |
| L5 scheduled | fuzzing, mutation testing, soak, unbounded load, `cargo audit` on a cron, dependency updates | cargo-fuzz, cargo-mutants | nightly/weekly |

- **SQLite per test**: prefer a temp-file DB in WAL mode per test over `:memory:` — production uses WAL and multiple connections, and in-memory DBs behave differently with connection pools (each connection gets its own DB unless shared-cache is used). Build the migrated template DB once and copy the file per test to keep setup at microseconds.
- **Sync-protocol invariant tests (highest-value property tests)**: generate random interleavings of operations (post, edit, delete, react, join/leave, read-marker) and client disconnect/reconnect points; assert that every client's state after catch-up equals the server's canonical state, with no gaps, no duplicates and monotonically increasing sequence numbers. This is the cheap form of DST and targets the bug class that actually hurts chat apps (missed/duplicated messages after reconnect).
- **DST verdict**: not worth full turmoil/madsim adoption for v1. The system is one process and one SQLite file; there is no distributed consensus to verify, turmoil labels itself experimental, and madsim looks stale. Do adopt the cheap preconditions now because retrofitting is expensive: inject clock and RNG (no `SystemTime::now()`/`thread_rng()` in domain code), keep the core as a deterministic state machine with I/O at the edges, log the seed on failure. loom/shuttle only if hand-written lock-free or tricky concurrent structures appear — avoid writing those.
- **Fuzzing**: worth it narrowly — WebSocket frame/JSON message decoding, markdown/mention parser, query-string/search-syntax parsing, and above all image handling (decode, resize, EXIF strip) since it processes untrusted bytes; also enforce decoded-pixel and file-size limits and test for decompression bombs. Run short (e.g. 60 s per target) smoke fuzzing in PR CI from a committed corpus and longer runs nightly. bolero lets one harness serve as both property test and fuzz target.
- **Migration tests**: commit a small fixture DB (or SQL dump) for every released schema version; a test upgrades each to head and asserts (a) schema equals a freshly created head schema (snapshot of `sqlite_schema`), (b) `integrity_check` and `foreign_key_check` pass, (c) data invariants hold. Migrations are forward-only; rollback = restore backup, which is why the backup test matters. Also time the migration on the large seeded DB and budget it.
- **Backup/restore round trip (L4)**: under live write load, take a backup with the documented procedure, restore into a new data dir, start the server, compare a logical digest (row counts + content hashes per table, plus attachment file hashes) against the snapshot point. This turns the "simple to back up and migrate" requirement into an executable test.
- **Chaos/durability (L4)**: loop — writer clients record every acknowledged message ID; `kill -9` the server at a random moment; restart; assert every acknowledged message is present, `integrity_check` passes, and startup time is within budget. Per the SQLite facts above this must pass under any `synchronous` setting; power-loss durability cannot be tested this way, so the `synchronous` choice (FULL vs NORMAL) should be an explicit ADR with its latency cost measured by the load test. Add a disk-full test (small tmpfs) and a "WAL does not grow without bound under continuous readers" check.
- **Coverage and mutation**: use cargo-llvm-cov as a report and a ratchet (never drops), not as a target number; run cargo-mutants on changed lines or weekly on core crates (permissions, sync) to find assertions that do not actually assert — particularly relevant when tests are agent-written.
- **Dependency hygiene**: cargo-deny on every PR is sufficient; cargo-vet is heavyweight for a tiny team (skip, or import others' audits only). A dependency-count/duplicate-version check doubles as a lightweight-ness guard.
- **Flake policy**: zero tolerance; nextest retries may be used to detect and label flakes but a flaky test is a bug to fix or delete within days. Tests must never sleep on wall-clock time — use tokio paused time or await explicit events.

### Gaps
- No experience reports were found weighing turmoil for a small single-node service; the "not worth it" verdict is the researcher's judgement.
- The standard-practice bullets marked [U] (axum oneshot, nextest partitioning, cargo-mutants `--in-diff`, backup API) were not re-verified against current docs.
- fly.io/Litestream material on SQLite durability and replication was not retrieved.
- Whether cargo-mutants 27.x changed defaults relative to earlier documentation was not checked.

---

## 5. API contract testing, sync-protocol conformance and compatibility policy

### Takeaway
Keep one machine-readable contract checked into the repo (OpenAPI for REST, plus a schema and a written spec for the WebSocket protocol), fail CI on breaking diffs with oasdiff, fuzz the implementation against the spec with Schemathesis, and make a language-neutral conformance suite the shared truth for server and all three clients. For slow-updating mobile clients, copy Zulip's integer "feature level" scheme with additive-only changes and deprecated aliases.

### Cited Findings
- oasdiff is at v1.46.0 (2026-12-16) and now lives at `oasdiff/oasdiff` (formerly `tufin/oasdiff`). It detects 100+ kinds of breaking change at ERR/WARN/INFO levels; `oasdiff breaking base.yaml head.yaml --fail-on ERR` exits 1 on definite breaking changes; output as JSON/YAML/Markdown/HTML; the base spec is taken from the target branch (checkout with `fetch-depth: 0`). [V version and repo location; S features] — [oasdiff releases](https://api.github.com/repos/oasdiff/oasdiff/releases/latest), [oasdiff repo](https://github.com/oasdiff/oasdiff), [breaking-changes doc](https://github.com/tufin/oasdiff/blob/v1.10.16/BREAKING-CHANGES.md)
- Schemathesis is at v4.36.3 (2026-12-17); it generates property-based requests from an OpenAPI spec to find spec-versus-implementation mismatches and server errors, complementing spec diffing. [V version; S/U behaviour] — [schemathesis releases](https://api.github.com/repos/schemathesis/schemathesis/releases/latest), [schemathesis docs](https://schemathesis.readthedocs.io)
- utoipa (code-first OpenAPI generation via derive macros) is at 6.0.0 (2026-09-22); aide (code-first, axum-integrated) is at 0.15.1 (2026-04-14). [V] — [utoipa](https://crates.io/api/v1/crates/utoipa), [aide](https://crates.io/api/v1/crates/aide)
- Zulip's compatibility mechanism: an integer `zulip_feature_level` returned by `GET /server_settings` and `POST /register`; the API changelog is organised by feature level and is "designed to make it possible to write API clients, such as the Zulip mobile and terminal apps, that work with a wide range of Zulip server versions". Renames keep the old field as a deprecated alias (e.g. `realm_uri` → `realm_url` at levels 257–258). Feature levels are now in the ~490–510 range. [S, consistent across many mirrors of the official page] — [Zulip API changelog](https://zulip.com/api/changelog)
- AsyncAPI is the OpenAPI analogue for event/WebSocket APIs. [U] — [asyncapi.com](https://www.asyncapi.com/)

### Inferences
- **Source of truth**: for an agent-heavy tiny team, code-first generation (utoipa or aide) with the generated `openapi.json` committed to the repo is the lowest-friction option that still gives "spec-first" review: a test regenerates the spec and fails if it differs from the committed file, so every API change shows up as a reviewable diff, oasdiff judges it, and client codegen consumes the committed file. Pure hand-written-spec-first is also workable but needs a conformance check in the other direction (Schemathesis) to stop drift. Either way the rule is: the committed spec changes in the same PR as the behaviour, and the spec diff is reviewed first.
- **WebSocket protocol**: OpenAPI does not cover it. Define message types in one Rust crate, derive JSON Schema from them (committed, diffed in CI), and write a short prose spec for the semantics that schemas cannot express (ordering, sequence numbers, resume/replay window, heartbeats, backpressure, error codes). AsyncAPI is optional documentation sugar; the schemas and conformance suite carry the weight.
- **Conformance suite**: a directory of language-neutral scenario files (e.g. JSON/YAML transcripts: connect, authenticate, expect hello, send X, expect events Y in order, disconnect, resume from seq N, expect replay). The Rust runner executes them against the server binary; each client's protocol layer (TypeScript, Swift, Kotlin) replays the same transcripts against a fake server built from the same files. This gives contract tests shared by four codebases without Pact-style infrastructure. Scenarios to include: resume after gap, resume beyond retention (forces full resync), duplicate delivery idempotency, unknown event type ignored, unknown field ignored, auth expiry mid-stream, slow consumer handling.
- **Compatibility policy** (mobile apps lag by weeks to months, and store review delays fixes): additive-only changes within a major API version; clients must ignore unknown fields and unknown event types (tested in each client); server exposes an integer feature level and a minimum supported client level, and can return a distinct "upgrade required" error; deprecations keep aliases for a stated window (e.g. N months or N releases); CI runs the conformance suite of the previous released clients' protocol level against the head server (and ideally the oldest supported app build's E2E smoke test). Because server and clients share one repo and one small user base, a single `/api/v1` prefix plus feature levels is enough — avoid per-endpoint versioning.
- Pact/consumer-driven contract brokers are overkill here: one team owns every consumer.

### Gaps
- No primary source was read comparing utoipa and aide as of late 2026 (maintenance health, axum 0.8 support quality); the choice needs a short spike.
- Schemathesis's current support for stateful/link-based testing and auth flows was not checked.
- No public example of a shared WebSocket conformance suite across Swift/Kotlin/TypeScript clients was found; the design above is the researcher's proposal.
- Matrix's Complement/sytest conformance suites would be relevant prior art but were not researched.

---

## 6. Client test automation overview (web, iOS, Android)

### Takeaway
Keep the pyramid bottom-heavy in every client (protocol/state logic tested without UI against the shared conformance transcripts), and limit true end-to-end UI tests to a handful of critical flows run against the real server binary: Playwright for web, Maestro for cross-platform mobile smoke flows, native XCUITest/Compose tests only where needed.

### Cited Findings
- Playwright is at v1.66.1 (2026-12-18). [V] — [playwright releases](https://api.github.com/repos/microsoft/playwright/releases/latest)
- Maestro CLI is at 2.14.0 (2026-12-14); flows are YAML, cover iOS and Android from one definition, and run black-box outside the app process. Comparisons (mostly vendor or aggregator sources) say native in-process frameworks (Espresso, XCUITest) are faster and more stable, Maestro is easiest to adopt; Maestro Cloud is the paid route to large-scale parallelism. A common recommendation is native tests for depth and Maestro for cross-platform smoke flows. [V version; S comparison, sources of mixed quality] — [Maestro releases](https://api.github.com/repos/mobile-dev-inc/Maestro/releases/latest), [testguild comparison](https://testguild.com/tools/maestro-vs-espresso), [InfoQ on Maestro](https://infoq.com/articles/building-mobile-test-automation-maestro)
- Lighthouse CI is at v0.18.0 (2026-12-17) and supports assertion budgets on Lighthouse metrics in CI. [V version; U behaviour] — [lighthouse-ci releases](https://api.github.com/repos/GoogleChrome/lighthouse-ci/releases/latest)
- Playwright provides `toHaveScreenshot` visual comparisons and a `webServer` config to launch the system under test; Android Jetpack Macrobenchmark measures startup and frame timing and generates Baseline Profiles; XCTest offers `XCTMetric`-based performance tests (`XCTApplicationLaunchMetric`, memory, CPU) with baselines. [U] — [Playwright snapshots](https://playwright.dev/docs/test-snapshots), [Macrobenchmark](https://developer.android.com/topic/performance/benchmarking/macrobenchmark-overview), [XCTest performance tests](https://developer.apple.com/documentation/xctest/performance-tests)

### Inferences
- E2E harness: one `xtask e2e` that builds the server, starts it on an ephemeral port with a temp data dir and a seeded fixture, exports the URL, runs the client suite, and tears down. The server's fast cold start (budgeted in section 3) makes a fresh server per test file realistic, removing shared-state flakiness.
- Web: Playwright with two browser contexts in one test is the natural way to assert realtime delivery (user A posts, user B sees it without reload). Keep to ~10–20 critical journeys (login, post, thread reply, reaction, upload image, search, DM, reconnect after offline). Add bundle-size and Lighthouse CI budgets as deterministic perf gates; use visual regression sparingly (a few stable screens, single OS/browser in a container) because font/antialiasing diffs cause false alarms.
- Mobile: iOS simulators require macOS runners, which are the slowest and most expensive CI minutes — run Maestro smoke flows on merge to main or nightly rather than on every PR; Android emulator flows can run on Linux runners with KVM. Unit-test view models/state reducers heavily so UI tests can stay few.
- Mobile perf: track app cold-start time and scroll jank on the message list (Macrobenchmark on Android, XCTest metrics on iOS) on a schedule against a fixed device/simulator; emulator numbers are only good for relative trends.
- The biggest client-testing lever is architectural: a thin, well-specified sync layer per client tested against the shared transcripts, since sync bugs (not layout bugs) are what lose user trust in a chat app.

### Gaps
- No current data on GitHub Actions macOS runner cost/speed or on Maestro's flake rate in CI was gathered.
- Client technology choices (native vs cross-platform) are another researcher's scope; recommendations here assume native or near-native clients and need revisiting if a shared-code framework is chosen.
- Behaviour bullets marked [U] were not re-verified against current docs.

---

## 7. Development process for a tiny team working with AI coding agents

### Takeaway
Use a lightweight docs-as-code process: requirements → short design docs and ADRs → executable contract (OpenAPI + protocol schemas + conformance scenarios) → vertical slices on trunk, with one local command that runs the same gates as CI and a definition of done that includes performance budgets. The agent instruction file (AGENTS.md/CLAUDE.md) should be short and specific: exact commands, hard rules, and how to validate work.

### Cited Findings

**Agent instruction files**
- AGENTS.md is a plain-Markdown convention for telling coding agents how to build, test and safely change a project; guidance stresses concrete commands and limits over generic advice ("Write clean code," "be helpful," "follow best practices" add tokens and zero signal). Example of a useful rule: tell agents to use `make build` rather than `go build` because the Makefile supplies required flags. [S] — [AAIF, Writing an effective AGENTS.md](https://aaif.io/blog/writing-an-effective-agents-md), [Addy Osmani, AGENTS.md lesson](https://addyosmani.com/agents/15-agents-md/)
- Evidence on benefit is mixed: the AAIF post cites a study with 28.64% lower median runtime and 16.58% fewer median output tokens with AGENTS.md, and also cites research concluding context files should contain only information not already discoverable in the repository and should be evaluated before adoption. Behaviour differs between agent tools. [S; underlying studies not read] — [AAIF post](https://aaif.io/blog/writing-an-effective-agents-md)
- cargo-mutants itself ships an AGENTS.md in its repo (example of the convention in a Rust project). [S] — [cargo-mutants on docs.rs](https://docs.rs/crate/cargo-mutants/latest/source/AGENTS.md)

**Release and CI tooling versions (2026-12-18)** [V]
- release-plz 0.5.0 (updated 2026-12-03) — [crate](https://crates.io/api/v1/crates/release-plz)
- cargo-dist 0.34.0 (2026-11-02); the project is now named `dist` ("formerly known as cargo-dist") under axodotdev — [crate](https://crates.io/api/v1/crates/cargo-dist), [README](https://raw.githubusercontent.com/axodotdev/cargo-dist/main/README.md)
- sccache 0.21.0; Swatinem/rust-cache v2.9.3 (2026-10-20) — [sccache](https://crates.io/api/v1/crates/sccache), [rust-cache releases](https://api.github.com/repos/Swatinem/rust-cache/releases/latest)

**Process references**
- matklad: keep main always green with a merge bot that tests the merge commit; put project automation checks into the test suite. [V] — [How to Test](https://matklad.github.io/2021/05/31/how-to-test.html)
- ADRs: short numbered records with Context / Decision / Status / Consequences, stored in the repo, superseded rather than edited (Nygard, 2011). [U] — [Nygard, Documenting Architecture Decisions](https://cognitect.com/blog/2011/11/15/documenting-architecture-decisions), [adr.github.io](https://adr.github.io/)
- Trunk-based development: short-lived branches merged at least daily, feature flags for incomplete work. [U] — [trunkbaseddevelopment.com](https://trunkbaseddevelopment.com/)
- release-plz opens release PRs with version bumps and changelogs derived from conventional commits; `dist` generates CI that builds and uploads release binaries/installers. [U beyond the search summary] — [release-plz docs](https://release-plz.dev/), [dist book](https://axodotdev.github.io/cargo-dist/book)
- cargo xtask pattern (project automation as a Rust binary in the workspace) and `just` as a command runner. [U] — [cargo-xtask](https://github.com/matklad/cargo-xtask), [just](https://github.com/casey/just)

### Inferences

**Artifacts (all in the repo, reviewed like code)**
- `docs/requirements.md` (numbered requirements incl. non-functional budgets) → `docs/design/*.md` (one page per subsystem: data model, sync protocol, auth, media, search, backup) → `docs/adr/NNNN-title.md` for every decision that would be expensive to reverse (SQLite settings, ID scheme, protocol framing, client stack, `synchronous` mode) → `api/openapi.json`, `api/ws-schema/`, `api/conformance/` → `perf/budgets.toml` + `perf/baseline.json`.
- Budgets and the contract are data files so that changing them is a visible diff requiring an explicit justification (and, for loosening a budget, an ADR).

**Workflow per slice**
1. Write/adjust the spec delta (requirement ID, API/protocol diff, conformance scenario, budget impact).
2. Add failing tests at the boundary (L2/L3 and a conformance scenario).
3. Implement server, then clients, behind the same contract.
4. Run `just ci` (identical to CI); update snapshots/baselines deliberately.
5. Small PR to trunk; squash-merge; main always releasable.
- Start with a **walking skeleton**: login → open socket → post message → second client receives it, end to end across server and all three clients, with CI, the load test, budgets, backup/restore test and release packaging all wired up before any feature breadth. Every performance and operability gate then exists from week one and each later slice (threads, reactions, uploads, search, DMs, group messages) is measured as a delta.

**Definition of done (checklist)**
- Requirement and spec updated; ADR added if a significant decision was made.
- Boundary tests and, where protocol-visible, a conformance scenario added; property test extended if a sync invariant is touched.
- `just ci` green: fmt, clippy, tests, cargo-deny, spec-in-sync check, oasdiff no unapproved breaking change, deterministic perf gates (binary size, query counts, instruction counts).
- Bounded load test within budgets on main; any budget change justified in the PR.
- Migration (if any) covered by upgrade test; backup/restore round trip still green.
- Feature level bumped and changelog entry written when the API changed; client compatibility considered.
- No new dependency without a one-line justification (weight, maintenance, licence).

**CI design (keep PR feedback under ~5 minutes for the server)**
- Path-filtered jobs per component (server, web, ios, android) in one monorepo, e.g. `server/` (cargo workspace: `core`, `api-types`, `server`, `loadgen`, `xtask`), `clients/web`, `clients/ios`, `clients/android`, `api/`, `docs/`, `perf/`.
- Rust caching with Swatinem/rust-cache (simplest) or sccache; nextest with a CI profile; split into a fast lane (L0–L3) and a slower lane (L4) that runs on merge; nightly lane for L5 and mobile E2E.
- One task runner as the only interface (`just` recipes delegating to `cargo xtask` for anything non-trivial) so humans, agents and CI all run exactly the same commands.
- Conventional commits + release-plz for versioning/changelog and `dist` (or a plain cross-compile job) for static musl binaries; a release is blocked unless the L4 lane (upgrade, backup, chaos, load) is green on the tagged commit. Whether release-plz fits a non-crates.io binary project should be checked; a simple tag-driven release workflow is an acceptable substitute.

**Working with AI agents (guardrails)**
- Keep AGENTS.md/CLAUDE.md short: exact commands (`just ci`, `just test <filter>`, `just perf`), repo map, hard rules, and "how to prove your change works". Put long-form knowledge in `docs/` and link to it.
- Hard rules worth stating: never weaken, delete or skip a failing test to get green; never loosen a budget or accept a snapshot/baseline change without calling it out in the PR description; spec and conformance scenario change before implementation; no new dependencies without justification; no `unsafe`, no wall-clock sleeps in tests, no direct `SystemTime::now()` in domain code; migrations are append-only.
- Make the rules mechanical wherever possible (lints, `deny.toml`, snapshot review via `cargo insta review`, a CI check that fails when budget/baseline files change without a marker in the PR) because instructions alone are advisory and tool behaviour varies.
- Agents are strong at producing tests that mirror the implementation; counter this with tests written from the spec before the code, property tests with independently stated invariants, mutation testing on core crates, and human review focused on the spec diff, the test names/assertions and the perf report rather than on every implementation line.
- Fast, deterministic, single-command feedback is the main productivity lever for agents: the same properties (hermetic tests, ephemeral server, seeded fixtures, no flakes) that make CI trustworthy make agent loops reliable.

**Heavyweight practices to skip for now**
- Full deterministic simulation frameworks; cargo-vet audits; consumer-driven contract brokers; device-farm matrix testing; multi-environment staging pipelines; coverage percentage targets; GitFlow/release branches; per-endpoint API versioning.

### Gaps
- No primary sources were read on design-doc/ADR practice, trunk-based development, vertical slicing or walking skeletons this session; those bullets are standard practice stated from prior knowledge.
- The cited AGENTS.md effectiveness studies were not read directly; figures come via a secondary post.
- release-plz's suitability for an application (not library) workspace and its 0.5.0 feature set were not checked.
- No verified examples were collected of comparable small teams publishing their agent-centric process with outcomes.

---

## 8. Operational testability (backup, upgrade, chaos)

### Takeaway
Treat the operations promises — simple backup, restore, migrate, upgrade — as automated black-box tests against the release binary that run on every merge; they are cheap at this scale and directly protect the "simple to migrate, back up and maintain" requirement.

### Cited Findings
- SQLite: committed transactions survive application crashes regardless of `synchronous`/journal mode; power-loss durability in WAL mode requires `synchronous=FULL` (WAL synced at each commit), while `NORMAL` may lose the most recent commits on power loss without corrupting the database. [S] — [sqlite.org WAL](https://www.sqlite.org/wal.html), [agwa.name](https://www.agwa.name/blog/post/sqlite_durability)
- A historical WAL corruption bug under carefully timed power loss on filesystems with out-of-order writes was fixed by syncing the WAL header on restart (ticket ff5be73dee). [S] — [SQLite ticket](https://sqlite.org/src/info/ff5be73dee)
- macOS fsync is weaker than Linux fsync unless `fullfsync` is enabled. [S] — [agwa.name](https://www.agwa.name/blog/post/sqlite_durability)
- Mattermost advises never load-testing production: clone the setup, since load agents create users, posts and channels. [V] — [load-test-ng FAQ](https://github.com/mattermost/mattermost-load-test-ng/blob/master/docs/faq.md)
- Campfire's benchmark harness records how a process died (exit codes 139/134) as part of results. [V via page summary] — [Campfire, Measured](https://intertwingly.net/blog/2026/09/05/Campfire-Measured.html)

### Inferences
- Automated drills (all in the L4 lane, each a few seconds): (1) backup under write load → restore → digest compare; (2) upgrade from each released version's fixture data dir to head, then run a smoke scenario; (3) kill -9 loop with acknowledged-write verification and integrity check; (4) "move to a new machine" test = copy data dir (or restore backup) to a new path/host config and start; (5) disk-full and read-only-filesystem behaviour (fail safely, no corruption, clear error); (6) restart under load → reconnect storm within budget; (7) attachments directory and database stay consistent after crash (no orphan rows pointing at missing files beyond a defined tolerance).
- Record crash signature (exit code/signal) and startup-recovery time as metrics.
- Document the durability stance explicitly: with `synchronous=NORMAL` a power cut can lose the last moments of acknowledged messages; with `FULL` every post pays an fsync. At 200 users the write rate is tiny, so `FULL` is probably affordable — the load test should measure the difference and an ADR should record the choice.
- Because developer machines are macOS and production is Linux, durability and performance tests of record must run on Linux.

### Gaps
- No write-ups were retrieved on Litestream/LiteFS-style continuous replication or on fly.io's SQLite durability findings; relevant if point-in-time recovery is wanted.
- Power-loss testing (as opposed to process kill) needs fault-injecting block devices (dm-flakey/LazyFS-style); whether that is worthwhile here was not researched.
