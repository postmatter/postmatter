## Tree

| Variant | Crates compiled | In the binary | Build-only | Proc macros | Duplicate names | `links` (C libraries) |
|---|---|---|---|---|---|---|
| No TLS provider | 234 | 199 | 35 | 17 | 15 | libsqlite3-sys |
| aws-lc-rs | 239 | 201 | 38 | 17 | 15 | aws-lc-rs, aws-lc-sys, libsqlite3-sys |
| graviola | 236 | 201 | 35 | 17 | 15 | libsqlite3-sys |
| ring | 236 | 201 | 35 | 17 | 15 | libsqlite3-sys, ring |

## Runtime crates reachable only through one direct dependency (no TLS provider)

| Direct dependency | Crates only it brings | Unsafe items in them |
|---|---|---|
| `webauthn-rs` | 73 | 1,286 |
| `axum` | 31 | 1,672 |
| `lettre` | 8 | 36 |
| `rusqlite` | 5 | 836 |
| `tracing-subscriber` | 5 | 383 |
| `utoipa` | 4 | 1,527 |
| shared by two or more | 73 | 11,454 |

## Non-Rust code and binary

| Variant | C/C++/asm/Perl lines shipped | C/asm archives built, MiB | Static binary, MiB | Dynamic section | Runs in empty root |
|---|---|---|---|---|---|
| No TLS provider | libsqlite3-sys 188,044 | libsqlite3-sys 3.09 | 4.96 | none | no |
| aws-lc-rs | aws-lc-sys 1,406,598, libsqlite3-sys 188,044 | libsqlite3-sys 3.09, aws-lc-sys 5.95 | 6.58 | none | yes |
| graviola | libsqlite3-sys 188,044 | libsqlite3-sys 3.09 | 6.64 | none | yes |
| ring | libsqlite3-sys 188,044, ring 199,892 | libsqlite3-sys 3.09, ring 2.82 | 5.46 | none | yes |

## Unsafe (cargo-geiger, used code only)

| Variant | Runtime crates | With unsafe | `forbid(unsafe_code)` | Unsafe items | of which expressions | In the TLS provider |
|---|---|---|---|---|---|---|
| No TLS provider | 199 | 98 | 43 | 17,194 | 15,857 | 0 |
| aws-lc-rs | 201 | 100 | 43 | 19,011 | 17,604 | 1,817 |
| graviola | 201 | 99 | 43 | 17,681 | 16,341 | 487 |
| ring | 201 | 100 | 43 | 17,655 | 16,298 | 387 |

Largest (no TLS provider):

| Crate | Unsafe items | Expressions |
|---|---|---|
| tokio@1.54.2 | 2,574 | 2,327 |
| memchr@2.8.4 | 1,831 | 1,712 |
| hashbrown@0.17.2 | 1,447 | 1,341 |
| bytes@1.12.2 | 881 | 811 |
| rusqlite@0.44.0 | 830 | 780 |
| smallvec@1.16.7 | 697 | 672 |
| socket2@0.6.7 | 694 | 682 |
| zerocopy@0.8.66 | 669 | 505 |
| zmij@1.0.23 | 621 | 612 |
| ryu@1.0.23 | 569 | 560 |
| futures-util@0.3.34 | 564 | 521 |
| zerovec@0.11.9 | 541 | 441 |

## cargo-deny

| Variant | Diagnostics |
|---|---|
| No TLS provider | warning:duplicate 15, warning:license-not-encountered 2 |
| aws-lc-rs | warning:license-not-encountered 1, warning:duplicate 15 |
| graviola | warning:license-not-encountered 1, warning:duplicate 15 |
| ring | warning:duplicate 15, warning:license-not-encountered 2 |

## cargo-vet

| Measure | Value |
|---|---|
| Crates in the graph (every target and feature) | 284 |
| Fully covered by the six imported audit sets | 40 |
| Unaudited, a diff from an audited version | 100 (358,778 lines) |
| Unaudited, never audited by anyone imported | 158 (5,185,373 lines) |
| Estimated backlog | 5,544,151 lines |
|   of which C-library and crypto-provider crates | 2,877,612 |
|   of which `windows-sys` (never built for Linux) | 720,468 |
