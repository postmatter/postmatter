# Postmatter — Requirements (v1)

Status: **Draft 1** · 2026-12-18 · Name: Postmatter

Postmatter is a small, fast, self-hosted team chat: one Rust server binary, one
data directory, and first-party web, iOS and Android clients. It targets a single
organisation of 100–200 people.

Conventions: requirement IDs are stable and referenced from tests and ADRs.
**MUST** = required for v1. **SHOULD** = expected, may slip with a recorded reason.
**LATER** = explicitly not v1. Numbers marked *(proposed)* are starting budgets to
be confirmed or corrected by measurement in milestone M0 (see `PROCESS.md`).

---

## 1. Goals and non-goals

### 1.1 Goals, in priority order

1. **Secure.** Security is a property of every design element, not a feature
   added later: minimal exposed surface, modern (post-quantum-preferring)
   cryptography, protected storage, no `unsafe` Rust. See section 7.
2. **Fast.** Every interaction feels instant on every client; the server adds
   negligible latency. Performance is measured continuously, not assumed.
3. **Light.** The server runs comfortably on the smallest VPS tier. Clients are
   small and start quickly.
4. **Simple to operate.** Install, back up, restore, migrate and upgrade are
   each a one-step, documented, automatically tested operation.
5. **Well tested.** Every requirement in this document maps to automated tests.
6. **Complete enough.** The v1 feature set below, done well, on all three clients.

When goals conflict, the higher one wins. A feature that cannot meet its
performance budget, or that widens the attack surface without an accepted
ADR, is not done. *(Ranking Secure above Fast is an assumption — see Q11.)*

### 1.2 Non-goals for v1

- Scale beyond one server process or more than ~500 users.
- Federation, or compatibility with an existing protocol, unless research shows
  it is nearly free (see the prior-art report (`reports/Rust team chat prior art.md`)).
- Voice, video, screen sharing, huddles.
- End-to-end encryption (transport encryption and at-rest options only).
- Multiple workspaces/teams per server. One server = one organisation.
- Bots, webhooks, slash commands, app marketplace, plugins. The API is
  documented and stable, so these can follow without redesign.
- Native desktop apps. Desktop users use the web client (installable as a PWA).
- Guest/external accounts, shared channels, compliance exports, retention policies.
- Import from Slack/Mattermost/Discord (see open question Q5).

### 1.3 Release scope: MVP, then v1

**MVP** is the first usable release and the proving ground for latency and
feel. It is deliberately narrow:

| In the MVP | Requirement IDs |
|---|---|
| Server (single binary, one data directory) | O-1, O-2, O-10, O-8 (health + logs) |
| Web client only — good-looking, modern, lightweight | C-3, C-4, C-5, C-9, UI-1…UI-4 |
| Channels (public; create, join, leave, list) | F-CONV-1, F-CONV-5 |
| Text messages (send, history, live delivery, total order, idempotent send) | F-MSG-1, F-MSG-2, F-MSG-4, F-MSG-5 |
| Minimal accounts so messages have authors: invite-created users, passkey sign-in, sessions | F-AUTH-1…F-AUTH-3 *(assumed necessary; email fallback F-AUTH-8 may follow the MVP)* |
| Security baseline — applies in full from the first commit | S-1…S-6, S-9…S-16 |
| Latency and weight budgets, measured in CI from the first commit | P-SRV-1, -2, -4, -7, -9, -10, -12; P-WEB-1…3; P-ALL-1…3 |

Everything else in this document is **v1, after the MVP**: threads, images,
emoji and reactions, search, DMs and group messages, private channels, unread
state, notifications, edit/delete, admin UI, iOS and Android clients, backup
tooling and upgrade guarantees. The MVP's API, data model and sync protocol
MUST be designed with the whole of v1 in view so that none of it needs a
rewrite — the MVP is a vertical slice of v1, not a prototype.

MVP interface requirements:

- **UI-1** MUST: A modern, restrained visual design with a small, consistent
  design-token system (type scale, spacing, colour) and light/dark themes.
- **UI-2** MUST: Keyboard-first: quick switcher, channel navigation and
  composing all work without the mouse.
- **UI-3** MUST: No layout shift, spinners or skeletons on the paths covered by
  P-ALL-1 and P-ALL-2; content appears from the local cache.
- **UI-4** MUST: Responsive from phone width to wide desktop, so the web client
  is usable on mobile before the native apps exist.

