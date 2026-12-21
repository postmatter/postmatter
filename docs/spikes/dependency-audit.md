# Spike: dependency audit baseline (unsafe and non-Rust footprint)

Date: 2026-12-20 · Status: **provisional** (a stand-in for the server's
dependency set, not the walking skeleton; Linux arm64 only) · Code and raw
data: [`spikes/dependency-audit/`](../../spikes/dependency-audit/)

## Question

S-16 bans `unsafe` in first-party code, requires the `unsafe` and non-Rust
footprint of the dependency tree to be measured in CI, and lets it grow only
by ADR. S-6 asks for advisory, licence and source checks. The prior-art
report had no numbers for any of this and listed a baseline as a first
milestone task: how big is the tree, how much `unsafe` and C does it carry,
what does webauthn-rs bring, and does any of it support ML-DSA (S-13)? It
also left open whether cargo-vet is worth its cost next to cargo-deny.

The walking skeleton does not exist yet, so this spike audits a stand-in: a
small binary that uses each of the report's registry-verified defaults once,
as the server would. It is built four times, once per outbound TLS provider
(needed for email recovery even if a reverse proxy terminates inbound TLS):
none, aws-lc-rs, graviola and ring.

## Answer

- **The base set compiles 234 crates; 199 of them end up in the binary.**
  A TLS provider adds two to five. 35 crates are build-time only (build
  scripts and the 17 proc macros).

- **webauthn-rs is 37 % of the runtime tree.** 73 of the 199 runtime crates
  are reached only through it, most of them RustCrypto: RSA, three ECDSA
  curves, AES in five modes, ChaCha20, Salsa20, Argon2, scrypt, PBKDF2, MD5,
  BLAKE2 and X.509. The cause is `crypto-glue`, an umbrella crate from the
  same authors that depends unconditionally on 38 crypto crates with no
  feature to turn them off. webauthn-rs uses its ECDSA, RSA, SHA-2, HMAC and
  X.509 parts.

- **webauthn-rs 0.6.3 has no ML-DSA.** Its COSE algorithm list stops at
  ES256/384/512, RS256/384/512, PS256/384/512 and EdDSA. The only
  post-quantum provision is a credential-ID limit raised to 4,096 bytes "to
  fit up to ML-DSA-65". This matches the known limit in S-13. Adding the
  algorithm later would be an upstream change.

- **SQLite is the only C in the base set.** The bundled SQLite is 188,000
  lines of C and a 3.09 MiB static archive. The real build swaps in SQLite3
  Multiple Ciphers through the same crates
  ([encrypted-sqlite.md](encrypted-sqlite.md)), so the shape does not change.

