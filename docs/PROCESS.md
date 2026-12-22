# Postmatter — Development Process

Status: **Draft 1** · 2026-12-18

How Postmatter gets built: what order, what "done" means, and how performance
and correctness are checked on every change. Tool choices here come from the
prior-art research (`reports/Rust team chat prior art.md`); where the research
could not verify something, it is listed under "To confirm by spike" (§9) and
not treated as settled.

---

## 1. Principles

1. **Spec first.** A requirement ID (`REQUIREMENTS.md`) and, for anything
   architectural, an ADR exist before code. The API spec is committed and is
   the contract between server and clients.
2. **Walking skeleton before breadth.** The thinnest end-to-end path — browser →
   WebSocket → server → SQLite → other browser — is built first, together with
   its CI, load test, perf budgets and release build. Features are then added
   as vertical slices through that skeleton.
3. **Measure from commit one.** Performance budgets are tests. A slice is not
   done until its budget is measured and gated.
4. **Deterministic gates, noisy trends.** Things that fail a PR must be
   reproducible on shared CI runners (instruction counts, sizes, query counts).
   Wall-clock latency is tracked as a trend and gated only on dedicated hardware.
5. **Small, reversible steps.** Trunk-based, short-lived branches, small PRs,
   `main` always releasable.
6. **Secure by construction.** Every ADR has a mandatory "Security
   considerations" section; every slice is checked against the threat model
   (`docs/THREAT-MODEL.md`). `unsafe` is forbidden, new dependencies and new
   network-reachable surface need a recorded justification, and security
   properties are asserted by tests like any other requirement.
7. **Boring operations.** Backup, restore, upgrade and crash recovery are
   exercised by automated tests, never left as a manual procedure.

---

## 2. Milestones

Each milestone ends with a tagged build that meets its budgets.

| | Milestone | Outcome |
|---|---|---|
| **M0** | Foundations & spikes | Repo, CI, ADRs for the core decisions (§8), walking skeleton: one hard-coded channel, send a text message between two browsers. Load generator and perf gates running. Budgets in `REQUIREMENTS.md` §5 confirmed or corrected with real numbers. |
| **M1** | **MVP** | Per `REQUIREMENTS.md` §1.3: accounts (minimal), public channels, text messages, history, reconnect/resume, local cache, the designed web UI. Deployed and used daily. |
| **M2** | Conversations complete | Private channels, DMs, group messages, unread state and mentions, edit/delete, typing. |
| **M3** | Threads, reactions, emoji | Thread model + thread unreads, reactions, custom emoji. |
| **M4** | Images & search | Uploads, thumbnails, full-text search and filters, quick switcher. |
| **M5** | Operations | Backup/restore command, upgrade tests from every tagged version, export, admin UI/CLI, metrics. (Basic crash-safety tests exist from M0.) |
| **M6** | Mobile | iOS and Android clients, push notifications. Client-technology ADR is decided at the start of M6 with a spike, but the API decisions mobile depends on (§8) are made in M0. |
| **v1** | Hardening | Soak tests, security review, docs, compatibility policy in force. |

Order after M1 can change; the rule that every milestone is a shippable
vertical slice does not.

---

## 3. Workflow for a change

1. **Pick a slice** tied to requirement IDs. If it changes the API, protocol,
   schema or a dependency of consequence, write or update an ADR first.
2. **Update the spec** (OpenAPI for HTTP, JSON Schema for realtime events) and
   regenerate client types.
3. **Write the failing tests**: conformance test for the protocol behaviour,
   plus a perf measurement if the slice has a budget.
4. **Implement** server and client together until the slice works end to end.
5. **Run `just check`** locally — the same gates as CI.
6. **Open a small PR** and pass the merge gate below.
7. **Merge to `main`**, which builds a release artifact and updates perf history.

### The merge gate

Every change reaches `main` through a pull request — no direct pushes, for
humans or agents, enforced by branch protection. A PR merges only when all
three of these hold:

