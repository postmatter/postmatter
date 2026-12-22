# 0002. Sync protocol and resume

- **Status:** Proposed
- **Date:** 2026-12-22
- **Requirements:** C-3 … C-6, F-CONV-2, F-MSG-2, F-MSG-5, F-MSG-7, O-12,
  S-2 … S-4, S-10, S-17, P-SRV-1, P-SRV-3, P-SRV-4, P-SRV-7, P-NET-1 … P-NET-4
- **PROCESS §8 item:** 4
- **Supersedes / related:** builds on [0001](0001-message-identity.md)

## Context

- 0001 gives one cursor (`change_id`) and an epoch, but IDs have random gaps,
  so a client cannot see from them that an event is missing.
- 0001 also requires that no response depends on changes the user may not
  see. That includes the decision that a client is too far behind.
- Mobile clients drop the socket in the background, so resume is the common
  case, not the exception.
- A clean restart keeps the epoch, so resume should survive one.

## Options considered

All use REST for commands and history, and one WebSocket for events.

| Option | For | Against |
|---|---|---|
| A. In-memory replay buffer | Fast; no storage | Lost on restart, so every upgrade makes all clients resnapshot |
| B. Durable event log | Exact history of events | Second copy of all content to encrypt, prune and purge on delete |
| C. Replay from current state: rows with `change_id` > cursor | No log; survives restarts; repeated changes collapse into one | Rows cannot be hard-deleted; intermediate states are not replayed |

Commands over the socket were rejected: a second write path, without HTTP
status codes. Server-sent events were rejected: no client heartbeat reply or
typing signal on the same connection.

## Decision

Option C: resume and live delivery send the same thing, so there is one path
to get right.

### Events

- Every synced row (message, conversation, membership, user, read state)
  stores its latest `change_id`. A change to a message's reactions updates
  the message row.
- A synced event carries the row's **full new state**. Clients apply it only
  if its `change_id` is higher than the one they hold. REST responses carry
  `change_id` and merge by the same rule.
- Synced rows are never hard-deleted; they become tombstones. Exception: the
  messages of a deleted conversation, whose own tombstone stays.
- One visibility function decides what a user may see, used by snapshot,
  resume, live delivery and REST. The sync set is: the user's conversations
  and their messages, public channel metadata, user profiles, and the user's
  own memberships and read state.
- Typing and presence are ephemeral: no `change_id`, never replayed, and the
  server may skip them under load.

### Connecting

1. Without a usable cursor, the client calls `GET /v1/sync/snapshot`: the
   sync set without messages, plus epoch and cursor, read in one transaction.
   It replaces all local synced state, cached history included; unsent
   messages stay. The old view stays on screen until its replacement loads.
2. The client opens `/v1/sync/socket` (in parallel with step 1 if it likes)
   and sends `resume {protocol, epoch, cursor}` within 30 s. Cursors never go
   in a URL.
3. The server subscribes the connection to live events and queues them, then
   reads the missed rows in one read transaction. It sends those in
   `change_id` order, then `ready`, then queued events newer than that
   transaction.
4. If the epoch or cursor is invalid (0001), or more than 1,000 *visible* rows
   changed, it sends `resync` instead, without a reason. The client goes to
   step 1 and sends `resume` again on the same socket.

**Resume query.** One index range per conversation on
`(conversation_id, change_id)`, merged, stopping at 1,001 rows. Never a scan
of a server-wide index: its cost and cut-off would depend on hidden activity.

### Missed events

- The server never drops a synced event. A connection whose outbound queue
  exceeds 256 events or 1 MiB is closed, and the client resumes.
- Every 30 s the server sends `heartbeat {sent}`, the number of event frames
  sent on this connection; the client answers at once. If the count matches,
  the client records its cursor as confirmed. If not, it reconnects from the
  last confirmed cursor.
- Counting per connection, not numbering events, lets one serialised event be
  shared by all recipients (two forms: `client_id` is only for the sender).
- Either side closes after 60 s without a frame from the other. Clients
  reconnect after a random delay of up to 1 s, doubling to 30 s.

### Client rules

- Only the event stream and snapshots move the cursor, never a REST response.
  The cursor is saved in the same local transaction as the rows it covers.