---

## 2. Users and scale

| Dimension | Design target | Hard ceiling tested |
|---|---|---|
| Registered users | 200 | 500 |
| Concurrent connections (users × devices) | 400 | 1,000 |
| Channels | 500 | 5,000 |
| Stored messages | 5 million | 20 million |
| Sustained message rate | 5 msg/s | 200 msg/s burst |
| Attachment storage | 100 GB | bounded by disk |

Roles: **Owner** (one or more; full control), **Admin** (manage users and
channels), **Member**. No finer-grained permission system in v1.

---

## 3. Functional requirements

### 3.1 Accounts and authentication

- **F-AUTH-1** MUST: Accounts are created by invite link or by an admin. No open
  registration by default.
- **F-AUTH-2** MUST: Sign in with **passkeys (WebAuthn) only**. There are no
  passwords anywhere in the system. Users can register several passkeys and
  list/remove them.
- **F-AUTH-8** MUST: **Email is the backup path**: a single-use, short-lived,
  rate-limited emailed link/code lets a user enrol a new passkey when they have
  lost theirs or are adding a device with no synced passkey. It is **enrol-only**: it
  never grants a session by itself.
  Requires outbound SMTP to be configured; without it, recovery is via an
  admin-issued one-time link from the server CLI.
- **F-AUTH-3** MUST: Individually revocable device sessions; users can list and
  revoke their sessions. Session design per S-9.
- **F-AUTH-4** MUST: Profile: display name, unique handle, avatar image.
- **F-AUTH-5** MUST: Admins can deactivate a user; deactivation ends all sessions
  and keeps message history.
- **F-AUTH-6** LATER: OIDC single sign-on. Not in v1 — it adds attack surface.
- **F-AUTH-7** LATER: SCIM.

### 3.2 Conversations

All conversation types share one underlying model and one API surface.

- **F-CONV-1** MUST: **Public channels** — any member can discover, join, leave.
- **F-CONV-2** MUST: **Private channels** — invite-only, invisible to non-members.
- **F-CONV-3** MUST: **Direct messages** — exactly two users; one conversation per pair.
- **F-CONV-4** MUST: **Group messages** — 3 to ~8 users, created ad hoc; one
  conversation per distinct member set.
- **F-CONV-5** MUST: Channel name, topic/description; rename and archive by admins
  or the creator.
- **F-CONV-6** MUST: Member list per conversation; add/remove members for private
  channels.
- **F-CONV-7** SHOULD: Mute a conversation; star/favourite; user-defined sidebar order.
- **F-CONV-8** MUST: A self-DM ("notes to self") works.

### 3.3 Messages

- **F-MSG-1** MUST: Send text messages with a defined Markdown subset (bold,
  italic, strikethrough, inline code, code blocks, links, quotes, lists).
- **F-MSG-2** MUST: Sending is idempotent — a client-generated ID guarantees a
  retried send never duplicates.
- **F-MSG-3** MUST: Edit and delete own messages; admins can delete any message.
  Edits are marked as edited.
- **F-MSG-4** MUST: Messages have a total, stable order within a conversation
  that all clients agree on.
- **F-MSG-5** MUST: Paginate history backwards and forwards from any point, and
  jump to a specific message (permalinks, search results).
- **F-MSG-6** MUST: @mention users, plus `@channel`/`@here`-style group mentions.
- **F-MSG-7** MUST: Per-conversation unread state and mention counts, synchronised
  across a user's devices.
- **F-MSG-8** SHOULD: Typing indicators.
- **F-MSG-9** SHOULD: Presence (online/away/offline), cheap enough to never
  affect budgets; may be dropped if it does.
- **F-MSG-10** LATER: Link previews (server-side fetching is an SSRF surface; see S-17).
- **F-MSG-11** LATER: Pinned messages, scheduled send, reminders, message forwarding.

### 3.4 Threads

- **F-THR-1** MUST: Any top-level message can be replied to, forming a single-level
  thread. No nested threads.
- **F-THR-2** MUST: The parent shows reply count, last-reply time and participants.
- **F-THR-3** MUST: A thread view shows parent and all replies with pagination.
- **F-THR-4** MUST: Users automatically follow threads they post in or are
  mentioned in; they can follow/unfollow manually. Followed threads have their
  own unread state.