1. **Automated tests pass (GitHub Actions or Forgejo Actions).** The PR pipeline in §7: static
   checks, unit/integration/conformance tests, security tests, the wire-level
   E2E suite with real clients (§5.1), and performance gates. Required status
   checks; no bypass.
2. **LLM review is complete.** An automated reviewer reads the diff against
   `REQUIREMENTS.md`, the ADRs and the threat model and posts findings on the
   PR: correctness bugs, missing tests for the requirement IDs touched,
   security issues (new surface, authorisation gaps, unsafe input handling),
   and performance risks. Findings must be fixed or explicitly answered; the
   review re-runs on each push. The reviewer is advisory on judgement calls
   and never approves or merges by itself.
3. **A human acknowledges.** A person approves the PR after seeing the test
   results, the perf/bandwidth/memory deltas and the LLM review. Changes that
   were written by an AI agent are never merged on agent or LLM approval alone.

Changes to CI workflows, branch protection, budgets, the threat model or the
unauthenticated-route allow-list are called out in the PR title and need the
human to acknowledge that specifically.

### Definition of done

- [ ] Requirement IDs referenced in tests (T-1)
- [ ] Spec updated; breaking-change check passes or the break is versioned
- [ ] Unit + conformance + (if UI) end-to-end tests added and green
- [ ] Authorisation test for every new endpoint/event (S-2)
- [ ] Threat model reviewed: new input, endpoint, stored data or dependency is
      listed there with its mitigation; unauthenticated surface unchanged or
      changed by ADR (S-17)
- [ ] No `unsafe`; no new native component or crate with `unsafe` or assembly
      without an ADR; changed counts reviewed (S-16)
- [ ] Perf budget measured; no regression beyond threshold
- [ ] Schema change has a migration and a migration test
- [ ] No new dependency without a licence/audit pass and a one-line justification
- [ ] Docs/ADR updated; changelog entry

---

## 4. Repository layout

One repository, one Cargo workspace:

```text
crates/
  protocol/     API + event types; single source of truth, generates the spec
  client-core/  shared Rust client library: sync, local cache, send queue (C-10)
  server/       the binary: HTTP, WebSocket, storage, embedded web assets
  loadgen/      load generator and latency probe, reuses `protocol`
  conformance/  black-box protocol test suite, runs against a server binary
web/            web client
ios/ android/   (from M6)
spec/           committed OpenAPI + event schemas (generated, diffed in CI)
docs/           REQUIREMENTS.md, PROCESS.md, adr/NNNN-title.md
bench/          perf baselines and the reference-dataset generator
justfile        every task: check, test, bench, load, e2e, release
```

`AGENTS.md`/`CLAUDE.md` at the root states the rules in this document briefly
for AI coding agents: run `just check` before claiming done, never loosen a
budget or delete a test to get green, never add `unsafe` or an unauthenticated
endpoint, reference requirement IDs, keep PRs small.

Every crate starts with `#![forbid(unsafe_code)]`; a CI check fails if any
first-party crate lacks it.

---

## 5. Test strategy

Layers, cheapest first. Layers 1–4 run on every PR and must fit in the
10-minute budget (T-7).

