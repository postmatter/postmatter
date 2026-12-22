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
   reads the missed rows into memory in one read transaction and closes it
   before sending, so a slow client cannot hold up WAL checkpoints. It sends
   the rows in `change_id` order, then `ready`, then queued events newer than
   that transaction.
4. If the epoch or cursor is invalid (0001), or the changed *visible* rows
   exceed 1,000 or 1 MiB, it sends `resync` instead, without a reason. The
   client goes to step 1 and sends `resume` again on the same socket.

**Resume query.** One index range per conversation on
`(conversation_id, change_id)`, merged, stopping once a limit is passed. Never
a scan of a server-wide index: its cost and cut-off would depend on hidden
activity.

### Missed events

- The server never drops a synced event. A connection whose queue of live
  events exceeds 256 events or 1 MiB is closed, and the client resumes.
  Replayed rows do not count towards this; they have the limits in step 4 and
  must be sent within 30 s. Otherwise a client far behind would loop.
- Every 30 s the server sends `heartbeat {sent}`, the number of event frames
  sent on this connection; the client answers at once. If the count matches,
  the client records its cursor as confirmed. If not, it reconnects from the
  last confirmed cursor.
- The count catches events lost after they were queued. It cannot catch an
  event wrongly never queued for a user; the model-based test covers that.
- Counting per connection, not numbering events, lets one serialised event be
  shared by all recipients (two forms: `client_id` is only for the sender).
- Either side closes after 60 s without a frame from the other. Clients
  reconnect after a random delay of up to 1 s, doubling to 30 s.

### Client rules

- Only the event stream and snapshots move the cursor, never a REST response.
  The cursor is saved in the same local transaction as the rows it covers.
- A message event inside a cached range updates it. A new message, meaning
  one whose `message_id` is above the cursor the client resumed with, extends
  the range that reaches the newest message, or starts one if there is none.
  A range loaded around an old message is never extended this way. Other
  message events are ignored.
- While a history request is in flight, events for that conversation are also
  held and applied after the page; otherwise an edit can be lost between them.

### Joining and leaving

- A membership change is an event to the user it concerns, and carries the
  conversation row too. That row may have an old `change_id` and have been
  hidden until now, so nothing else would send it. General rule: a change that
  makes older rows visible must carry them or tell the client to fetch them.
- Live delivery applies membership in commit order, so nothing after a
  removal is sent.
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
  synced type or field takes a new snapshot, because its cursor has already
  passed those rows.

## Consequences

- **Storage ADR:** needs the index above, tombstones, and read transactions
  that do not block the writer.
- **Thread and read-state ADR:** thread summaries and read positions must fit
  "full row state with a `change_id`". It also defines the unread data in the
  snapshot.
- **Performance:** not measured. A reaction resends the whole message. A
  resume costs one index probe per conversation, at most 500 on the reference
  dataset. The walking skeleton measures the P-… budgets above; the row,
  event, size and time limits are proposals to tune there.
- **P-NET-3** now counts from after the WebSocket upgrade (REQUIREMENTS §5,
  edited with this ADR): the hybrid key shares S-13 prefers take about 2.3 KB
  alone, so the budget could not include connection setup.
- **Operations:** a clean restart causes resumes, not snapshots; the random
  delay spreads them out.
- **Protocol (O-12):** changes within `/v1` only add. An unsupported
  `protocol` closes the socket with a code that means "update the client". It is
  the same number as the client level of ADR 0003.
- **Dependencies:** none beyond the HTTP/WebSocket framework (own ADR).
- **Reversibility:** limits are easy to change; full-state events and the
  tombstone rule are not, once clients ship.

## Security considerations

- **Exposed surface (S-17):** two new routes, both needing a session. The
  socket also checks `Origin` before the upgrade (S-10); only native clients
  that send a bearer token may omit it (ADR 0005).
- **Authorisation (S-2):** membership is checked per event at delivery, not
  only at connect. A session that is revoked or
  expires, or a deactivated user, has its sockets closed at once. Typing
  signals are checked for membership and rate-limited.
- **Malicious member:** the resume limits count visible rows only and
  `resync` gives no reason, so neither reveals hidden activity.
- **Untrusted input, abuse (S-3, S-4):** proposed limits are 20 sockets per
  user, 2,000 in total, 30 resumes and 10 snapshots per user per minute, 1
  resume or snapshot at a time per user, and 4 database reads for them at a
  time overall; others wait. Malformed or binary frames close the socket.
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
- Fault injection: an event dropped after queueing is detected at the next
  heartbeat and repaired.
- Resume just below every limit completes on a slow connection; just above, it
  resyncs. Being added to an old private channel, online and offline, delivers
  its name and topic (F-CONV-2, F-CONV-6).
- Security (S-19): the 0001 test that hidden activity changes nothing covers
  resume just below and above 1,000 rows; no event arrives after a removal;
  revocation closes the socket; a foreign `Origin` is refused.
- Fuzzing of incoming frames (T-10).
- Load: all 400 clients reconnect at once; a stalled client is closed and
  does not slow others (P-SRV-1, P-SRV-4, P-SRV-7).

## Open questions

None.

## References

- [WebSocket memory spike](../spikes/ws-memory.md)
- [Prior-art report](../../reports/Rust%20team%20chat%20prior%20art.md):
  Discord resume, Zulip event queues and convergence test
