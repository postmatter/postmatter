# Spike: send-path latency, `synchronous=NORMAL` vs `FULL`

Date: 2026-12-18 · Status: **provisional** (measured in a container on an
arm64 laptop with a virtual disk, not on the reference machine) · Code and
raw data: [`spikes/send-path/`](../../spikes/send-path/)

## Question

What does SQLite's `synchronous=FULL` cost on the send path compared with
`NORMAL`, and can P-SRV-1 (send → delivered to other connected clients,
server-side p99 ≤ 10 ms) be met with either? PROCESS §8 item 2 and the
prior-art report ask for the durability mode to be chosen with its latency
cost measured.

## Answer

- **`FULL` adds one disk sync to every commit.** On this storage that was
  about 3 ms at chat-like rates: median send-to-delivered rose from 0.76 ms
  (`NORMAL`) to 4.7 ms (`FULL`) at 10 messages per second.
- **The latency tail comes from WAL checkpoints, not from the mode.** With
  SQLite's default automatic checkpoint the writer stalls for about 20 ms
  every 1,000 WAL pages (about every 100 messages) in both modes. At 200
  messages per second p99 was 23 ms with `NORMAL` and 17 ms with `FULL`;
  with `OFF`, which never syncs, it was 1.9 ms.
- **P-SRV-1 is missed by both modes as configured by default** at 200
  messages per second, before any network, TLS or encryption. At 10 messages
  per second `NORMAL` meets it (5 ms) and `FULL` does not (15.5 ms).
- **Moving the checkpoint off the writer thread helps but is not finished.**
  p99 fell to 4.4–4.7 ms (`NORMAL`) and 9.1–9.5 ms (`FULL` with group commit)
  at 10 and 200 messages per second. As implemented here the WAL then grows
  without bound under sustained load (245 MiB after 31 s at 200 messages per
  second), so this exact scheme cannot ship.
- **Throughput is not a constraint in either mode.** The slowest
  configuration (`FULL`, no group commit) sustained about 600 messages per
  second, three times P-SRV-11. With group commit `FULL` reached about 7,900
  and `NORMAL` about 15,900.
- **Group commit is free at low load and needed at high load.** It changed
  nothing at 10 and 200 messages per second (every batch held one message).
  At 1,000 messages per second `FULL` without it could not keep up.

## The decision this feeds (not made here)

The requirements pull in two directions, so this is for the storage ADR and
a human to settle, not for this spike:

- The prior-art report's default is `FULL` "unless the measured latency cost
  is unacceptable". With `NORMAL` in WAL mode a power loss or kernel crash
  can lose every commit since the last checkpoint (about the last 100
  messages with the default checkpoint size), though not corrupt the
  database; a crash of the server process alone loses nothing. This is
  SQLite's documented behaviour and was checked in the bundled source, not
  tested by cutting power.
- P-SRV-1 as proposed (p99 ≤ 10 ms) leaves `FULL` no margin on storage where
  a sync takes 3 ms.

Options, with what the numbers say:

| Option | Median | p99 at 10 msg/s | Consequence |
|---|---|---|---|
| `NORMAL`, checkpoint off the writer | 0.75 ms | 4.5 ms | Meets P-SRV-1 with margin; "acknowledged" does not survive power loss |
| `FULL`, group commit, checkpoint off the writer | 4.7 ms | 9.1 ms | Durable; P-SRV-1 met with no margin here, and only if syncs are no slower on the reference machine |
| `FULL` and a looser P-SRV-1 | 4.7 ms | 9–16 ms | Durable; needs an edit to REQUIREMENTS §5 approved by a human |

Leaning, for the ADR to confirm or reject: `FULL` with group commit. A
median of 4–5 ms is far below what a person notices, the client shows the
message optimistically (P-ALL-2), and it gives the chaos test a simple
meaning for "acknowledged". No edit to REQUIREMENTS §5 is proposed now; the
budget should be revisited once the sync cost of the reference machine is
known.

## Recommendations

1. **Storage ADR:** decide the mode from the table above. Whichever is
   chosen, write down what "acknowledged" means.
2. **Storage ADR:** design checkpointing deliberately; do not leave the
   default automatic checkpoint on the writer. The scheme must bound the WAL
   (for example a periodic `RESTART` or `TRUNCATE` checkpoint, or
   checkpointing in a quiet moment). That design was not measured here and
   needs a follow-up measurement in the walking skeleton.