- **F-THR-5** MUST: A "Threads" inbox lists followed threads with unread ones first.
- **F-THR-6** SHOULD: "Also send to channel" for a reply.

The exact thread model (Slack-style, Mattermost-style, or other) is a design
decision informed by the prior-art report (`reports/Rust team chat prior art.md`) and recorded as an ADR.

### 3.5 Images and files

- **F-FILE-1** MUST: Attach one or more images to a message from file picker,
  camera/photo library (mobile), paste and drag-and-drop (web).
- **F-FILE-2** MUST: Server generates thumbnails and records dimensions so
  clients lay out without reflow; a tiny placeholder is shown while loading.
- **F-FILE-3** MUST: Full-size viewer with zoom; download original.
- **F-FILE-4** MUST: Metadata (EXIF/GPS) stripped from served images.
- **F-FILE-5** MUST: Access to files is authorised the same as the message they
  belong to.
- **F-FILE-6** MUST: Configurable per-file size limit (default 25 MB *(proposed)*).
- **F-FILE-7** SHOULD: Arbitrary non-image file attachments (stored and
  downloaded, no preview).
- **F-FILE-8** LATER: Video transcoding/preview, document previews.

### 3.6 Emoji and reactions

- **F-EMO-1** MUST: Unicode emoji in messages, with `:shortcode:` entry and a picker.
- **F-EMO-2** MUST: React to any message with any emoji; add/remove own reaction;
  see who reacted.
- **F-EMO-3** MUST: Custom emoji — upload (image, incl. animated), name, delete;
  usable in messages and reactions.
- **F-EMO-4** SHOULD: Frequently-used emoji, skin-tone preference, synced per user.

### 3.7 Search

- **F-SRCH-1** MUST: Full-text search across all messages the user can access,
  results never leak content from conversations the user is not in.
- **F-SRCH-2** MUST: Filters: `in:` conversation, `from:` user, `before:`/`after:`
  date, `has:image`.
- **F-SRCH-3** MUST: Results show context and jump to the message in place.
- **F-SRCH-4** MUST: Quick switcher: fuzzy-find conversations and people.
- **F-SRCH-5** MUST: Edited messages are re-indexed; deleted messages disappear
  from results immediately.
- **F-SRCH-6** SHOULD: Reasonable results for non-English text, including
  languages without word spacing.

### 3.8 Notifications

- **F-NOTIF-1** MUST: Push notifications on iOS and Android for DMs, mentions and
  followed-thread replies.
- **F-NOTIF-2** MUST: Browser notifications on web while a tab is open;
  SHOULD: Web Push when closed.
- **F-NOTIF-3** MUST: Per-user defaults and per-conversation overrides
  (all / mentions / nothing).
- **F-NOTIF-4** MUST: Reading on one device clears notifications and badges on
  the others.
- **F-NOTIF-5** MUST: Push delivery works for a self-hosted server without the
  server operator needing their own Apple/Google developer account, and without
  message content being readable by any relay. Mechanism decided by ADR.
- **F-NOTIF-6** SHOULD: Do-not-disturb schedule.

### 3.9 Administration

- **F-ADM-1** MUST: Manage users (invite, deactivate, change role), channels
  (archive, delete) and custom emoji.
- **F-ADM-2** MUST: Server settings in one config file and/or environment
  variables, with sane defaults; the server starts with zero configuration for
  local evaluation.
- **F-ADM-3** MUST: All admin operations are available from a CLI on the server
  as well as the web UI.

---

## 4. Clients

- **C-1** MUST: Web (current Chrome, Firefox, Safari; desktop and mobile
  layouts), iOS (current and previous major version), Android (API level decided
  by ADR).
- **C-2** MUST: Feature parity for everything marked MUST in section 3 across all
  three clients.
- **C-3** MUST: Local cache — opening the app or switching conversation renders
  from local data immediately, then reconciles with the server.
- **C-4** MUST: Optimistic send with visible pending/failed state and retry.
- **C-5** MUST: Reconnect is automatic and lossless: after any disconnect, the
  client converges to the server state without a full reload and without
  missing or duplicating messages.
- **C-6** MUST: Composing while offline queues messages; reading cached history
  works offline.
- **C-7** MUST: Clients work against a user-supplied server URL. Known
  constraint from research: on iOS a native passkey's domain must be compiled
  into the app, so native clients are expected to sign in through the system
  browser against the server's own web origin. Confirmed and decided by ADR
  before mobile work starts.
