# 0001. Message identity, ordering and sync cursor

- **Status:** Proposed
- **Date:** 2026-12-22
- **Requirements:** F-MSG-2 … F-MSG-5, F-CONV-2, C-3 … C-6, O-4, O-10,
  P-SRV-1, P-SRV-2, P-NET-3
- **PROCESS §8 item:** 3, and the cursor part of 4
- **Supersedes / related:** none

## Context

- One database writer assigns every ID, so a server-wide order is free.
- Edits, deletes and reactions change *old* messages, so a resume cursor
  must order changes, not only messages (C-5).
- Consecutive server-wide numbers let any member count activity in private
  channels from the gaps (F-CONV-2), and are reused for different messages
  after a restore while clients still cache the old ones (C-3).
- Conflict: the
  [prior-art report](../../reports/Rust%20team%20chat%20prior%20art.md)
  prefers a monotonic integer partly for gap detection, which needs exactly
  the consecutive numbers that leak.

## Options considered

| Option | For | Against |
|---|---|---|
| A. Consecutive server-wide integer | Simplest; gap detection | Leaks hidden activity; reused after restore |
| B. Consecutive integer per conversation | Gap detection; no cross-channel leak | One cursor per conversation strains P-NET-3; two-part key |
| C. Client-generated UUIDv7 | No temporary ID in the client | Order depends on client clocks; still needs a server cursor |
| D. Server-assigned time-based 64-bit integer, random gaps | One number for identity, order and cursor; hides activity | No gap detection |

## Decision

Option D: it keeps the report's single integer without the leak.

- **Allocation**, only by the writer, inside the write transaction:
  `id = max(ms_since_2026-01-01_UTC << 21, last_id) + random(1..=2^20)`.
  `last_id` is the highest ID in the database. IDs always increase, even if
  the clock goes back. They stay below 2^63 (139 years); allocation fails
  rather than wraps.
- **Order** within a conversation is ascending `message_id`, which never
  changes. Displayed time is a separate `created_at`.
- **Cursor.** Every synced change takes a `change_id` from the same
  allocator; for a new message it equals `message_id`. Changes are sent
  after commit, in `change_id` order. The cursor is the highest `change_id`
  up to which a client has applied everything visible to it.
- **Epoch.** A random 128-bit value in the database, sent with each cursor.
  Backups are marked, and a server first started from one replaces the
  epoch. A wrong epoch, or a cursor ahead of the server, forces a full
  resnapshot.
- **Idempotent send.** Each send carries a UUIDv4 `client_id`, unique per
  sender and kept as long as the message row. After authorisation, a repeat
  returns the stored message; a repeat naming another conversation is an
  error.
- **Delete** clears the content and keeps the row as a tombstone.
- **Wire format:** 19-digit, zero-padded decimal strings, so they are exact
  in JavaScript and string order equals numeric order (also as IndexedDB
  keys). Clients compare IDs but never decode them.
- **History pages** use `before`, `after` or `around` a `message_id`, with a
  server-enforced limit.

## Consequences

- **Sync protocol ADR** must detect missed events without ID gaps (such as a
  per-connection counter), and decide replay storage and join/leave.
- **Storage ADR:** `synchronous=NORMAL` can lose commits that clients have
  already seen. If chosen, the epoch must also change after every unclean
  shutdown.
- **Performance:** a history page is one index range scan. The `client_id`
  index adds a write per send and grows with history. Neither is measured
  yet; the walking skeleton gates P-SRV-1, P-SRV-2 and P-NET-3.
- **Reversibility:** very low once clients cache IDs. Revisit only if the
  server needs more than one writer.

## Security considerations

- **Malicious member:** never send a client an ID or cursor taken from a
  change it may not see, heartbeats included.
- **Authorisation (S-2):** IDs are not secrets. Every lookup checks
  membership, and hidden and missing messages give the same response.
  `client_id` is echoed only to the sender's own sessions.
- **Untrusted input (S-3, S-4):** IDs, epoch and page limit are parsed
  strictly.
- **Residual risk (acceptance proposed):** while the clock is behind
  `last_id`, gap sizes allow a rough estimate of hidden activity. A raw disk
  snapshot restored without the backup command keeps its old epoch, so
  clients may keep messages the server no longer has.
- `docs/THREAT-MODEL.md` does not exist yet; these points go in when it does.

## Verification

- Property tests: IDs increase across clock jumps and restarts, and
  allocation fails at the limit (F-MSG-4).
- Model-based sync test with edits, deletes, disconnects, restarts and
  restores: every client converges (C-5, O-10).
- Conformance: concurrent repeated sends create one message (F-MSG-2);
  paging has no gaps or duplicates (F-MSG-5).
- Security: private-channel activity sends nothing to non-members (S-19).

## Open questions

None.

## References

- [Send-path spike](../spikes/send-path.md): `NORMAL` vs `FULL`