- A message event outside the cached ranges, and not newer than the latest
  one, is ignored. While a history request is in flight, events for that
  conversation are also held and applied after the page; otherwise an edit
  can be lost between the two.

### Joining and leaving

- A membership change is an event to the user it concerns. Live delivery
  applies it in commit order, so nothing after a removal is sent.
- On removal or leaving, the client deletes that conversation's cached
  messages and discards history responses in flight.
- On joining, older history comes from REST; the cursor is unaffected.

### Format and limits

- JSON text frames, `{type, data}`. No WebSocket compression; the snapshot
  uses HTTP compression.
- Incoming frames and messages are capped at 4 KiB, because clients send only
  `resume`, heartbeat replies and typing. The read buffer is 4 KiB. The
  [memory spike](../spikes/ws-memory.md) suggested a 64 KiB cap, assuming
  larger messages.
- Clients ignore unknown event types and fields. A client whose update adds a
  synced type takes a new snapshot, because its cursor has already passed
  those rows.

## Consequences

- **Storage ADR:** needs the index above, tombstones, and read transactions
  that do not block the writer.
- **Thread and read-state ADR:** thread summaries and read positions must fit
  "full row state with a `change_id`". It also defines the unread data in the
  snapshot.
- **Performance:** not measured. A reaction resends the whole message. A
  resume costs one index probe per conversation, at most 500 on the reference
  dataset. The walking skeleton measures the P-… budgets above; the 1,000
  row, 256 event and 1 MiB limits are proposals to tune there.
- **Operations:** a clean restart causes resumes, not snapshots; the random
  delay spreads them out.
- **Protocol (O-12):** changes within `/v1` only add. An unsupported
  `protocol` closes the socket with a code that means "update the client".
- **Dependencies:** none beyond the HTTP/WebSocket framework (own ADR).
- **Reversibility:** limits are easy to change; full-state events and the
  tombstone rule are not, once clients ship.

## Security considerations

- **Exposed surface (S-17):** two new routes, both needing a session. The
  socket also checks `Origin` before the upgrade (S-10).
- **Authorisation (S-2):** membership is checked per event at delivery, not
  only at connect. Revoking a session or deactivating a user closes its
  sockets at once.
- **Malicious member:** the 1,000 row limit counts visible rows only and
  `resync` gives no reason, so neither reveals hidden activity.
- **Untrusted input, abuse (S-3, S-4):** proposed limits are 20 sockets per
  user, 2,000 in total, 30 resumes and 10 snapshots per user per minute, and
  4 resumes or snapshots running at once. Malformed or binary frames close
  the socket.
- **Stolen device:** leaving a channel removes its cached messages only once
  the device reconnects.
- **Residual risks (acceptance proposed):**
  - A modified client can keep anything it has already received.
  - Response time under load can hint at total server activity.
  - Snapshot compression lets a network observer who is also a member try to
    guess content from its size. `SameSite=Strict` stops other sites from
    triggering the requests this needs, and the snapshot holds no secrets
    such as tokens.
- `docs/THREAT-MODEL.md` does not exist yet; these points go in when it does.

## Verification

- Model-based test: random posts, edits, deletes, reactions, joins, leaves,
  history fetches, disconnects and restarts. Each client's state always
  equals a fresh snapshot plus history (C-5).
- Fault injection: a dropped event is detected at the next heartbeat and
  repaired.
- Security (S-19): the 0001 test that hidden activity changes nothing covers
  resume just below and above 1,000 rows; no event arrives after a removal;
  revocation closes the socket; a foreign `Origin` is refused.
- Fuzzing of incoming frames (T-10).
- Load: all 400 clients reconnect at once; a stalled client is closed and
  does not slow others (P-SRV-1, P-SRV-4, P-SRV-7).

## Open questions

- **P-NET-3 (owner):** does "resume ≤ 1 KB" include connection setup? It
  cannot: the hybrid post-quantum key shares that S-13 prefers take about
  2.3 KB alone. Proposed: count from after the WebSocket upgrade, by an edit
  to REQUIREMENTS §5.

## References

- [WebSocket memory spike](../spikes/ws-memory.md)
- [Prior-art report](../../reports/Rust%20team%20chat%20prior%20art.md):
  Discord resume, Zulip event queues and convergence test
