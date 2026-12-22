# 0005. Passkey sign-in, recovery and sessions

- **Status:** Proposed
- **Date:** 2026-12-22
- **Requirements:** F-AUTH-1 … F-AUTH-3, F-AUTH-5, F-AUTH-8, F-ADM-3, S-2, S-4, S-8 … S-11, S-13, S-14, S-17, C-7
- **PROCESS §8 item:** 9, 19
- **Supersedes / related:** cryptography policy (ADR 0006), exposed surface (ADR 0007)

## Context

- "Enrol-only" recovery (F-AUTH-8) alone does not protect an account whose mailbox is stolen: the thief enrols, then signs in.
- Native apps cannot use passkeys directly for a domain unknown at build time (C-7), nor claim its `https` links.
- **Conflict, S-14:** it asks for audited cryptography, but every library below uses the `p256` crate, which says it never was.
  webauthn-rs already reported its SUSE audit in 0.4.5, before 0.6 replaced OpenSSL with such crates.

## Options considered

Our own verification code is ruled out by S-14. Crate counts: `cargo tree`, normal dependencies, each library alone.

| WebAuthn library | For | Against |
|---|---|---|
| A. webauthn-rs 0.6.3 | Since 2019, several maintainers, audited (see above) | 151 crates; ML-DSA only planned (upstream issue 617) |
| B. passkey-auth 0.3.2 | 94 crates; ML-DSA option | Seven months old, one author, no audit found |
| C. structured-webauthn 0.1.1, passki 0.5.1 | 91 and 68 crates; the first has ML-DSA | Under a year old, one main author each, no audit found |

## Decision

Option A, behind one internal module: review and real-world use matter more here than crate count.

- The RP ID is the exact host of the configured public URL, the only accepted origin. Emailed links use it, never the `Host` header.
- Sign-in is **usernameless** (discoverable passkeys, empty `allowCredentials`), so there is no name to probe. User verification is
  required, attestation is `none`, the user handle is a random UUID.
- The library discourages discoverable passkeys and forces autofill, so we override `residentKey` and `mediation`. Usernameless
  sign-in needs its `conditional-ui` preview feature. A test fails if an upgrade changes any of this.
- Challenges are single-use, in memory. Our code expires them after 5 minutes; the library does not. One source (an IPv4 address or an
  IPv6 /48) holds at most 20 and replaces its own oldest first; 4,096 in total, then the oldest go (proposed). Step-up challenges are
  stored with the session, outside this pool, so a flood of sign-in starts cannot remove them.
- A user has at most 20 passkeys and cannot remove the last usable one. Credential IDs are unique server-wide.

### Enrolment and recovery

**Only a verified passkey assertion leads to a session.** Every link only enrols; the user then signs in.

| Link | Issued by | Valid | New passkey usable |
|---|---|---|---|
| Invite, carries the role | Owner or admin; only owners invite owners | 7 days | At once |
| Email recovery | The user, by address | 15 minutes | After a 24-hour hold |
| First owner, or recovery without email | Local CLI, never the log | 1 hour | At once |

- Link tokens: 32 random bytes, stored as SHA-256, in the URL **fragment** to stay out of logs, consumed when the passkey is stored.
- An email address counts once confirmed by a link opened while signed in. A change notifies the old one.
- Recovery leaves existing sessions and passkeys alone, so it cannot silence the real user. When it enrols a passkey, the address, the
  user's sessions and all owners are told at once and on its first use. In-app notices stay until acknowledged.
- During the hold, any session of the user, or an owner or admin, can **deny**, which deletes the passkey. Turning email recovery off
  as well needs a step-up by the user, or an owner or admin, who can also turn it on again. Otherwise the holder of a stolen, signed-in
  phone could lock the user out of recovery. Only the user can **approve** early, with an existing passkey.
- Owners and admins can end all sessions of a user without deactivating the account. That is how someone who lost their only device
  gets the thief signed out before the hold ends.
- Departing from F-ADM-3, the web UI cannot issue recovery links or change another user's email: admins could then break S-8.

### Sessions

- A token is 32 random bytes, base64url, stored as SHA-256 on a device record. Role and account state are read on every request. Expiry:
  30 days idle, 180 days absolute (proposed); an open socket counts as use, fetching a push notification does not (ADR 0010).
- **Rotation:** a response header tells clients to call `rotate` once the token is 24 hours old. The old one works until the new one is first used, plus 60 s for
  other tabs. No second replacement is issued while an unused one is under 60 s old. An old token used after that ends the session and
  notifies the user: it was copied, or a client restored it.
- Changing passkeys, email or roles, approving a recovery, inviting, deactivating and ending another user's sessions need a **step-up**:
  an assertion in the last 5 minutes by a passkey of the session's own user. Only owners can make or remove owners and admins.
- Revoking, signing out and deactivating apply from the next request and, like expiry, close the session's sockets within 1 s with a
  "signed out" code, or an "expired" code after expiry; HTTP replies make the same difference. On "signed out" the client deletes its
  local data; after expiry it keeps unsent messages for the same user (ADR 0009). Deactivating also voids the user's links.
