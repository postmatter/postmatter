# Status

Last updated: 2026-12-31

Keep this file short and current: one line per item, trim finished work, and
put the detail in `docs/` (see `AGENTS.md`).

## Where we are

Planning phase. No product code exists yet; eight measurement spikes are done. The repository is at
`github.com/postmatter/postmatter` (`origin`). Three documents are drafted:

- `docs/REQUIREMENTS.md` — Draft 1, including MVP scope (§1.3) and security (§7)
- `docs/PROCESS.md` — Draft 1: milestones, merge gate, test and performance process
- `reports/Rust team chat prior art.md` — prior-art research report

Every performance and bandwidth budget in the requirements is a proposed
starting number. Only the eight spikes under "Done" have been measured, and
only provisionally (not on the reference machine).

## Next steps (milestone M0 — foundations and spikes)

1. **Finish the merge gate** (PROCESS §3): the light gate is in place (PR,
   human approval, `just check` as the required check, docs lint only); LLM
   review and test checks still to add.
2. **Write the first decision records** in `docs/adr/` from the
   [template](docs/adr/0000-template.md), before the code that depends on
   them (PROCESS §8). Most expensive to reverse first:
   1. Message identity, ordering and sync cursor — proposed, awaiting
      approval ([ADR 0001](docs/adr/0001-message-identity.md))
   2. Sync protocol and resume mechanism
   3. Thread and read-state model (designed now, shipped in M3)
   4. Storage engine and durability mode
   5. `unsafe` / non-Rust exception policy
   6. Session, cookie and passkey design
3. **Approve the [threat model](docs/THREAT-MODEL.md)** and answer its open
   questions (§8), before the storage ADR.
4. **Build the walking skeleton**: Cargo workspace (`protocol`, `server`,
   `client-core`, `loadgen`, `conformance`), a `justfile`, and one end-to-end
   path — passkey sign-in, open socket, post a text message, a second client
   receives it — with CI, the load generator, performance gates and a backup
   drill wired in before any feature breadth.
5. **Confirm the budgets on the reference machine**: the M0 spikes are done
   but provisional; replace the proposed budgets with measured ones.
6. **Then M1 (MVP)**: server + web client, public channels, text messages.

## Open decisions

| Decision | State |
|---|---|
| Web client: shared Rust library as WebAssembly vs TypeScript sync layer (Q16) | Open — spike done; both fit the budgets; needs the owner's call on allowing `'wasm-unsafe-eval'` in S-12 ([spike](docs/spikes/wasm-core.md)) |
| Encryption at rest (S-15, S-7, Q13) | Not required for now; the [threat model](docs/THREAT-MODEL.md) §5 proposes encrypting off-server backups but not the database; needs the owner's call |
| Release signing | Deferred to its own ADR |
| Forge (Q18) | `origin` is GitHub; CI runs the docs lint only; workflows kept portable to Forgejo Actions |
| Web client framework (ADR 8) | Open — leaning Preact 11 + signals ([spike](docs/spikes/web-framework.md)); needs the owner's call |
| Client UI technology on mobile (Q14) | Open — must feel native and performant; candidates include native, Slint and Rune; spike before M6 |
| Supply-chain gate: cargo-deny only, or cargo-vet with trusted publishers | Open — numbers in the [dependency audit spike](docs/spikes/dependency-audit.md) |
| LLM review tooling for the merge gate | Researched, deferred; leaning claude-code-action with repo review rules ([options](docs/llm-review-options.md)) |
| Mattermost API compatibility | Not evaluated; presumed rejected |
| Remaining open questions | `docs/REQUIREMENTS.md` §9 |

## Done

- Spike, WebSocket idle memory (provisional): axum defaults cost 138 KiB per
  connection and nearly exhaust P-SRV-7; a 4 KiB read buffer brings it to
  16 KiB — [`docs/spikes/ws-memory.md`](docs/spikes/ws-memory.md)
- Spike, send-path latency (provisional): `FULL` adds one disk sync per
  commit (about 3 ms here); WAL checkpoints, not the mode, set the tail and
  break P-SRV-1 in both modes; mode still to be decided in the storage ADR —
  [`docs/spikes/send-path.md`](docs/spikes/send-path.md)
- Spike, encrypted SQLite build (provisional): SQLite3 Multiple Ciphers
  links through stock rusqlite with no `unsafe`; medians barely move but the
  checkpoint stall grows two to three times; backups stay encrypted;
  Litestream does not work; cipher still to be chosen in the storage ADR —
  [`docs/spikes/encrypted-sqlite.md`](docs/spikes/encrypted-sqlite.md)
- Spike, Rust client core as WebAssembly (provisional): +60 KB brotli over
  TypeScript, first view 10 ms slower, needs `'wasm-unsafe-eval'` in every
  engine; `forbid(unsafe_code)` misses macro-made `unsafe`; TS port drifted
  on first run — [`docs/spikes/wasm-core.md`](docs/spikes/wasm-core.md)
- Spike, dependency audit baseline (provisional, stand-in tree): 199 runtime
  crates, SQLite the only C; webauthn-rs brings 73 of them and has no ML-DSA;
  aws-lc-rs adds 1.4 M lines of C, ring is deprecated in rustls; full
  cargo-vet audit infeasible (5.5 M lines) —
  [`docs/spikes/dependency-audit.md`](docs/spikes/dependency-audit.md)
- Spike, static-build allocator (provisional): at 1–2 CPUs musl's own
  allocator matches mimalloc, jemalloc and glibc on the server path and uses
  the least memory; it collapses only in allocation-bound work; static glibc
  fails O-1 (DNS needs host libraries) —
  [`docs/spikes/musl-allocator.md`](docs/spikes/musl-allocator.md)
- Spike, Safari scroll (provisional): Safari 27.2 has scroll anchoring
  (the report is out of date); no engine anchors at the top, so a small
  `scrollTop` fix is needed everywhere; avoid `content-visibility`; desktop
  Safari and touch still to test —
  [`docs/spikes/safari-scroll.md`](docs/spikes/safari-scroll.md)
- Spike, web framework bake-off (provisional): Preact, Solid and Svelte all
  meet every client budget by far; only Preact runs under
  `trusted-types 'none'` (Svelte and Solid need a named policy); all three
  engines enforce Trusted Types —
  [`docs/spikes/web-framework.md`](docs/spikes/web-framework.md)

## Decided so far

- MVP: server + web client, public channels, text messages only
- Auth: passkeys only; email is an enrol-only backup
- Security is the first-ranked goal; post-quantum preferred;
  `unsafe` banned in first-party code; minimal exposed surface
- Cryptography: TLS ends in a reverse proxy, only widely deployed libraries
  (Q17, [ADR 0006](docs/adr/0006-cryptography-policy.md), proposed)
- Clients share a Rust client library
- Server binary is fully static and needs only the Linux kernel (O-1)
- Self-hostable, but the only planned installation is the owner's friend group
- Every change goes through a PR: automated tests, LLM review, human acknowledgement
