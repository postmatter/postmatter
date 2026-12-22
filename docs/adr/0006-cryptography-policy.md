# 0006. Cryptography policy

- **Status:** Proposed
- **Date:** 2026-12-22
- **Requirements:** S-1, S-6, S-13, S-14, S-15 (algorithm rules only), S-7, O-1, O-4, O-5, O-9, F-AUTH-8
- **PROCESS §8 item:** 14
- **Supersedes / related:** ADR 0004 (non-Rust register), 0005 (auth), 0007 (surface), 0010 (push)

## Context

- TLS termination (Q17) is deferred, so the policy must hold with and without a reverse proxy. Email needs a TLS client either way.
- **Conflicts between requirements, or between them and what exists:**
  - S-13 allows 256-bit keys only. Go's TLS 1.3 suites cannot be configured and AES-128-GCM comes first, so Caddy cannot comply.
  - S-13 lists AES-256-GCM and ChaCha20-Poly1305. SQLite3 Multiple Ciphers offers neither exactly: its AES scheme is AES-256-GCM-SIV or XAES-256-GCM, its ChaCha20 scheme is a composition of its own, and AEGIS-256 is not on the list.
  - S-14 wants audited code. Several libraries we need have no audit that we could find (listed below).
  - S-13 wants hybrid signatures and 256-bit keys, but Web Push fixes P-256 and AES-128, and push services and app stores sign classically.
  - S-1 forbids a plaintext listener. O-9 requires working behind a proxy, which normally forwards plaintext.

## Options considered

| Choice | Option | For | Against |
|---|---|---|---|
| Release signing | A. OpenSSL 3.5+: Ed25519 and ML-DSA-65, two files | What S-13 asks for; final standards; tried here with 3.5.9 | Two commands; Ubuntu 24.04 has OpenSSL 3.0, without ML-DSA |
| | B. OpenSSH `mldsa44-ed25519` | One hybrid signature, one command | Draft format; 10.6 (October 2026) invalidated earlier keys |
| | C. minisign 2.0 | Simple; Ed25519 or SLH-DSA keys | Not ML-DSA; released this month |
| | D. Sigstore cosign | No keys to keep | Classical only; ML-DSA is an open request |
| TLS provider | A. aws-lc-rs 1.20 | Hybrid key exchange; FIPS-validated code base | Ships [1.4 M lines](../spikes/dependency-audit.md) of C and assembly (measured, provisional) |
| | B. graviola 0.4.6 | Hybrid key exchange; no C; partly machine-checked | Calls itself "very new"; needs AVX2 and ADX on x86-64 |
| | C. ring 0.17, rustls-rustcrypto | Smaller | ring has no post-quantum support; the other has no stable release |
| Other server cryptography | A. aws-lc-rs as well | Already linked for email; FIPS-validated code base; one library to watch | C code for simple hashes |
| | B. RustCrypto | Pure Rust | We found reviews only of its AEAD crates, not of `sha2`, `hmac` or `hkdf` |

## Decision

### Permitted algorithms

| Purpose | Algorithm |
|---|---|
| TLS key exchange | X25519MLKEM768; fallback X25519, then P-256 |
| TLS 1.3 cipher suites | `TLS_AES_256_GCM_SHA384`, `TLS_CHACHA20_POLY1305_SHA256` |
| TLS certificate (ours) | ECDSA P-256; post-quantum once public authorities issue it |
| Data we encrypt (files, push payloads) | AES-256-GCM or ChaCha20-Poly1305, one per format |
| Database pages | The ChaCha20-Poly1305 scheme of SQLite3 Multiple Ciphers; AEGIS-256 only after an S-13 edit |
| Encrypting to an offline key (backups) | X25519 + ML-KEM-768 with a 256-bit content key, in a published format from a library that passes the rules below |
| Hash, MAC, key derivation | SHA-256, HMAC-SHA-256, HKDF-SHA-256; Argon2id only if the storage ADR allows passphrases |
| Passkey verification | ES256, ES384, RS256 (what ADR 0005 offers); EdDSA permitted; ML-DSA when the library and authenticators have it |
| Release signing | Ed25519 **and** ML-DSA-65 |

Anything else needs a new ADR, except what outside protocols fix: SHA-1 in the WebSocket handshake (not a security use), push sender tokens, app-store signing, Web Push encryption. None of these may be the only protection of message content or a secret.

### Code and agility