| # | Layer | What | Tools |
|---|---|---|---|
| 1 | Static | Format, lints, `forbid(unsafe_code)` presence, dependency licence/advisory/source audit, unsafe and non-Rust footprint of the dependency tree, spec breaking-change diff, list of unauthenticated routes diffed against an allow-list | rustfmt, clippy, cargo-deny, `just footprint` (ADR 0004), oasdiff |
| 2 | Unit & property | Pure logic: ordering, pagination cursors, Markdown subset, permission rules. Property tests for sync invariants (see below). | cargo-nextest, proptest, insta snapshots |
| 3 | Integration | Server in-process against a real temporary SQLite file per test; every endpoint incl. authorisation; migrations from every tagged schema version | nextest |
| 4 | Conformance & E2E | Black-box suite against the real binary over HTTP + WebSocket; web E2E in real browsers against the same binary | `conformance` crate, Playwright, Schemathesis (spec-driven fuzz of the HTTP API) |
| 4b | Security | Authorisation matrix (every endpoint × every role/membership); cookie attributes and security headers; CSRF and WebSocket `Origin` rejection; rate limits; account-enumeration uniformity; passkey ceremony misuse (replayed/expired challenge, wrong origin); recovery-link single use; data-directory permissions; at-rest files contain no plaintext | `conformance` crate, Playwright (virtual authenticator) |
| 5 | Operational | kill -9 during writes then verify no acknowledged message lost; backup → restore round trip; upgrade from each release | scripted in `conformance`, run on merge |
| 6 | Scheduled | Fuzzing of every parser reachable before authentication, then of Markdown and (later) image decoding; multi-hour soak with memory-growth check; mutation testing sample | cargo-fuzz, loadgen, cargo-mutants — nightly/weekly |

### 5.1 Wire-level end-to-end environment

A disposable test environment, started by one command (`just e2e`) locally
and in Actions, in which **real clients chat with each other over the wire**
through a real server binary:

- **What runs:** the release server binary with a fresh encrypted data
  directory behind real TLS; two or more real clients — the web client in
  real browsers (Playwright; passkeys via a virtual authenticator), the
  `client-core` library as a headless client, and from M6 the iOS and Android
  apps in simulator/emulator. Clients of different kinds are mixed in one
  scenario (browser sends, headless client and phone receive).
- **What it tests:** every user-visible feature as a multi-client scenario —
  A sends, B sees it live; B reconnects after a drop and converges; ordering,
  history, and later threads, reactions, uploads, search, unreads,
  notifications. Each scenario references its requirement IDs.
- **Network conditions:** scenarios run on a clean link and under injected
  latency, loss, bandwidth caps and disconnects (network emulation in the
  environment), because lossless resume (C-5) only means something on a bad
  network.
- **What it measures, on every run:**
  - *Latency* — send→visible on the sender, send→visible on each receiver,
    connect/resume time, conversation-switch time; p50/p99.
  - *Bandwidth* — bytes on the wire per scenario and per message in each
    direction, idle bytes per connection per minute, initial-sync and
    resume payload sizes (captured at the socket/proxy, so framing and TLS
    overhead are included).
  - *Memory* — server RSS (idle, peak) and client memory (browser heap /
    app footprint) at fixed points in each scenario.
  - Results are stored with the perf history (§6.4), posted as a delta on the
    PR, and compared against budgets in `REQUIREMENTS.md` §5.

The conformance suite (layer 4) tests the protocol black-box; this
environment tests the product as users run it. Both are required checks.

**Sync invariants** get special attention, because lossless reconnect (C-5) is
the hardest correctness property in the system. A model-based property test
drives random sequences of send / disconnect / reconnect / resume / server
restart against the real server and asserts that every client converges to the
server's history with no gaps, duplicates or reordering. Clock and randomness
are injectable in the server so these tests are deterministic. Full
deterministic-simulation frameworks are judged not worth their cost for a
single-node SQLite server.

Mobile (M6): the iOS and Android apps join the wire-level environment above
(Maestro is the candidate driver), plus each platform's native unit tests.

### 5.2 Security testing techniques

Security is tested continuously, with several independent techniques so that
one tool's blind spot is covered by another:

| Technique | Applied to | When |
|---|---|---|
| **Coverage-guided fuzzing** (cargo-fuzz/libFuzzer; corpus kept in the repo, crashes become regression tests) | Every parser and decoder: HTTP-level request bodies, WebSocket frames and events, the Markdown subset, WebAuthn messages, config, export/import, later images | Short run on each PR for touched targets; long runs nightly |
| **Structure-aware / stateful protocol fuzzing** | Random valid-and-invalid sequences of API calls and socket events from authenticated and unauthenticated peers; asserts no panic, no authorisation leak, invariants hold | Nightly; short smoke on PR |
| **Property-based and model-based tests** | Authorisation rules, sync invariants, pagination, ordering | Every PR |
| **Spec-driven API fuzzing** (Schemathesis) | Every documented HTTP endpoint | Every PR |
| **Authorisation matrix** | Every endpoint and event × every role and membership state; generated, so a new endpoint without a rule fails | Every PR |
| **Dynamic scanning of the running server** (web-app scanner baseline; TLS configuration scan incl. post-quantum key exchange; header/cookie/CSP assertions) | The wire-level environment | On merge; nightly |
| **Static analysis** | clippy with a strict deny list (incl. panicking operations in request paths), `forbid(unsafe_code)`, code-scanning (CodeQL or equivalent) for Rust and the web client | Every PR |
| **Dependency and supply chain** | Advisories, licences, sources (cargo-deny); 14-day wait for new crate versions (ADR 0004); unsafe/non-Rust footprint; SBOM and build provenance for releases; Actions pinned by commit SHA with least-privilege tokens; secret scanning | Every PR / release |
| **Resource-exhaustion tests** | Slow clients, oversized and deeply nested inputs, connection floods, decompression/zip-style bombs, email-sending abuse | On merge |
| **Crash and fault injection** | kill -9, disk full, corrupted/truncated files, wrong or missing storage key | On merge |
| **Mutation testing** on security-critical modules (auth, sessions, authorisation) | Checks the tests would actually catch a broken check | Weekly |
| **LLM security review** | Each PR diff, against the threat model (part of the merge gate) | Every PR |
| **Independent review** | External penetration test / audit of auth, crypto usage and the protocol | Before v1 |

A coordinated-disclosure policy (`SECURITY.md`) exists from the first public
release.

---

## 6. Performance process

### 6.1 Three kinds of measurement

| Kind | Gate? | Where | Examples |
|---|---|---|---|
| **Deterministic counters** | Hard PR gate | Any CI runner | Instruction counts for hot paths (send, fan-out, history page, resume); SQL statements per request; allocations per message; release binary size; web bundle size |
| **Load-test latency & memory** | Hard gate on dedicated hardware; trend elsewhere | A fixed reference machine matching REQUIREMENTS §5 | p50/p99 send→deliver, RSS at 400 idle connections, idle CPU, cold start, throughput at budget |
| **Client-perceived** | Gate on size and lab metrics; trend for timings | CI browsers | Bundle size, warm/cold load to interactive, conversation-switch time, long-task/jank count during scripted scroll |

Instruction-count benchmarking (Gungraun, the successor to iai-callgrind;
Linux/Valgrind) is the candidate for the first row because it is stable on
noisy shared runners. Wall-clock microbenchmarks (criterion) are for local
investigation, not gating.

### 6.2 Load generator

A purpose-built `loadgen` crate rather than an off-the-shelf tool: it shares
the `protocol` types, speaks the real WebSocket protocol, and measures
send→deliver latency end to end. (Research found Goose does not generate
WebSocket load; k6 can, but would duplicate protocol logic in JavaScript.)

Workload model, following Mattermost's load-test approach — simulated users
with a weighted action table:

- **Idle-connected**: 400 connections, heartbeat only → memory and idle CPU
- **Steady chat**: reference message rate with realistic channel skew → latency
- **Burst**: 200 msg/s into one busy channel → fan-out and write path
- **Reconnect storm**: all clients drop and resume at once → resume path
- **History scroll**: paginated reads against the 5 M-message reference dataset

Two modes: *bounded* (fixed load, compare builds — used in CI) and *unbounded*
(ramp until a budget breaks — finds capacity, run before each milestone tag).

### 6.3 Reference dataset and hardware