- **The TLS provider is the big variable:**

  | Provider | Non-Rust code | Compiled in | Binary | ML-KEM (TLS) | ML-DSA (signing) |
  |---|---|---|---|---|---|
  | aws-lc-rs | 1.41 M lines C, C++, asm, Perl shipped | 5.95 MiB archive | 6.58 MiB | yes | yes, stable API |
  | graviola | none outside Rust; about 16,600 lines of aarch64 (20,500 x86_64) assembly in `asm!` blocks | in the Rust objects | 6.64 MiB | yes | no |
  | ring | 200,000 lines shipped | 2.82 MiB archive | 5.46 MiB | no | no |
  | none | | | 4.96 MiB | | |

  rustls 0.23.49 now marks its ring provider **deprecated** ("no support for
  post-quantum algorithms"), which settles ring as an option.

- **About half the runtime crates use `unsafe`.** cargo-geiger counts 98 of
  199 with `unsafe` in code that is compiled, 17,194 unsafe items in all
  (15,857 of them expressions); 43 crates forbid it. tokio, memchr,
  hashbrown, bytes and rusqlite lead. A TLS provider adds 387 (ring), 487
  (graviola) or 1,817 (aws-lc-rs) Rust unsafe items, on top of any C.

- **The static build works with every provider.** All four variants link
  with musl into a binary with no dynamic section. The three with a provider
  start in an empty root filesystem with compiled-in roots (webpki-roots),
  which is O-1's check. The base variant aborts there by design: building a
  mail transport without a provider panics.

- **cargo-deny finds nothing to fix.** No advisories, unmaintained notices or
  yanked crates (RustSec database of 2026-12-20), no unknown sources, every
  licence in a permissive allow-list plus MPL-2.0 (five crates). 15 crate
  names appear in two or three versions.

- **A full cargo-vet audit is out of reach for this team.** Importing six
  public audit sets (Mozilla, Google, Bytecode Alliance, ISRG, Zcash,
  Embark) fully covers 40 of the 284 crates cargo-vet sees. The estimated
  backlog is 5.5 million lines: 2.9 million in the C-library and crypto
  provider crates, 0.7 million in `windows-sys`, which cargo-vet counts even
  though it is never built for Linux. 100 crates are only a diff away from
  an audited version, and 118 suggestions note that an imported set already
  trusts the publisher.

## Findings that need a decision or follow-up

1. **webauthn-rs carries a crypto library it mostly does not use.** It
   brings about a third of all runtime crates and 1,286 unsafe items. It is
   still the only audited server-side WebAuthn crate the report found.
   Options: accept it as is; ask upstream to feature-gate `crypto-glue`;
   or look for a smaller library (none evaluated). Writing our own
   verification would collide with S-14 and is not proposed.
2. **TLS provider (ADR 14 and 18).** aws-lc-rs is the only provider here
   with both post-quantum key exchange and ML-DSA, at the price of the
   largest C footprint by far. graviola keeps the build pure Rust plus
   verified assembly, but has no ML-DSA and calls itself "very new". If
   inbound TLS moves to a proxy, the in-process provider serves only the
   outbound mail client, which weakens the case for 1.4 M lines of C.
3. **What "may only grow by ADR" counts (S-16).** Unsafe items, crates with
   `unsafe`, runtime crate count, `links` crates and C archive bytes are all
   cheap to measure. Item counts move with every patch release of tokio or
   hashbrown, so a CI rule on them would need a committed baseline refreshed
   in review. A rule on the list of C libraries and on crates newly using
   `unsafe` would be stable.
4. **cargo-vet versus cargo-deny.** The report's researchers disagreed. The
   numbers favour cargo-deny as the required gate. cargo-vet is affordable
   only if the project trusts a few publishers and the imported sets, and
   then audits new crates and diffs as they arrive. Which way to go is a
   process call for the owner.
5. **cargo-geiger has gaps.** Its parser failed on signal-hook-registry
   (newer syntax), so that crate counts zero, and it needs a full debug
   build per run. Everything else it could not scan was data or Markdown.
   No successor was evaluated.
6. **Duplicates.** Most of the 15 come from older majors held back by
   webauthn-rs-core (base64 0.21, nom 7, thiserror 1) and by tungstenite
   (rand 0.9, sha1 0.10). They cost compile time and size, not safety.

## The decision this feeds (not made here)

ADR 16 (non-Rust and `unsafe` exceptions) and ADR 14 (cryptography policy).
A starting exception list, for the ADR to confirm or change:

| Component | Kind | Why no pure-Rust option suffices | State |
|---|---|---|---|
| SQLite (as SQLite3 Multiple Ciphers) | C, about 190,000 lines | Storage engine; Turso is pre-1.0 | Proposed |
| Outbound TLS provider | C and asm (aws-lc-rs) or asm in Rust (graviola) | rustls-rustcrypto has no stable release; ring is deprecated | Open, ADR 14/18 |
| FFI binding crates for the client library | Generated `unsafe` | Allowed by S-16 | Not measured here |

And a footprint to start from, measured again on the walking skeleton
before it becomes a CI gate: 2 C libraries at most (SQLite and one TLS
provider), about 200 runtime crates, about 100 crates with `unsafe`. No edit
to REQUIREMENTS §5 is proposed.

## Recommendations

1. **CI, from the walking skeleton on:** `cargo deny check` as a required
   check with this spike's `deny.toml` as the start; a check that fails on a
   new `links` or `-sys` crate unless the exception list names it; a report
   of runtime crates, crates with `unsafe` and unsafe items against a
   committed baseline file.
2. **cargo-vet:** decide on the trust-publishers model (finding 4) before
   setting it up; do not start with a full audit.
3. **webauthn-rs:** open an upstream issue asking for `crypto-glue` to be
   feature-gated, and record the crate as the largest single contributor in
   the passkey ADR (PROCESS §8 item 9).
4. **TLS:** leave ring out of the providers ADR 14 and 18 consider.
5. **Rerun** on the walking skeleton, on x86_64 as well, and for the client
   core (native and WebAssembly), none of which this spike covered.

## Method

- **Stand-in:** `spikes/dependency-audit/src/main.rs` uses axum 0.8.9 (ws,
  http1, json, query), tokio 1.54.2, rusqlite 0.44.0 with bundled SQLite and
  the backup API, webauthn-rs 0.6.3, serde and serde_json, utoipa 6.0.0,
  tracing and tracing-subscriber (JSON), getrandom 0.4 and sha2 0.11 for
  session tokens, and lettre 0.11.26 over rustls 0.23.49 with webpki-roots.
  Default features are off throughout. Variants switch only the rustls
  provider: none, aws-lc-rs 1.20.0 (with `prefer-post-quantum`), graviola
  0.4.6 through rustls-graviola, ring 0.17.14.
- **Tree:** `cargo tree` for `aarch64-unknown-linux-musl`, normal and build
  edges, no dev edges. "In the binary" means reachable through normal edges
  without passing through a proc macro. `cargo metadata`'s resolve was not
  used: it does not apply the current feature resolver and listed 27 crates,
  ring and chrono among them, that the build never compiles.
- **Non-Rust code:** tokei over each crate's package for C, C++, assembly
  and Perl (all files shipped, compiled or not), and the sizes of the static
  archives that build scripts produced (what is actually compiled). Inline
  assembly in Rust files, as in graviola, is not seen by either and was
  counted by hand as `Q!(...)` instruction lines.
- **Unsafe:** cargo-geiger 0.14.0, "used" counts only (code that is
  compiled for this configuration), summed over functions, expressions,
  impls, traits and methods. It builds for the host (aarch64 glibc); the
  crate set matched the musl tree exactly.
- **Static check:** `readelf -d` on the stripped release binary, then the
  binary alone in an empty directory under `chroot`.
- **cargo-deny 0.22.3** with `deny.toml` (all advisories including
  unmaintained, yanked denied, licence allow-list, crates.io only).
- **cargo-vet 0.10.5:** `init`, import the six sets in `vet-imports.toml`,
  `regenerate exemptions`, then `suggest` for the backlog. cargo-vet always
  covers every target and feature, so it ran once.
- **Environment:** Docker on OrbStack, Debian, Rust 1.100.1, GCC 14.2.0 and
  musl-gcc, aarch64, kernel 7.2.12-orbstack. Registry state of 2026-12-20.

## Results

Tree:

| Variant | Crates compiled | In the binary | Build-only | Proc macros | Duplicate names | `links` (C libraries) |
|---|---|---|---|---|---|---|
| No TLS provider | 234 | 199 | 35 | 17 | 15 | libsqlite3-sys |
| aws-lc-rs | 239 | 201 | 38 | 17 | 15 | aws-lc-rs, aws-lc-sys, libsqlite3-sys |
| graviola | 236 | 201 | 35 | 17 | 15 | libsqlite3-sys |
| ring | 236 | 201 | 35 | 17 | 15 | libsqlite3-sys, ring |

Runtime crates reachable only through one direct dependency (no TLS
provider). The unsafe items of crates shared by several dependencies are in
the last row; tokio, memchr, bytes and hashbrown are among them:

| Direct dependency | Crates only it brings | Unsafe items in them |
|---|---|---|
| `webauthn-rs` | 73 | 1,286 |
| `axum` | 31 | 1,672 |
| `lettre` | 8 | 36 |
| `rusqlite` | 5 | 836 |
| `tracing-subscriber` | 5 | 383 |
| `utoipa` | 4 | 1,527 |
| shared by two or more | 73 | 11,454 |

utoipa's four include `indexmap` and `hashbrown` (1,447 of its 1,527). If the
server only generates the spec at build time, they would leave the binary.

Non-Rust code and binary:

| Variant | C/C++/asm/Perl lines shipped | C/asm archives built, MiB | Static binary, MiB | Dynamic section | Runs in empty root |
|---|---|---|---|---|---|
| No TLS provider | libsqlite3-sys 188,044 | libsqlite3-sys 3.09 | 4.96 | none | no (by design) |
| aws-lc-rs | aws-lc-sys 1,406,598, libsqlite3-sys 188,044 | libsqlite3-sys 3.09, aws-lc-sys 5.95 | 6.58 | none | yes |
| graviola | libsqlite3-sys 188,044 (plus inline asm, above) | libsqlite3-sys 3.09 | 6.64 | none | yes |
| ring | libsqlite3-sys 188,044, ring 199,892 | libsqlite3-sys 3.09, ring 2.82 | 5.46 | none | yes |

Unsafe (cargo-geiger, used code only):

| Variant | Runtime crates | With unsafe | `forbid(unsafe_code)` | Unsafe items | of which expressions | In the TLS provider |
|---|---|---|---|---|---|---|
| No TLS provider | 199 | 98 | 43 | 17,194 | 15,857 | 0 |
| aws-lc-rs | 201 | 100 | 43 | 19,011 | 17,604 | 1,817 |
| graviola | 201 | 99 | 43 | 17,681 | 16,341 | 487 |
| ring | 201 | 100 | 43 | 17,655 | 16,298 | 387 |

Largest, no TLS provider:

| Crate | Unsafe items | Expressions |
|---|---|---|
| tokio 1.54.2 | 2,574 | 2,327 |
| memchr 2.8.4 | 1,831 | 1,712 |
| hashbrown 0.17.2 | 1,447 | 1,341 |
| bytes 1.12.2 | 881 | 811 |
| rusqlite 0.44.0 | 830 | 780 |
| smallvec 1.16.7 | 697 | 672 |
| socket2 0.6.7 | 694 | 682 |
| zerocopy 0.8.66 | 669 | 505 |
| zmij 1.0.23 | 621 | 612 |
| ryu 1.0.23 | 569 | 560 |
| futures-util 0.3.34 | 564 | 521 |
| zerovec 0.11.9 | 541 | 441 |

cargo-deny: in every variant, 15 duplicate warnings and one or two licence
allowances that nothing used; no errors.

cargo-vet:

| Measure | Value |
|---|---|
| Crates in the graph (every target and feature) | 284 |
| Fully covered by the six imported audit sets | 40 |
| Unaudited, a diff from an audited version | 100 (358,778 lines) |
| Unaudited, never audited by anyone imported | 158 (5,185,373 lines) |
| Estimated backlog | 5,544,151 lines |
| of which C-library and crypto-provider crates | 2,877,612 |
| of which `windows-sys` (never built for Linux) | 720,468 |

## Not covered

- The walking skeleton's real tree, which will differ (spec generation, the
  checkpoint design, metrics, a CLI parser).
- x86_64. The assembly that aws-lc-rs, ring and graviola compile differs by
  architecture.
- The client core, native or WebAssembly, and the FFI binding crates.
- SQLite3 Multiple Ciphers in place of bundled SQLite: same crates, about
  0.33 MiB more archive ([encrypted-sqlite.md](encrypted-sqlite.md)).
- Whether rustls-graviola negotiates the hybrid X25519MLKEM768 group; it was
  built, not connected to anything.