3. **Build group commit into the writer thread from the start.** It costs
   nothing at low load and removes the `FULL` collapse at high load.
4. **Measure the sync cost of the reference machine first** (`sendpath
   probe`, paced). `FULL` latency is roughly `NORMAL` latency plus one sync,
   so that single number rescales this whole document.
5. **Walking skeleton:** gate P-SRV-1 at a low, paced rate as well as at
   200 messages per second. Syncs were six times slower on an idle disk than
   back to back, so a benchmark that only floods understates the cost of
   `FULL` at real chat rates.

## Method

- **Send path:** one writer thread owns the SQLite connection and takes
  sends from a channel. Per message, in one transaction: bump the channel's
  sequence counter, insert the message row (one unique secondary index),
  insert its text into an FTS5 index. After the commit returns, the writer
  hands the event to 200 bounded in-process queues, each drained by its own
  tokio task. Latency runs from the send being queued for the writer until
  the last of the 200 tasks has taken the event. No network is involved.
- **Group commit:** "up to 64" means the writer takes everything waiting in
  its channel, up to 64 sends, into one transaction.
- **Database:** 5,000,000 synthetic messages (mean body 85 bytes) in 500
  channels, 858 MiB including the FTS index; WAL mode, 16 MiB page cache.
  Each run adds to the same file (1,061 MiB by the last group).
- **Load:** paced at 10, 200 and 1,000 messages per second (600, 6,000 and
  20,000 measured sends) and a flood with 64 sends in flight (20,000). 200
  warm-up sends are discarded in each run. Runs are sequential.
- **Sync probe:** append 4 KiB and `fdatasync`, back to back and once every
  100 ms. SQLite as built by rusqlite uses `fsync`, not `fdatasync`.
