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
- **Decided by the owner on 2026-12-22:** the server sends directly, because the
  only planned installation is the publisher's own (Q1). No Web Push, because it
  needs an exception to S-17. Clearing is best effort on iOS. F-NOTIF-2, -4 and
  -5 are edited to match.

## Options considered

| Option | For | Against |
|---|---|---|
| A. Server sends directly to APNs/FCM | No relay to run or trust | Other operators need their own app builds and accounts; the server holds the push keys |
| B. Relay, encrypted payload | Works if the phone cannot reach the server; extension needs no session | A second internet-facing service to run; a key per device; relay sees metadata |
| C. Content-free wake-up, app fetches | No payload cryptography | Extension needs a session and network; generic text if the fetch fails |
| D. Web Push or UnifiedPush only | No developer account | iOS: Home Screen web apps only, no UnifiedPush; endpoints on any host |

## Decision

Option A, with B's encrypted payload, because Apple and Google are relays too.
No Web Push and no UnifiedPush.

### Sending

- The server connects to `api.push.apple.com`, `fcm.googleapis.com` and
  `oauth2.googleapis.com` only. Hosts are compiled in; no redirects. All three
  negotiated TLS 1.3 with hybrid key exchange when probed on 2026-12-22.
- The operator supplies the APNs signing key and the FCM service account as
  files outside the data directory, readable only by the server's user. Push is
  off without them.
- Proposed limit: 60 pushes an hour per device, clears not counted. Beyond it,
  one "New messages" push, then none until the hour ends.

### Mobile payload

- The device creates a 256-bit key and sends it with its push token to its
  own server, over its session. No public-key step, so it is post-quantum safe.
- AES-256-GCM, random 96-bit nonce, authenticated version, key ID and server ID.
  Plaintext is cut and padded to 2,048 bytes, about 2,800 encoded (calculated).
- It holds IDs, sender, conversation name, text and unread count, no images.
  iOS gets an alert reading "New message", which the extension replaces;
  Android a high-priority data message. "New message" stays if decryption fails.

### Browsers

- Notifications only while a tab is open (F-NOTIF-2), made by the client from
  socket events. Nothing is sent to a push service.

### Lifecycle, clearing and failure

- A registration belongs to one device session. Sign-out, revocation, expiry
  and deactivation delete it, its key and its queued pushes; so does a reply from
  Apple or Google that the token is no longer valid.
  On expiry one last push, without content, asks the user to sign in again.
- Receiving a push does not count as session use (S-9), so an unopened app still
  expires. That also bounds the age of a key.
- At every launch, and when the epoch changes (ADR 0001), the app sends its key
  ID and token hash. If the server does not know them, for example after a
  restore or a wrong "invalid token" reply, the app registers again with a new key.
- The app also makes a new key after 30 days, or after a failed decryption. The
  old key is kept 7 days; pushes expire after 3 (all proposed).
- **Clearing (F-NOTIF-4):** Android gets an encrypted clear message
  at normal priority, as FCM demotes apps that misuse high priority. iOS gets a
  badge-only push and at most two silent clears an hour, and later alerts list
  what to clear.
- Pushes queue in memory after commit: at most 10,000, retried for 10 minutes
  (proposed), then dropped. The registration is checked again before each
  send. An outage or restart loses alerts, never messages.

### Reserved in M0

- A random 128-bit `server_id`, stable across restores.
- A device record per session; push platform is an open set of values.
- Mentions stored at write time; notification settings per user (with room for
  a schedule, F-NOTIF-6) and per conversation.
- An authenticated route for registration (not built).

## Consequences

- **Operations:** no extra service. P-SRV-1 must hold with push on (not measured).
- **Other operators** cannot use the published apps' push: only the publisher has
  the keys. They need their own app builds and developer accounts.
- **Dependencies:** the server needs an outbound HTTPS client with compiled-in
  root certificates, so a TLS provider whatever Q17 decides. Android needs FCM.
- **Reversibility:** good. The payload is already unreadable to a relay, so a
  gateway for other operators could be added later without an app change.

## Security considerations

- **Apple and Google** see token, time, kind and the iOS clear badge count. They
  can drop, delay or replay pushes (apps ignore IDs already shown), but not read
  or forge content.
- **Stolen server:** the thief can send pushes to every install of the app whose
  token they have, until the APNs key and service account are revoked. The key
  should be limited to this app.
- **Exposed surface (S-17):** outbound connections only; one authenticated route.
- **Authorisation (S-2):** membership and session are checked when the payload
  is built, and again before each send.
- **Cryptography (S-13):** sender tokens can only use classical signatures (ES256
  for Apple, RS256 for Google), an accepted exception.
- **Residual risk (acceptance proposed):** the metadata above, including timing
  that hints at who talks to whom; late clearing; no forward secrecy per key;
  a push already handed to Apple or Google cannot be recalled for up to 3 days.

## Verification

- Fake push services see no text, names or IDs, and one payload size (F-NOTIF-5, S-5).
- No push with content is sent after sign-out, revocation, expiry, mute or
  removal, also from a queue filled while a push service was down (F-AUTH-3, S-2).
- After a restore from an old backup, or a push service that calls
  every token invalid, each device gets readable pushes again at next launch (O-4).
- Other hosts and redirects are refused (S-19); no connection without push keys.
- P-SRV-1 holds with the push services down. An M6 spike tests iOS on real devices.

## Open questions

None. The owner's decisions are listed under Context.

## References

- REQUIREMENTS §3.8, §7, §9; [prior-art report](../../reports/Rust%20team%20chat%20prior%20art.md)
- Apple: [payload](https://developer.apple.com/documentation/usernotifications/generating-a-remote-notification), [extension](https://developer.apple.com/documentation/usernotifications/modifying-content-in-newly-delivered-notifications), [silent pushes](https://developer.apple.com/documentation/usernotifications/pushing-background-updates-to-your-app)
- [FCM](https://firebase.google.com/docs/cloud-messaging/customize-messages/set-message-type)