`bench/` contains a seeded generator for the reference dataset (200 users, 500
channels, 5 M messages). Budgets are only meaningful against it; small-database
numbers are not accepted as evidence. The reference machine is one small,
fixed VPS or equivalent cgroup-limited runner (1 vCPU, 1 GB).

### 6.4 Tracking and rules

- Results from every merge to `main` are stored and charted (Bencher,
  self-hostable, is the candidate), with threshold alerts failing the PR.
- A budget is loosened only by a PR that edits `REQUIREMENTS.md` §5 with the
  reason. Tightening after an improvement is encouraged (ratchet).
- Every milestone tag gets a short perf report: budgets vs. measured, capacity
  found by the unbounded run.

---

## 7. CI and releases

- Pipelines run in GitHub Actions or Forgejo Actions (forge not yet chosen).
  To stay portable, workflows are thin: every step calls a `just` recipe, so
  the same commands run locally and on either forge, and only
  forge-neutral workflow syntax and self-contained actions are used. If
  Forgejo is chosen, runners are self-hosted, which also gives the fixed
  reference machine for latency gates (§6.3); the merge gate (required
  checks, LLM review comment, human approval) maps onto Forgejo's branch
  protection the same way. Workflows are least-privilege, pin
  third-party actions by commit SHA, and never expose secrets to PRs from forks.
- **PR pipeline (≤ 10 min):** layers 1–4b, the wire-level E2E suite (web +
  headless clients) with latency/bandwidth/memory deltas, PR-sized fuzz runs,
  deterministic perf gates, web bundle budget, and the LLM review. Rust build caching; nextest for parallel test execution.
- **Merge pipeline:** layer 5, bounded load test on the reference machine,
  perf history upload, release artifacts (static Linux x86-64 + arm64 binary,
  container image).
- **Scheduled:** layer 6.
- **Releases:** tagged from `main`; changelog from conventional commits. Every
  tag's data directory fixture is kept for future upgrade tests (O-5).
- **Compatibility:** clients send an integer protocol/feature level (Zulip's
  scheme); the server declares the minimum it supports. The spec diff check
  fails any unversioned breaking change (O-12).

---

## 8. Decisions to record as ADRs in M0

Each gets a one-page ADR in `docs/adr/` (context, decision, consequences),
written before the code that depends on it. Research-backed leading option in
brackets; none is final until its ADR is accepted.

1. Storage engine and access pattern [SQLite, WAL, one writer + read pool]
2. Durability setting — `synchronous=FULL` vs `NORMAL`, with the latency cost
   measured (WAL needs FULL to survive power loss) — measured provisionally
   in [`spikes/send-path.md`](spikes/send-path.md); the ADR must also cover
   WAL checkpointing, which sets the latency tail in both modes
3. Message identity and ordering [server-assigned monotonic sequence;
   client-generated ID for idempotent send]
4. Sync protocol [REST for commands/history; one WebSocket: snapshot, then
   typed events with a resumable sequence; full resnapshot when too far behind]
5. Conversation model [one table/type for channel, private, DM, group]
6. Thread and read-state model, designed together even though threads ship in M3
7. API style, spec generation and client codegen
8. Web client framework and local cache — measured provisionally in
   [`spikes/web-framework.md`](spikes/web-framework.md)
9. Auth: passkeys only + email recovery (decided); ADR covers the WebAuthn
   library, recovery flow, session token and cookie design, WebSocket auth
10. HTTP/WebSocket framework [axum]
11. Push notification architecture (decide shape in M0, build in M6)
12. Client architecture: shared Rust `client-core` (decided); ADR covers
    whether the web client uses it as WebAssembly or implements the protocol
    in TypeScript, measured against the web budgets — measured provisionally
    in [`spikes/wasm-core.md`](spikes/wasm-core.md)
13. Client UI technology over `client-core` — open (platform-native, Slint,
    other); spike judged on native feel and performance (C-11)
14. Cryptography policy: TLS configuration with hybrid post-quantum key
    exchange, crypto provider, algorithm agility, artifact signing