- **C-8** MUST: Accessibility basics: screen-reader labels, dynamic type/zoom,
  full keyboard navigation on web, light and dark themes.
- **C-9** SHOULD: Web client is served by the server binary itself (no separate
  web host).
- **C-10** MUST: Protocol, sync, local cache and crypto logic live in one
  **shared Rust client library**, used by every client that can host it, so the
  security- and correctness-critical code exists once and is tested once.
- **C-11** MUST: Whatever UI technology is chosen on each platform, the result
  must **feel fully native and performant** — platform scrolling physics, text
  input/IME, gestures, accessibility, system look and behaviour, and the
  P-MOB/P-ALL budgets. The UI technology itself is open (platform-native
  SwiftUI/Compose, Slint, Rune, or other) and is decided by ADR after a spike that
  is judged against this requirement.
  Whether the web client uses the shared library (as WebAssembly) or a
  TypeScript implementation of the same protocol is decided by ADR against the
  P-WEB budgets.

---

## 5. Performance requirements

Budgets are enforced by automated tests (`PROCESS.md` §Performance). Reference
server hardware: **1 shared vCPU, 1 GB RAM, SSD** *(proposed)*. Reference
dataset: 200 users, 500 channels, 5 M messages, 400 connections.

### 5.1 Server *(all proposed)*

| ID | Metric | Budget |
|---|---|---|
| P-SRV-1 | Send → delivered to other connected clients (server-side, p99) | ≤ 10 ms |
| P-SRV-2 | Fetch a page of 50 history messages (p99) | ≤ 5 ms |
| P-SRV-3 | Initial sync payload after login, server time (p99) | ≤ 50 ms |
| P-SRV-4 | Reconnect/resume after a short disconnect (p99) | ≤ 10 ms |
| P-SRV-5 | Full-text search over reference dataset (p95) | ≤ 50 ms |
| P-SRV-6 | Image upload → thumbnail available, 4 MB JPEG (p95) | ≤ 300 ms |
| P-SRV-7 | Resident memory, idle, 400 connections | ≤ 64 MB |
| P-SRV-8 | Resident memory under burst load | ≤ 256 MB |
| P-SRV-9 | Cold start to accepting connections, reference dataset | ≤ 500 ms |
| P-SRV-10 | Release binary size (stripped, incl. embedded web client) | ≤ 30 MB |
| P-SRV-11 | Sustained throughput on reference hardware with budgets held | ≥ 200 msg/s |
| P-SRV-12 | CPU at idle with 400 connections | ≤ 1 % of one core |

### 5.1b Bandwidth *(all proposed; measured on the wire incl. framing)*

| ID | Metric | Budget |
|---|---|---|
| P-NET-1 | Overhead per delivered text message beyond its text | ≤ 200 bytes |
| P-NET-2 | Idle connection traffic (heartbeats), both directions | ≤ 2 KB / minute |
| P-NET-3 | Resume after a short disconnect with nothing missed | ≤ 1 KB |
| P-NET-4 | Initial sync after login, reference dataset | ≤ 50 KB compressed |

### 5.2 Clients *(all proposed)*

| ID | Metric | Budget |
|---|---|---|
| P-WEB-1 | Web: JS + CSS for first render, compressed | ≤ 150 KB |
| P-WEB-2 | Web: warm load to interactive message list (cached) | ≤ 500 ms |
| P-WEB-3 | Web: cold load to interactive on mid-range laptop, fast 4G | ≤ 1.5 s |
| P-MOB-1 | Mobile: cold start to cached message list | ≤ 1 s on mid-range device |
| P-MOB-2 | Mobile: installed app size | ≤ 30 MB |
| P-ALL-1 | Conversation switch to rendered content (from cache) | ≤ 100 ms |
| P-ALL-2 | Keystroke-to-paint in composer; send-to-visible (optimistic) | ≤ 1 frame / ≤ 50 ms |
| P-ALL-3 | Scrolling history: no dropped frames at 60 Hz on reference devices | ≥ 99 % frames on time |
| P-ALL-4 | Client memory with 50 conversations visited | budget set per client in M0 |

### 5.3 Rules

- **P-RULE-1** Every budget has an automated measurement before the feature it
  covers is considered done.
- **P-RULE-2** A regression beyond the noise threshold fails CI. Budgets are
  only ever loosened by an explicit, recorded decision.
