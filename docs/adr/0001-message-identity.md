# 0001. Message identity, ordering and sync cursor

- **Status:** Proposed
- **Date:** 2026-12-22
- **Requirements:** F-MSG-2 … F-MSG-5, F-MSG-7, F-CONV-2, C-3 … C-6, S-2,
  S-4, O-3, O-4, O-5, O-10, O-12, P-SRV-1, P-SRV-2, P-SRV-4, P-NET-1, P-NET-3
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
  - `random` is a cryptographically secure generator seeded by the operating
    system; only tests may replace it.
  - `last_id` is a stored high-water mark, updated in the same transaction.
    It covers every ID issued and never decreases, even when rows are
    deleted.
  - **Clock guard.** At startup the server refuses to run if the wall clock is
    earlier than the binary's source date, more than 10 minutes behind the time
    in `last_id`, or more than 30 days ahead of it (without a `last_id`, 5 years
    past the source date). An operator who has checked the clock can override
    this once with a command-line flag. While running, ID time follows the
    monotonic clock from startup, so a wall-clock jump cannot reach the IDs; a
    difference over 10 s is logged. All limits are proposed.
  - An overridden clock before 2026 counts as 0.
  - IDs stay below 2^63 (139 years); allocation fails rather than wraps.
- **Order** within a conversation is ascending `message_id`, which never
  changes. Displayed time is a separate `created_at`.
- **Cursor.** Every synced change takes a `change_id` from the same
  allocator; for a new message it equals `message_id`. Changes are sent
  after commit, in `change_id` order. The cursor is the highest `change_id`
  up to which a client has applied everything visible to it.
- **Epoch.** A random 128-bit value in the database, sent with each cursor.
  A stored clean-shutdown flag is cleared at startup, before any backup or
  migration, and set as the last write of a graceful shutdown. The clear, and
  any new epoch, are forced to stable storage whatever the `synchronous` mode
  before the server listens or issues an ID; otherwise a power loss could undo
  the clear together with the commits it guards. Starting with it unset
  replaces the epoch. This covers crashes, disk snapshots of a
  running server, and backups, which must always carry the flag unset.
- **Resnapshot** is forced by a wrong epoch, or by a cursor above the highest
  `change_id` *visible to that user*, never the server-wide maximum. Clients
  keep unsent messages and their `client_id`s, and retry them.
- **Idempotent send.** Each send carries a UUIDv4 `client_id`, unique per
  sender and kept as long as the message row. After authorisation, a repeat
  returns the stored message even if its content differs (first write wins);
  a repeat naming another conversation is an error.
- **Delete** clears the content and keeps the row as a tombstone.
- **Wire format:** 19-digit, zero-padded decimal strings, so they are exact
  in JavaScript and string order equals numeric order (also as IndexedDB
  keys). Clients compare IDs but never decode them.
- **History pages** use `before`, `after` or `around` a `message_id`, with a
  server-enforced limit.

## Consequences

- **Sync protocol ADR** must detect missed events without ID gaps (such as a
  per-connection counter), and decide replay storage, and what a cursor means
  when a user joins or leaves a conversation.
- **Storage ADR:** a new epoch makes clients converge after lost commits but
  does not bring the messages back. `synchronous=NORMAL` can lose
  acknowledged messages on power loss, which O-10 forbids.
- **Operations:** a server with a wrong clock does not start until it is fixed,
  and one that was off for over 30 days needs the override flag. Moving a cleanly stopped data directory keeps the epoch
  (O-4). After a crash or restore every client resnapshots once.
- **Performance:** not measured yet. A history page is one index range scan;
  the `client_id` index adds a random insert per send and grows with history;
  resume filters by visibility. IDs take a large share of P-NET-1. The
  walking skeleton measures the P-… budgets listed above.
- **Protocol (O-12):** the format is fixed from the first release.
- **Dependencies:** a secure random source and UUIDs; crates are justified in
  the PR that adds them.
- **Reversibility:** very low once clients cache IDs. Revisit only if the
  server needs more than one writer.

## Security considerations

- **Malicious member:** never send a client an ID or cursor taken from a
  change it may not see, heartbeats included, and never let a response depend
  on one. Resume attempts are rate-limited (S-4).
- **Authorisation (S-2):** IDs are not secrets. Every lookup checks
  membership, and hidden and missing messages give the same response.
  `client_id` is echoed only to the sender's own sessions.
- **Untrusted input (S-3, S-4):** IDs, `client_id`, epoch and page limit are
  parsed strictly.
- **Residual risks (acceptance proposed):**
  - While the clock is behind `last_id`, a member can estimate the number of
    hidden changes between two visible IDs closely (calculated standard
    error about 2 % at 1,000 changes). The clock guard limits this to about 30
    days after a wrong clock at startup, unless the operator overrides it. The
    server logs a warning and sets a metric when `last_id` is over 10 s ahead.
  - An ID can reveal that another change happened in the same millisecond. A
    member who posts very often can use this to estimate the server-wide rate
    of hidden changes, but not which conversation they are in.
  - Copying a cleanly stopped directory, running the original further, then
    restoring the copy keeps the old epoch, so clients may keep messages the
    server no longer has.
- `docs/THREAT-MODEL.md` does not exist yet; these points go in when it does.

## Verification

- Property tests: IDs increase across clock jumps (also to before 2026),
  restarts and deletion of the newest row, and allocation fails at the limit
  (F-MSG-4). When the clock is ahead of `last_id`, an ID depends only on the
  time and the random value, never on earlier hidden changes (F-CONV-2).
- Clock guard: each limit refuses startup, the override works once, and a
  wall-clock jump while running does not change the IDs.
- Crash test: power loss that drops every unsynced write after a clean start
  still produces a new epoch (C-5, O-10).
- Model-based sync test with edits, deletes, disconnects, crashes and
  restores: every client converges and no unsent message is lost
  (C-5, C-6, O-10).
- Conformance: concurrent repeated sends create one message (F-MSG-2);
  paging has no gaps or duplicates (F-MSG-5).
- Security: with a fixed clock and generator, everything a non-member can
  observe, resume responses for chosen cursors included, is the same with and
  without private-channel activity, apart from ID values (S-2, S-19).

## Open questions

None.

## References

- [Send-path spike](../spikes/send-path.md): `NORMAL` vs `FULL`