- One crate, `crates/crypto`, holds the table as code. No other first-party crate depends directly on a cryptography crate; CI checks this. Exceptions: the passkey module (ADR 0005) and the storage engine.
- Every stored hash, ciphertext and wrapped key carries an algorithm identifier. Encrypted formats authenticate it. Each key belongs to one algorithm, so changing an identifier cannot make a key work with another.
- **Changing an algorithm:** new data uses the new one at once. Old data is rewritten in the background, but the code that reads and verifies the old one stays, so skipping releases and restoring old backups keep working (O-4, O-5). Token hashes change when the token does.
- **Removing a reader** needs an ADR. The release that does it first finishes the rewrite as a blocking migration step, tested from every released version (T-5). Readers for backup and export formats stay as long as those backups are supported.
- Unknown identifiers are refused. The operator does nothing by hand.
- A database file has one cipher. Changing it is a copy migration during the upgrade, after the backup point; the storage ADR designs it.
- **No format of our own (S-14):** no first-party key combiner, chunking scheme or container format. age has a suitable hybrid recipient, but its specification fixes a 128-bit file key, so it needs an S-13 exception from the owner. The alternative is HPKE (RFC 9180). The storage ADR chooses and names the library.

### Choosing a library

- It must have a published independent review, FIPS 140-3 validation or machine-checked proofs; wide production use; a stable release; a static musl build (O-1). A TLS provider must also support X25519MLKEM768.
- Prefer a library already in the tree. One TLS provider per binary, passed explicitly. Today that means **aws-lc-rs for TLS and for everything `crates/crypto` does on the server**. RustCrypto remains inside webauthn-rs. Clients cannot all use aws-lc-rs; their libraries are chosen in the client ADRs under these same rules. Check graviola again when Q17 is decided.
- **S-14 gaps to accept:** the RustCrypto crates that webauthn-rs uses to verify passkeys. `p256` says it was never audited; for `p384`, `rsa`, `sha2` and the X.509 code we found no review. They only verify signatures and hold no secret. For SQLite3 Multiple Ciphers we found no audit; the storage ADR must confirm that choice.

### Randomness

- Everything our own server code generates comes from the kernel (`getrandom`) through one function. If it fails, the operation fails. Fixed-seed generators exist only in test builds. The TLS provider, webauthn-rs (challenges) and the C storage library use their own generators.
- Secrets are at least 256 bits. Random 96-bit nonces: at most 2^32 encryptions per key; `crates/crypto` counts where a key could reach that, and refuses beyond it.

### TLS towards clients

| | In-process | Behind a proxy |
|---|---|---|
| Versions, suites, groups | As in the table; TLS 1.3 only; no 0-RTT | The same, in the shipped proxy configuration |
| Plaintext | None | Only from proxy to server, on the same host or a private container network with nothing else on it (ADR 0007) |
| Seeing the negotiated group | A metric per group | The proxy's log (nginx `$ssl_curve`; Caddy documents none), never a trusted header |

- Only a client that does not offer the hybrid group may fall back. One that offers it but sends only an X25519 key share is asked again (HelloRetryRequest). rustls and Go do this; nginx needs `ssl_ecdh_curve "X25519MLKEM768 / X25519:prime256v1"`.
- `postmatter check-tls` (local CLI) connects to the configured public URL. It fails unless a hybrid-only client connects, a client as in the previous point ends up hybrid, an AES-128-only client is refused, a TLS 1.2-only client is refused, early data is refused, and the HSTS header arrives. TLS 1.2 matters most: nginx allows it by default. Run it at installation and after every proxy change.
- The server sends HSTS in both cases, `max-age` one year (proposed). No TLS-terminating CDN: it would read all traffic.

### Outbound TLS (SMTP and later clients)

- TLS 1.3 only, same suites and groups, hybrid offered first. The classical fallback is allowed because we do not control the peer; it is logged. Probed on 2026-12-22: Amazon SES, Gmail and Mailgun (port 587 only) negotiate this; **Postmark refuses TLS 1.3**, so it cannot be used.
- Implicit TLS or mandatory STARTTLS, never opportunistic. Certificate and host name are always checked; no setting turns this off. Roots are compiled in (`webpki-roots`, O-1). A private authority can be added in the configuration.

### Release signing