- **Environment:** Linux container pinned to one CPU with 1 GB and no swap;
  database on a Docker volume (btrfs on OrbStack's virtual disk). Rust
  1.100.1, release build, rusqlite 0.44.0 with bundled SQLite 3.55.0, tokio
  1.54.2, Debian glibc 2.41, aarch64, kernel 7.2.12-orbstack.
- **Groups:** `main` (three runs, automatic checkpoint), `ckpt` (three runs,
  automatic checkpoint off, a passive checkpoint once a second from a second
  connection on its own thread), `quota` (two runs, like `main` but with a
  one-CPU quota spread over ten host CPUs, as in the WebSocket spike).

Every cell below is the median of its runs; "max" is the worst of all runs.

## Results

Sync probe, `main` group:

| Probe | p50, ms | p90, ms | p99, ms |
|---|---|---|---|
| Back to back | 0.50 | 0.81 | 1.92 |
| One every 100 ms | 3.07 | 4.95 | 8.57 |

Send to delivered, automatic checkpoint (`main`), milliseconds:

| Load, msg/s | synchronous | Group commit | p50 | p99 | p99.9 | Commit p50 | Commit p99 |
|---|---|---|---|---|---|---|---|
| 10 | OFF | no | 0.74 | 2.00 | 4.64 | 0.50 | 1.80 |
| 10 | NORMAL | no | 0.76 | 4.98 | 31.2 | 0.51 | 3.72 |
| 10 | FULL | no | 4.66 | 15.5 | 30.0 | 3.45 | 14.6 |
| 10 | FULL | up to 64 | 4.64 | 15.3 | 21.5 | 3.43 | 14.6 |
| 200 | OFF | no | 0.35 | 1.93 | 4.81 | 0.21 | 1.54 |
| 200 | NORMAL | no | 0.35 | 23.0 | 27.7 | 0.23 | 6.58 |
| 200 | FULL | no | 3.33 | 17.4 | 21.3 | 2.13 | 11.4 |
| 200 | FULL | up to 64 | 3.31 | 17.0 | 21.2 | 2.13 | 9.19 |
| 1,000 | OFF | no | 0.99 | 12.9 | 42.3 | 0.10 | 1.02 |
| 1,000 | NORMAL | no | 0.91 | 26.6 | 38.9 | 0.12 | 3.11 |
| 1,000 | NORMAL | up to 64 | 0.83 | 32.4 | 56.8 | 0.48 | 25.6 |
| 1,000 | FULL | no | not sustained (626 msg/s) | | | 1.00 | 7.97 |
| 1,000 | FULL | up to 64 | 1.39 | 10.0 | 16.2 | 1.07 | 7.62 |

Send to delivered, checkpoint on its own thread (`ckpt`), milliseconds:

| Load, msg/s | synchronous | Group commit | p50 | p99 | p99.9 | WAL after the run |
|---|---|---|---|---|---|---|
| 10 | NORMAL | no | 0.75 | 4.54 | 5.09 | 1.3 MiB |
| 10 | FULL | up to 64 | 4.65 | 9.07 | 13.3 | 1.8 MiB |
| 200 | NORMAL | no | 0.43 | 4.43 | 11.7 | 245 MiB |
| 200 | FULL | no | 4.16 | 14.0 | 40.0 | 232 MiB |
| 200 | FULL | up to 64 | 4.08 | 9.49 | 20.0 | 229 MiB |
| 1,000 | NORMAL | up to 64 | 0.93 | 19.7 | 27.5 | 501 MiB |
| 1,000 | FULL | up to 64 | 2.51 | 8.14 | 27.5 | 531 MiB |

With the automatic checkpoint the WAL stayed between 4 and 10 MiB in every
run.

Flood, 64 sends in flight, messages per second:

| synchronous | Group commit | `main` | `ckpt` | `quota` |
|---|---|---|---|---|
| OFF | no | 13,604 | 8,051 | 14,086 |
| NORMAL | no | 5,928 | 8,628 | 6,936 |
| NORMAL | up to 64 | 15,920 | 35,229 | 15,985 |
| FULL | no | 598 | 493 | 1,432 |
| FULL | up to 64 | 7,877 | 8,486 | 11,656 |

The full tables for all three groups, including the spread between runs,
come from `python3 spikes/send-path/analyze.py`.

## Observations

- `FULL` commit time matches `NORMAL` commit time plus the paced sync probe:
  0.51 + 3.07 = 3.58 ms predicted, 3.45 ms measured at 10 messages per
  second. At 200 per second syncs are closer together and cheaper (commit
  2.13 ms).
- Fan-out to 200 in-process queues is cheap: about 0.15–0.25 ms between
  commit and last delivery at low load.
- The CPU quota group gave the same picture as the pinned group at 10 and
  200 messages per second. `FULL` without group commit did better there at
  high load because kernel work could use other CPUs.
- The first run after seeding had multi-second stalls with `OFF` (the worst
  single send took 10 s), while the kernel was still writing out the freshly
  seeded 858 MiB file inside the 1 GB limit. Medians over three runs hide
  this; the per-run spread in the analysis output shows it.
- With the checkpoint thread, `OFF` without group commit failed to sustain
  1,000 messages per second in all three runs (5 s tail) and one `FULL`
  group-commit run had a 1.7 s tail. Both coincide with a WAL of several
  hundred MiB; the cause was not investigated.
- A message transaction wrote about 40 KiB to the WAL (245 MiB over about
  6,200 commits), roughly ten 4 KiB pages for an 85-byte message.

## Findings about the sources

- The prior-art report quotes third-party figures of about 25,000 single-row
  commits per second with `NORMAL` and 7,700 with `FULL`. With the message
  row, a secondary index and FTS5 on a 5 M-message database, one pinned CPU
  gave about 5,900 and 600 without group commit. The report's conclusion
  (ample headroom) still holds.
- The report frames the choice as `NORMAL` versus `FULL` latency. It does
  not mention checkpoints, which set the tail in both modes.

## Limits

- Not the reference machine. Sync cost on a laptop's virtual disk says
  little about a VPS disk; whether a sync here reaches the physical drive
  was not verified. The relationships (one sync per commit, checkpoint
  stalls) should carry over; the milliseconds will not.
- No network, WebSocket, TLS, authorisation or serialisation on the path,
  and no at-rest encryption (that is the next spike). All add latency.
- No concurrent readers. History and search reads share the disk and can
  hold back checkpoints.
- Durability was not tested by killing power; the guarantees are taken from
  SQLite's source and documentation.
- Schema and transaction are guesses at the real ones. p99 at 10 messages
  per second rests on 600 sends per run.
- Only one checkpoint scheme was tried, and it is not usable as is.