- **P-RULE-3** Performance numbers are tracked over time and visible per commit.

---

## 6. Operability requirements

- **O-1** MUST: The server is a single, **fully static** executable with no
  required external services (no separate database server, cache, search
  engine or queue) for the default deployment. The Linux release binary has
  no dynamic linking (no shared libraries, no dynamic loader, no system libc)
  and needs nothing from the host except the kernel: no CA certificate
  bundle, time zone database, shell, helper program or other OS-provided
  file. Anything of that kind it needs is compiled in. Host network
  configuration (such as the resolver address) is configuration, not a
  dependency. Verified on every release build: the binary has no dynamic
  section, and it starts and passes the conformance suite in an otherwise
  empty root filesystem. macOS development builds are exempt, because macOS
  does not support static executables.
- **O-2** MUST: All persistent state lives in **one data directory** with a
  documented layout.
- **O-3** MUST: **Backup** — a built-in command produces a consistent backup
  while the server is running, without blocking users noticeably. Continuous
  off-site replication SHOULD be possible with standard tooling.
- **O-4** MUST: **Restore/migrate** — moving to a new host is: install binary,
  restore data directory, start. Works across OS/architecture (x86-64 ↔ arm64).
- **O-5** MUST: **Upgrade** — replace the binary and restart. Schema migrations
  run automatically, are tested from every released version, and take a backup
  point first. Downgrade path documented (restore pre-upgrade backup).
- **O-6** MUST: **Export** — full export of all data in a documented open format
  (so leaving Postmatter is always possible).
- **O-7** MUST: Runs on Linux x86-64 and arm64; SHOULD run on macOS for
  development. Shipped as a binary and a container image that holds only
  that binary (O-1).
- **O-8** MUST: Health endpoint, structured logs, and a metrics endpoint.
- **O-9** MUST: Works behind a reverse proxy; SHOULD optionally terminate TLS
  itself with automatic certificates.
- **O-10** MUST: Graceful shutdown and crash safety — a kill -9 or power loss at
  any moment never corrupts data or loses acknowledged messages.
- **O-11** SHOULD: Optional S3-compatible storage for attachments, off by default.
- **O-12** MUST: Old clients keep working against a newer server for a defined
  compatibility window (mobile apps update slowly); the API is versioned and
  breaking changes are detected automatically.

---

## 7. Security and privacy requirements

Security applies to **every** design element. Every ADR has a mandatory
"Security considerations" section, and a living threat model
(`docs/THREAT-MODEL.md`) covers external attackers, malicious or compromised
members, stolen devices, stolen backups/disks, and network observers
(including "harvest now, decrypt later").

### 7.1 Baseline

- **S-1** MUST: All client traffic over TLS 1.3 only. HSTS. No plaintext
  listener except an optional redirect, and the hop from a reverse proxy on the
  same host or on a private container network with nothing else on it.
- **S-2** MUST: Every API endpoint and realtime event enforces conversation
  membership; authorisation is covered by tests for each endpoint. Deny by
  default: a new endpoint with no authorisation rule fails to compile or fails CI.
- **S-3** MUST: Untrusted input (Markdown, images, file names, URLs) is handled
  defensively with size, depth and time bounds; image decoding is
  resource-bounded and uses memory-safe decoders.
- **S-4** MUST: Rate limiting on authentication, email sending and write
  endpoints; connection and message-size limits on the WebSocket.
- **S-5** MUST: No telemetry leaves the server. Push relays (if any) see no
  message content.
- **S-6** MUST: Dependency advisory, licence and source checks in CI; lockfile
  committed; reproducible release builds; signed release artifacts.
- **S-8** MUST: Admins cannot read private conversations they are not in through
  the product UI/API (operators with disk access and the storage key can;
  documented).

### 7.2 Authentication, sessions and cookies

- **S-9** MUST: Sessions are opaque, high-entropy (≥ 256-bit) server-side
  tokens, stored only as hashes, bound to a device record, individually
  revocable, with idle and absolute expiry and rotation. No JWTs or other
  self-contained bearer credentials.
- **S-10** MUST: On the web, the session lives only in a cookie that is
  `HttpOnly`, `Secure`, `SameSite=Strict`, `__Host-`-prefixed, and never
  readable by script; nothing sensitive in `localStorage`. State-changing
  requests are protected against CSRF; the WebSocket upgrade validates `Origin`
  (no cross-site WebSocket hijacking).
