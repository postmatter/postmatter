# 0006. Cryptography policy

- **Status:** Proposed
- **Date:** 2026-12-22, narrowed 2026-12-31
- **Requirements:** S-1, S-6, S-7, S-13, S-14, S-15, O-9
- **PROCESS §8 item:** 14 and 18 (15 is settled in the threat model)
- **Supersedes / related:** ADR 0004 (non-Rust register), 0005 (auth), 0007 (surface), 0010 (push)

## Context

- No product code exists yet. The first version of this ADR also fixed TLS details, storage ciphers, release signing and a test programme; review found that too broad for this stage.
- Q17 asked where TLS ends. The server needs a TLS client either way, for email and later push.
- S-13 allowed 256-bit keys only. Go's TLS 1.3 suites cannot be configured and AES-128-GCM comes first, so Caddy could not comply.
- S-15 required encryption at rest before a threat model said what it protects against.

## Options considered

| Choice | Option | For | Against |
|---|---|---|---|
| TLS towards clients | A. Reverse proxy | Certificates and TLS settings are handled by software made for it; the server stays simpler | One more program to run; the server cannot control what is negotiated |
| | B. In the server | One program; full control | Certificate handling and TLS policy become our code |
| Outbound TLS provider | A. aws-lc-rs | Widely deployed; hybrid post-quantum key exchange | [1.4 M lines](../spikes/dependency-audit.md) of C and assembly (measured, provisional) |
| | B. ring | Widely deployed; smaller | No post-quantum support |
| | C. graviola | No C; hybrid key exchange | Calls itself "very new" |

## Decision

### TLS towards clients

- **TLS ends in a reverse proxy.** The server speaks plain HTTP only, to a proxy on the same host or on a private container network with nothing else on it. This answers Q17.
- The proxy must allow TLS 1.3 only. Cipher suites, key exchange groups and HSTS are the proxy's business: the server neither sets nor checks them.
- **Caddy is allowed.** Its possible use of AES-128-GCM is an accepted exception to the 256-bit rule in S-13.
- If we ship an example proxy configuration, TLS settings live there. It prefers hybrid key exchange where the proxy supports it.

### Outbound TLS (email, later push)

- TLS 1.3 only, hybrid key exchange offered first, classical fallback allowed. Certificate and host name are always checked.
- Provider: **aws-lc-rs**. Root certificates are compiled in (O-1).
- Probed on 2026-12-22: Amazon SES, Gmail and Mailgun (port 587) support this. **Postmark refuses TLS 1.3**, so it cannot be used.

### Choosing a library

- **Use a widely deployed library:** a stable release that many independent projects run in production. Never a new library with few users, whatever it claims, and never our own cryptography.
- An audit, FIPS validation or machine-checked proofs count in a library's favour. None is required.
- Prefer a library already in the tree.

### Algorithms in our own code

- Hashes and MACs: SHA-256, HMAC-SHA-256. Data we encrypt, such as push payloads: AES-256-GCM or ChaCha20-Poly1305. Passkey algorithms: ADR 0005.
- Algorithm choices live in one module. Stored hashes and ciphertexts carry an algorithm identifier, so an algorithm can change without a manual migration.
- Secrets are at least 256 bits, from the operating system's random generator. If it fails, the operation fails.

### Deferred

| Topic | Until |
|---|---|
| Encryption at rest: database, attachments, backups, exports | Settled in [`THREAT-MODEL.md`](../THREAT-MODEL.md) §6: only backups and exports that leave the server |
| Release signing | Its own ADR, before anyone outside the project installs a release |
| Tests for the rules above | The code they apply to is written |

## Consequences

- **Operations:** a proxy is required, also for a single-host installation. An operator can misconfigure it and the server will not notice.
- **Dependencies:** `aws-lc-rs` (C and assembly, registered in ADR 0004) and a compiled-in root certificate set. Compiled-in roots age, so an old binary may stop sending email.
- **Storage:** the storage ADR may use plain SQLite, so SQLite3 Multiple Ciphers is not needed for now.
- **Reversibility:** TLS in the server can be added later. Adding encryption at rest later means migrating every existing database and backup, which the threat model accepts for the database.

## Security considerations

- **Stolen disk or snapshot:** discloses all messages. Backups that leave the server are encrypted (S-7). The server's disk also holds credentials such as the email password; whether backups include them is not decided. Session tokens are stored only as hashes (S-9). File permissions (S-15) protect only against other users on the same host.
- **Network observer:** protection of recorded traffic against future quantum computers depends on the proxy and the browser.
- **No HSTS from the server:** a user who types the address without `https` can be intercepted on the first request, unless the proxy sends HSTS. Session cookies are `Secure` (S-10), so they are not sent in plain text.
- **Exposed surface (S-17):** no new route or port. The plain HTTP listener must not be reachable from other hosts (ADR 0007).
- **Release integrity:** until signing is decided, users rely on the forge.
- **Residual risk:** all of the above, accepted by the owner on 2026-12-31 for this stage.

## Verification

Deferred with the code. S-19 and T-1 still apply when it is written.

## Open questions

- How are releases signed? Owner: separate ADR.

## References

- [Dependency audit spike](../spikes/dependency-audit.md), [encrypted SQLite spike](../spikes/encrypted-sqlite.md), [Go crypto/tls](https://pkg.go.dev/crypto/tls#Config), [Caddy tls](https://caddyserver.com/docs/caddyfile/directives/tls), [graviola](https://github.com/ctz/graviola)