15. Encryption at rest: mechanism for database, attachments and backups; key
    management; measured latency cost — database part measured provisionally in
    [`spikes/encrypted-sqlite.md`](spikes/encrypted-sqlite.md)
16. Non-Rust and `unsafe` exceptions: which C/asm components are accepted
    (storage engine, TLS crypto provider) and why no pure-Rust option suffices
    — baseline measured provisionally in
    [`spikes/dependency-audit.md`](spikes/dependency-audit.md)
17. Exposed surface: the allow-list of unauthenticated routes, local-only
    admin/metrics socket, process sandboxing
18. TLS termination: in-process vs a reverse proxy in front (affects the
    non-Rust exception list and the post-quantum provider choice)
19. Native-client sign-in when the server domain is user-chosen (system
    browser hand-off; needed before M6, shape noted in M0)

---

## 9. To confirm by spike (research could not verify)

- Memory per idle WebSocket connection in the chosen framework — measured
  provisionally in [`spikes/ws-memory.md`](spikes/ws-memory.md): P-SRV-7 is
  realistic only with a tuned read buffer. Rerun on the reference machine.
- SQLite FTS5 latency and index size at 1–10 M messages — no public figure
  found; measure before M4.
- Gungraun vs iai-callgrind: which crate is receiving fixes; macOS support.
- OpenAPI generation crate (utoipa vs aide) — short comparison spike.
- Whether WebSocket compression is available and worth its memory cost —
  not available: tungstenite has none ([`spikes/ws-memory.md`](spikes/ws-memory.md)).
- Cost of at-rest encryption on the write and search paths, and how it
  interacts with full-text search and continuous replication — measured
  provisionally in [`spikes/encrypted-sqlite.md`](spikes/encrypted-sqlite.md):
  small on reads, longer checkpoint stalls on writes, transparent to
  full-text search; Litestream does not work.
- Whether a pure-Rust TLS crypto provider with post-quantum key exchange is
  mature enough, or the C/asm provider must be an accepted exception.
- Whether the shared Rust core as WebAssembly fits the web size budget —
  measured provisionally in [`spikes/wasm-core.md`](spikes/wasm-core.md):
  it fits (about 60 KB brotli) but needs `'wasm-unsafe-eval'`.
- Web framework bake-off (Svelte 5, Solid, Preact + signals): the same
  channel/message screen in each, measured for bundle size, warm start,
  switch and input latency, and checked under the strict Content-Security-
  Policy and Trusted Types — measured provisionally in
  [`spikes/web-framework.md`](spikes/web-framework.md): all fit; only
  Preact runs under `trusted-types 'none'`.
- Local cache warm start: in-memory store hydrated from IndexedDB vs
  alternatives — no published benchmark exists.
- History prepend without scroll jump in stable Safari — measured
  provisionally in [`spikes/safari-scroll.md`](spikes/safari-scroll.md):
  Safari anchors natively; the top-of-list case needs a fix in every engine.
- WebSocket read-buffer tuning — confirmed: the default costs 138 KiB per
  socket (57 MB at 400); a 4 KiB buffer costs 16 KiB
  ([`spikes/ws-memory.md`](spikes/ws-memory.md)).
- Static-build allocator cost at one to two threads (decides whether an
  extra C allocator is needed at all) — measured provisionally in
  [`spikes/musl-allocator.md`](spikes/musl-allocator.md): no difference on
  the server path at 1–2 CPUs; no allocator exception needed so far.
- Encryption-at-rest candidates: build effort, overhead, and whether
  continuous replication still works; otherwise encrypted in-process snapshots
  — SQLite3 Multiple Ciphers measured; replication does not work, in-process
  snapshots do ([`spikes/encrypted-sqlite.md`](spikes/encrypted-sqlite.md)).
- Rust crates for Apple/Google/Web push look stale; may need thin in-house
  clients (M6).