- **S-11** MUST: WebAuthn ceremonies require user verification, bind to the
  server's origin, and use single-use, short-lived challenges. Recovery links
  (F-AUTH-8) are single-use, short-lived, hashed at rest and rate-limited; all
  auth responses are uniform so accounts cannot be enumerated.
- **S-12** MUST: Web hardening: strict Content-Security-Policy with no inline
  script and no third-party origins, `frame-ancestors 'none'`, Trusted Types
  where supported, `nosniff`, restrictive Referrer/Permissions policies,
  COOP/CORP. The web client loads nothing from any host other than the server.
  User content is served so that it can never execute in the app's origin.

### 7.3 Cryptography

- **S-13** MUST: **Post-quantum algorithms are preferred wherever a mature,
  standardised option exists**, used in hybrid with a classical algorithm:
  - TLS key exchange: hybrid X25519 + ML-KEM-768 preferred, classical fallback
    only for clients that lack it.
  - Symmetric: 256-bit keys only (AES-256-GCM / ChaCha20-Poly1305); hashes
    SHA-256 or stronger / BLAKE3.
  - Anything we sign ourselves (release artifacts, any future tokens or update
    manifests): hybrid classical + ML-DSA where tooling allows.
  - Known limit, documented rather than hidden: passkey signatures are
    whatever authenticators support (today ES256/EdDSA — not post-quantum).
    The design must allow PQ credential algorithms to be enabled when
    authenticators ship them.
  - Exception: algorithms fixed by an outside protocol (push services, app
    stores). They are never the only protection of message content or secrets.
  - Algorithm choices live in one place, are recorded in an ADR, and are
    agile: changing one must not need a data migration by hand.
- **S-14** MUST: No home-made cryptography; only audited, widely used
  implementations. Accepted gaps are listed in ADR 0006.

### 7.4 Storage

- **S-15** MUST: **Data at rest is not readable without a key**: the database,
  attachments and backups are encrypted, so a stolen disk, snapshot or backup
  file discloses nothing. Nothing is stored in plain text. Key handling (operator-supplied key/keyfile, never stored beside
  the data; rotation) is decided by ADR. The data directory and all files in
  it are created owner-only (0700/0600); the server refuses to start if
  permissions are wider or if it is running as root.
- **S-7** MUST: Backups (O-3) and exports (O-6) are encrypted by the same
  rules; restore tests cover the encrypted path.

### 7.5 Code and attack surface

- **S-16** MUST: **`unsafe` Rust is banned** in all first-party code:
  `#![forbid(unsafe_code)]` in every crate, enforced in CI. Dependencies are
  kept few, each justified; the amount of `unsafe` and of non-Rust (C/asm)
  code in the dependency tree is measured in CI and may only grow by ADR.
  Any unavoidable non-Rust component (e.g. the storage engine or the TLS
  crypto provider) is an explicit, recorded exception. Generated
  foreign-function bindings for the client library (WebAssembly, Swift,
  Kotlin), if they require `unsafe`, are isolated in thin binding-only crates
  that contain no logic and are the only other permitted exception.
- **S-17** MUST: **Minimal exposed surface**:
  - One listening port. Unauthenticated endpoints are an explicit allow-list
    (static app shell, auth ceremony, health) and nothing else.
  - No administrative function is reachable over the network without a member
    session of the right role; server-level administration (F-ADM-3) is a
    local CLI over a Unix socket only.
  - Metrics and debug endpoints bind to localhost/Unix socket only.
  - No open registration, no public channel browsing, no unauthenticated file
    URLs.
  - No server-side fetching of user-supplied URLs in v1 (link previews,
    F-MSG-10, move to LATER — they are an SSRF surface).
  - Every optional feature is off by default and compiled out where practical.
  - Error responses reveal nothing about internals; server version is not
    advertised to unauthenticated clients.
- **S-18** MUST: The server process is sandboxed by default in the shipped
  unit/container (non-root, read-only root filesystem, write access only to
  the data directory, no new privileges, restricted syscalls).
- **S-19** MUST: Security tests are automated: authorisation matrix, cookie and
  header assertions, CSRF/Origin tests, rate-limit tests, fuzzing of every
  parser reachable before authentication.

---

## 8. Quality and testing requirements

- **T-1** MUST: Every MUST requirement above is covered by at least one
  automated test that references its ID.
