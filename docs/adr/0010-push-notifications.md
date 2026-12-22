# 0010. Push notification architecture

- **Status:** Proposed
- **Date:** 2026-12-22
- **Requirements:** F-NOTIF-1 … F-NOTIF-6, F-AUTH-3, F-AUTH-5, O-4, S-2, S-4,
  S-5, S-9, S-13, S-17
- **PROCESS §8 item:** 11 (shape in M0, built in M6)
- **Supersedes / related:** ADR 0005 (sessions), 0006 (algorithms), 0007 (surface)

## Context

- Only the app's publisher holds the APNs and FCM keys. Both take 4,096 bytes.
- An iOS extension can decrypt visible alerts only, in about 30 s. Silent
  pushes are not guaranteed; Apple advises at most two or three per hour.
- **Conflicts:** Q1 allows direct sending with the owner's accounts, F-NOTIF-5
  does not. S-17 bans fetching user-supplied URLs, and a Web Push endpoint is
  one. Web Push encryption is fixed to P-256 and AES-128, against S-13.
  F-NOTIF-4 cannot be guaranteed on iOS or in a closed browser.

## Options considered

| Option | For | Against |
|---|---|---|
| A. Server sends directly to APNs/FCM | No relay | Fails F-NOTIF-5 for other operators: needs the publisher's keys |
| B. Relay, encrypted payload | Works if the phone cannot reach the server; extension needs no session | A second internet-facing service to run; a key per device; relay sees metadata |
| C. Content-free wake-up, app fetches | No payload cryptography | Extension needs a session and network; generic text if the fetch fails |
| D. Web Push or UnifiedPush only | No developer account | iOS: Home Screen web apps only, no UnifiedPush; endpoints on any host |

## Decision

B for the mobile apps; C, without a relay, for closed browsers. No UnifiedPush.

### Gateway (the relay)

- A separate small binary run by the app's publisher, used by every
  installation. It has no database and does not log tokens or payloads.
- One route takes one push and replies `accepted`, `gone` or `retry`.
- Each server creates a 256-bit random credential; the publisher puts its
  SHA-256 hash on an allow-list. There is no registration endpoint.
- Proposed limits: 600 pushes a minute per server, 60 an hour per token.

### Mobile payload

- The device creates a 256-bit key and sends it with its push token to its
  own server, over its session. No public-key step, so it is post-quantum safe.
- AES-256-GCM, random 96-bit nonce, authenticated version, key ID and server ID.
  Plaintext is cut and padded to 2,048 bytes, about 2,800 encoded (calculated).
- It holds IDs, sender, conversation name, text and unread count, no images.
  iOS gets an alert reading "New message", which the extension replaces;
  Android a high-priority data message. "New message" stays if decryption fails.

### Web Push

- The push is empty. The service worker fetches the notification from its own
  server with the session cookie, so the weaker encryption is not used.
- The server posts only to compiled-in hosts: `fcm.googleapis.com`,
  `updates.push.services.mozilla.com`, `*.push.apple.com`,
  `*.notify.windows.com`. HTTPS only, public addresses only, no redirects.

### Lifecycle, clearing and failure

- A registration belongs to one device session. Sign-out, revocation, expiry
  and deactivation delete it, its key and its queued pushes; so does `gone`.
  On expiry one last push, without content, asks the user to sign in again.
- Fetching a notification does not count as session use (S-9), so an unopened
  app or closed browser still expires. That also bounds the age of a key.
- At every launch, and when the epoch changes (ADR 0001), the app sends its key
  ID and token hash. If the server does not know them, for example after a
  restore or a false `gone`, the app registers again with a new key.
- The app also makes a new key after 30 days, or after a failed decryption. The
  old key is kept 7 days; pushes expire after 3 (all proposed).
- **Clearing (F-NOTIF-4):** Android gets an encrypted clear message
  at normal priority, as FCM demotes apps that misuse high priority. iOS gets a
  badge-only push and at most two silent clears an hour, and later alerts list
  what to clear. Browsers clear at the next push or when opened, because
  Safari revokes subscriptions that receive silent pushes.
- Pushes queue in memory after commit: at most 10,000, retried for 10 minutes
  (proposed), then dropped. The registration is checked again before each send. An outage or restart loses alerts, never messages.

### Reserved in M0

- A random 128-bit `server_id`, stable across restores.
- A device record per session; push platform is an open set of values.
- Mentions stored at write time; notification settings per user (with room for
  a schedule, F-NOTIF-6) and per conversation.
- Authenticated routes for registration and pending notifications (not built).

## Consequences

- **Operations:** one more service for the publisher; push is off by default.
  P-SRV-1 must hold with push on (not measured).
- **Dependencies:** the server needs an outbound HTTPS client with compiled-in
  root certificates, so a TLS provider whatever Q17 decides. Android needs FCM.
- **Reversibility:** direct sending could replace the gateway with no app change.

## Security considerations

- **Relay, Apple, Google** see token, time, kind and the iOS clear badge count;
  the relay also sees the sending server. They can drop, delay or replay
  pushes (apps ignore IDs already shown), but not read or forge content.
- **Stolen gateway:** can send "New message" to tokens it sees; replace its keys.
  A stolen server exposes push keys, but also the messages themselves.
- **Exposed surface (S-17):** the gateway is a new service, one authenticated route.
- **Authorisation (S-2):** membership and session are checked when the payload
  is built, and again before each send.
- **Cryptography (S-13):** the gateway link is TLS 1.3 with hybrid key exchange.
  APNs, FCM and Web Push sender tokens can only use classical signatures.
- **Residual risk (acceptance proposed):** the metadata above, including timing
  that hints at who talks to whom; late clearing; no forward secrecy per key;
  a push already handed to Apple or Google cannot be recalled for up to 3 days.

## Verification

- A fake gateway sees no text, names or IDs, and one payload size (F-NOTIF-5, S-5).
- No push with content is sent after sign-out, revocation, expiry, mute or
  removal, also from a queue filled while the gateway was down (F-AUTH-3, S-2).
- After a restore from an old backup, or a gateway that answers `gone` to
  everything, each device gets readable pushes again at next launch (O-4).
- Private addresses, other hosts, redirects and DNS changes are refused (S-19).
- P-SRV-1 holds with the gateway down. An M6 spike tests iOS on real devices.

## Open questions

- Owner (all four): make F-NOTIF-4 best effort on iOS and closed browsers? Yes.
- Allow the Web Push host list under S-17? Proposed: yes, or drop Web Push.
- Run the gateway although Q1 allows direct sending? Proposed: yes (F-NOTIF-5).
- Open the gateway to any server? Proposed: no, allow-list until someone asks.

## References

- REQUIREMENTS §3.8, §7, §9; [prior-art report](../../reports/Rust%20team%20chat%20prior%20art.md)
- Apple: [payload](https://developer.apple.com/documentation/usernotifications/generating-a-remote-notification), [extension](https://developer.apple.com/documentation/usernotifications/modifying-content-in-newly-delivered-notifications), [silent pushes](https://developer.apple.com/documentation/usernotifications/pushing-background-updates-to-your-app)
- [FCM](https://firebase.google.com/docs/cloud-messaging/customize-messages/set-message-type), [RFC 8030](https://www.rfc-editor.org/rfc/rfc8030), [RFC 8291](https://www.rfc-editor.org/rfc/rfc8291), [WebKit Web Push](https://webkit.org/blog/12945/meet-web-push/)