- Option A. `SHA256SUMS` lists every artifact, with the version in its name, plus the image digest and SBOM. It gets two detached signatures, and **both** must verify.
- The keys sign nothing else and never enter CI. The owner rebuilds the release, compares hashes (S-6), then signs offline. Build provenance from CI is an extra, not a replacement.
- Public keys are in the repository and install guide, and their fingerprints also in a place outside the forge. A release signed with the old key announces a new one. If a key is lost or stolen, the new fingerprints outside the forge are what counts, not the old signature.

## Consequences

- **Performance:** handshake cost not measured. The hybrid shares add about 2.3 KB per connection (calculated), which is why ADR 0002 counts P-NET-3 from after the WebSocket upgrade.
- **Dependencies:** `aws-lc-rs` (C and assembly) and `webpki-roots` (data only). The email and database crates are justified where they are chosen.
- **Operations:** compiled-in roots age, so an old binary may stop sending email. Verifying a release needs OpenSSL 3.5 or later.
- **Reversibility:** algorithms are cheap to change by design; signing keys and stored-format headers are not.

## Security considerations

- **Network observer:** recorded hybrid traffic stays safe if either X25519 or ML-KEM-768 holds. Fallback connections do not. Certificates are classical, so a future quantum computer could impersonate the server, but not read old recordings.
- **Stolen backup or disk:** 256-bit symmetric keys and hybrid recipients only. Mechanism and keys: storage ADR.
- **Compromised CI or forge:** cannot sign a release, but could replace the published keys for new users.
- **Surface and code (S-17, S-16):** no new route or port. aws-lc-rs, to be registered in ADR 0004, is the largest C component; no pure-Rust provider passes the rules.
- **Residual risks (acceptance proposed):** the S-14 gaps; classical passkeys and certificates; no revocation check on outbound certificates; a proxy misconfigured after the last `check-tls`.

## Verification

- S-1, S-13: CI runs `check-tls` against the server, each shipped proxy configuration, and deliberately broken ones that it must reject.
- Outbound: fake relays with TLS 1.2, a wrong name, an unknown root or no STARTTLS get no email. O-1: email works in an empty root filesystem.
- Agility: a test-only second algorithm is introduced. Upgrades that skip releases, an interrupted rewrite and an old backup all stay readable. Unknown or swapped identifiers fail.
- Release: a changed artifact, or a missing or wrong signature of either kind, fails. Published test vectors (Wycheproof) run in CI.

## Open questions

- Exempt a proxy's TLS session keys from "256-bit only" (S-13), which would allow Caddy? Proposed: no; use nginx or in-process TLS. (owner, with Q17)
- Accept the S-14 reading and the gaps above? Proposed: yes. (owner)
- Accept the ChaCha20 scheme of SQLite3 Multiple Ciphers as meeting S-13, although it is a composition of its own? Proposed: yes, confirmed in the storage ADR. (owner)
- Add the outside-protocol exceptions to S-13, and the proxy hop above to S-1? Proposed: yes. (owner)
- Is offline signing by the owner for every release acceptable? Proposed: yes. (owner)
- Require TLS 1.3 for email too, which S-1 does not say and which rules out relays such as Postmark? Proposed: yes; without email, recovery uses the CLI link (F-AUTH-8). (owner)

## References

- [Encrypted SQLite spike](../spikes/encrypted-sqlite.md), [RFC 10032 (AEGIS)](https://www.rfc-editor.org/rfc/rfc10032.html), [RFC 8291 (Web Push)](https://www.rfc-editor.org/rfc/rfc8291.html), [Multiple Ciphers AES-256-GCM](https://utelle.github.io/SQLite3MultipleCiphers/docs/ciphers/cipher_aes256gcm/), [Go crypto/tls](https://pkg.go.dev/crypto/tls#Config), [Caddy tls](https://caddyserver.com/docs/caddyfile/directives/tls), [nginx ssl](https://nginx.org/en/docs/http/ngx_http_ssl_module.html), [graviola](https://github.com/ctz/graviola), [AWS-LC FIPS](https://github.com/aws/aws-lc/blob/main/crypto/fipsmodule/FIPS.md), [NCC review of RustCrypto AEADs](https://www.nccgroup.com/research/public-report-rustcrypto-aesgcm-and-chacha20pluspoly1305-implementation-review/), [openssl-pkeyutl](https://docs.openssl.org/3.5/man1/openssl-pkeyutl/), [OpenSSH releases](https://www.openssh.com/releasenotes.html), [cosign ML-DSA issue](https://github.com/sigstore/cosign/issues/5269)