- **T-2** MUST: The API has a machine-readable specification that is the single
  source of truth for server validation and client types.
- **T-3** MUST: A protocol conformance suite exercises the public API and
  realtime protocol black-box against a running server binary.
- **T-4** MUST: End-to-end tests on each client run against a real server in CI.
- **T-5** MUST: Backup → restore, upgrade-from-previous-versions and crash
  recovery are automated tests, not manual procedures.
- **T-6** MUST: Performance tests per section 5 run in CI.
- **T-8** MUST: A wire-level test environment runs real clients chatting
  through a real server and records latency, bandwidth and memory for every
  feature scenario.
- **T-9** MUST: Every change merges through a pull request gated by automated
  tests, an LLM review and a human acknowledgement (`PROCESS.md` §3).
- **T-10** MUST: Fuzzing and the other security testing techniques in
  `PROCESS.md` §5.2 run continuously.
- **T-7** MUST: The full pre-merge test suite completes in ≤ 10 minutes
  *(proposed)* so it is actually run on every change.

---

## 9. Open questions

| # | Question | Default assumption until answered |
|---|---|---|
| Q1 | ~~Who is it for?~~ **Answered 2026-12-18:** self-hostable by design, but the only planned installation is the owner's friend group. Consequences: mobile apps may be built for that one server domain (which permits native passkeys on iOS and direct push from the server using the owner's developer accounts, no relay); the protocol still carries a server identity so a generic multi-server client stays possible later. | — |
| Q2 | Open source? Licence? | Undecided; affects push-relay and app-store distribution design. |
| Q3 | ~~SSO or password?~~ **Answered 2026-12-18:** passkeys only, email as backup. | — |
| Q11 | Is Secure ranked above Fast when they conflict (e.g. at-rest encryption costs some latency)? | Yes; the cost is measured and budgets adjusted by ADR. |
| Q12 | ~~Email backup scope~~ **Answered 2026-12-18:** enrol-only. | — |
| Q13 | ~~Storage~~ **Answered 2026-12-18:** no plain-text storage; encrypted at rest. | — |
| Q14 | Client UI technology (native, Slint, Rune, other)? **Kept open 2026-12-18**; must feel very native and performant (C-11). Rune (`github.com/anomalyco/rune`) added as a candidate 2026-12-19. | Decide by spike. |
| Q15 | End-to-end encryption (Q7) would be the strongest answer to storage and operator trust, but conflicts with server-side search and simple multi-device sync. Still a non-goal? | Still a non-goal for v1; revisit after MVP. |
| Q4 | Must clients be distributed through the public App Store / Play Store? | Yes (TestFlight / internal testing during development). |
| Q5 | Is importing existing Mattermost/Slack history needed? | Not in v1; export format designed so import can be added. |
| Q6 | Are bots/webhooks/integrations needed soon after v1? | No, but API designed not to preclude them. |
| Q7 | Is end-to-end encryption ever a goal? It constrains server-side search and push. | No. |
| Q8 | Languages: is non-English (e.g. Swedish, CJK) search quality important? | Swedish/Western European must work well; CJK is SHOULD. |
| Q9 | Reference hardware: is 1 vCPU / 1 GB the right floor? | Yes. |
| Q10 | Any compliance needs (retention, audit log, legal export)? | None. |
| Q16 | Should the web client use the shared Rust library (as WebAssembly) or a TypeScript sync layer? **Open 2026-12-18** — downsides of each to be established first. Known so far for Rust-in-browser: extra bytes off the first-render path, a Content-Security-Policy relaxation (`wasm-unsafe-eval`), binding code that may need `unsafe`, async/threading and storage not porting directly. For TypeScript: sync logic exists twice and can drift. **Measured 2026-12-19** ([spike](spikes/wasm-core.md)): WebAssembly adds about 60 KB brotli and 10 ms to a first view, meets every budget, and needs `'wasm-unsafe-eval'` in all three engines; the TypeScript port drifted from Rust on its first conformance run. | Owner: may S-12 allow `'wasm-unsafe-eval'`? Then ADR. |
| Q17 | TLS: reverse proxy in front vs in-process with a C/assembly crypto provider. **Deferred 2026-12-18.** | Develop behind a local proxy; decide before first deployment. |
| Q18 | Forge: GitHub or Forgejo. **Either, 2026-12-18.** | CI kept portable across GitHub Actions and Forgejo Actions. |