- Cookie: `__Host-session`, `Secure; HttpOnly; SameSite=Strict; Path=/`, `Max-Age` up to absolute expiry.
- **CSRF:** every request except GET and HEAD, sign-in included, and every WebSocket upgrade needs an `Origin` equal to the public URL; `SameSite`
  alone lets sibling subdomains through. GET and HEAD never change state.
- Only requests with `Authorization: Bearer` (native clients), and the native code exchange, may omit `Origin`. A token works only for its
  own client kind, and a request with both credentials is refused.
- The socket authenticates on upgrade, never by URL. It survives rotation, and is registered before the session check, so revocation
  cannot miss it.
- **Uniform:** failed sign-ins (unknown, invalid, held, deactivated) give one error, bad links another. Recovery replies before any lookup.
- **Limits (proposed):** per IP (IPv6 /64, and ten times as much per /48), 10 starts, 10 finishes and 10 code exchanges a minute, 10 recovery requests an hour. Past 3
  emails an hour to one address, more are dropped silently.

### Native sign-in (built in M6)

- The app opens `/native-sign-in` on the server in the system browser (iOS `ASWebAuthenticationSession`, Android Auth Tab, else Custom
  Tabs), never a web view, with `state` and a PKCE S256 challenge (RFC 7636, RFC 8252).
- The page names the app, always asks for a fresh passkey assertion, sets no cookie, and returns a one-time code (32 random bytes, stored
  hashed, valid 60 s) to a fixed callback. An app that intercepts it lacks the PKCE verifier. The app checks `state` and server origin,
  then swaps code and verifier for a session. Polling was rejected: a remote attacker could send a victim the link and get the session.
- Step-up in an app opens the same page with a one-time ticket for the existing session. It confirms that session and creates no new one.

## Consequences

- **Performance:** one indexed lookup per request (not measured). Last use is written at most hourly.
- **Restore (O-4):** restoring a backup ends all sessions, because the backup may predate revocations. Moving a cleanly stopped data
  directory does not. Deactivations and passkey removals made after the backup are lost; the restore command says so.
- **Browser policy (ADR 0008):** needs `publickey-credentials-get` and `publickey-credentials-create` for our own origin.
- **Operations:** a new domain invalidates every passkey, so every user needs recovery. Email needs SMTP over verified TLS. Behind a
  proxy, limits need the client IP from a trusted proxy.
- **Protocol (O-12, O-5):** the token is opaque, so its format can change. Each release tests that it reads older stored passkeys.
- **Dependencies:** webauthn-rs, the largest in the [audit](../spikes/dependency-audit.md); no C. ADR 0004 registers its `unsafe`.
- **Reversibility:** limits are easy to change, the RP ID is not. Revisit the library if its ML-DSA support stalls.

## Security considerations

- **Stolen inbox:** gives a held passkey, and the account only if nobody reacts within 24 hours.
- **Stolen device or backup:** a device's session works until revoked, but cannot add a passkey. It can delete a held recovery passkey, so
  a user without another session needs an owner or admin to end it. A backup holds no usable token.
- **Exposed surface (S-17):** six unauthenticated `POST`s under `/v1/auth/`, bodies capped at 64 KiB (proposed): `sign-in/start`,
  `sign-in/finish`, `enrol/start`, `enrol/finish`, `recover`, `native/token`. The sign-in, link and `/native-sign-in` pages are the
  static app shell.
- **Cryptography (S-13):** offers the library's ES384, RS256 and ES256; no post-quantum yet. Adding it needs new passkeys, no migration.
- **Residual risks (acceptance proposed):**
  - The unaudited curve crates. They only verify signatures here, so they hold no secret key.
  - An unnoticed mailbox thief gets the account after 24 hours. A stolen passkey-sync account may give it at once.
  - A flood from many networks can still push out sign-in challenges. Existing sessions keep working.
  - A malicious app can pose as ours in native sign-in. Only a build for one fixed domain, with claimed `https` callbacks, avoids it.

## Verification

- S-19: cookie, `Origin` and rate-limit tests; same responses for known and unknown accounts; only `sign-in/finish` and `native/token`
  create sessions; step-up is enforced. All six routes are fuzzed (T-10).
- Races and recovery: rotation with parallel tabs, a lost response, a reused old token; revocation during a socket upgrade; hold, deny
  from a stolen session, recovery after an admin ends it, approve, notices, a challenge flood from one /48, restore, link reuse, two simultaneous finishes. End-to-end with virtual authenticators (T-4); manual checks on real devices.

## Open questions

- Accept the 24-hour hold, which F-AUTH-8 does not mention? Proposed: yes; the CLI link skips it. (owner)
- Accept the S-14 gap for the curve crates? Proposed: yes, recorded in ADR 0006. (owner)
- Accept CLI-only recovery links and self-only email changes (F-ADM-3)? Proposed: yes. (owner)

## References

- [Dependency audit](../spikes/dependency-audit.md), [prior-art report](../../reports/Rust%20team%20chat%20prior%20art.md), [webauthn-rs](https://github.com/kanidm/webauthn-rs), [WebAuthn 3](https://www.w3.org/TR/webauthn-3/), [RFC 8252](https://www.rfc-editor.org/rfc/rfc8252), [Auth Tab](https://developer.chrome.com/docs/android/custom-tabs/guide-auth-tab)
