# Spike: WebSocket memory per idle connection

Date: 2026-12-18 · Status: **provisional** (measured in a container on an
arm64 laptop, not on the reference machine) · Code and raw data:
[`spikes/ws-memory/`](../../spikes/ws-memory/)

## Question

Is P-SRV-7 (≤ 64 MB resident, idle, 400 connections) realistic with axum's
WebSocket support, and which buffer settings does it need? PROCESS §9 and the
prior-art report both flag tungstenite's 128 KiB default read buffer as the
largest avoidable cost; no published figure existed.

## Answer

- **With axum's defaults, no.** Each idle connection costs about 138 KiB of
  resident memory. 400 connections take 57 MB, which is 89 % of the budget
  before the database or any application state.
- **With a 4 KiB read buffer, yes.** Each connection costs about 16 KiB;
  400 connections take 9.2 MB (glibc) or 7.7 MB (static musl), including the
  empty server. 1,000 connections (the stretch target) take 18.8 MB.
- **The read buffer is the only setting that matters for memory.** The 64 KiB
  message and frame caps and a zero write buffer changed nothing measurable.
- P-SRV-12 (idle CPU) and P-NET-2 (heartbeat traffic) look comfortable at the
  WebSocket layer: 0.05 % of one core and about 354 bytes per connection per
  minute at 400 connections with a 30 s ping.

## Recommendations

1. **Sync-protocol ADR:** set `read_buffer_size` explicitly; never ship the
   default. 4 KiB is the measured floor; 16 KiB costs 6 KiB more per
   connection (2.4 MB at 400). Pick between them once the typical event size
   is known.
2. **Sync-protocol ADR:** set `max_message_size` and `max_frame_size` to
   64 KiB, the size the prior-art report suggests. This is free in memory and
   gives REQUIREMENTS §7 its message-size limit on the WebSocket.
3. **P-SRV-7:** keep 64 MB. The WebSocket share is about 9 MB, leaving about
   55 MB for everything else. No edit to REQUIREMENTS §5 is proposed; the
   budget stays "proposed" until the walking skeleton is measured on the
   reference machine.
4. **Add a gate in the walking skeleton** that fails if per-connection memory
   regresses towards the default (for example, RSS at 400 idle connections).
5. **Allocator spike:** take the "after disconnect" column below as input.
   glibc kept 30–110 MB resident after 5,000 connections closed; musl
   returned to under 2 MB.

## Method

- **Server:** axum 0.8.9, one WebSocket route. Each connection has a bounded
  outbound queue (32) registered in a shared map and a periodic ping, to
  mimic the planned connection registry. Text messages are echoed.
- **Client:** a separate process (tokio-tungstenite) that opens N connections
  and samples the server from `/proc/<pid>/smaps_rollup` and
  `/proc/<pid>/status` after each phase, so client memory is never counted.
- **Phases:** baseline (no connections) → connected → each connection sends
  one 2 KB text and receives the echo → idle through heartbeats → all
  disconnected. Three seconds of settling before each sample.
- **Environment:** Linux container limited to 1 CPU and 1 GB with no swap,
  the reference hardware of REQUIREMENTS §5. Rust 1.100.1, release build,
  Debian glibc 2.41 and static musl, both with their default allocator,
  4 KiB pages, aarch64. Exact versions are in
  [`results/env.txt`](../../spikes/ws-memory/results/env.txt).
- **Runs:** connection counts 100, 400, 1,000 and 5,000; three runs per
  cell, a fresh server process per run. The main sweep and the variants use
  a 5 s ping and a 12 s idle window; the idle sweep uses a 30 s ping and a
  120 s window.
- **Per-connection cost** is the least-squares slope of RSS over the
  connection count, across all runs and their zero-connection baselines.
- **Reproduce:** `spikes/ws-memory/run.sh` (needs Docker), then
  `python3 spikes/ws-memory/analyze.py`.

Configurations (unset values are the axum/tungstenite defaults):

| Name | `read_buffer_size` | `max_message_size`, `max_frame_size` | `write_buffer_size` |
|---|---|---|---|
| `default` | 128 KiB | 64 MiB, 16 MiB | 128 KiB |
| `r16k` | 16 KiB | default | default |
| `r4k` | 4 KiB | default | default |
| `r16k-cap` | 16 KiB | 64 KiB | default |
| `r4k-cap` | 4 KiB | 64 KiB | default |
| `r4k-cap-w0` | 4 KiB | 64 KiB | 0 |

## Results

Cells with a range show the median and (min–max) of three runs. "RSS at N"
is sampled after the heartbeat phase.

### Main sweep (glibc, multi-thread runtime)

| Config | Baseline RSS, MB | KiB/conn connected | KiB/conn after message | KiB/conn after heartbeats | KiB/conn, anonymous only | RSS at 400, MB | RSS at 1,000, MB | RSS at 5,000, MB | RSS after disconnect from 5,000, MB |
|---|---|---|---|---|---|---|---|---|---|
| `default` | 2.7 (2.6–2.7) | 136.3 | 138.3 | 138.3 | 138.2 | 56.9 (56.9–56.9) | 137.9 (137.9–137.9) | 677.9 (677.9–677.9) | 31.8 (30.8–32.8) |
| `r16k` | 2.7 (2.6–2.7) | 20.3 | 22.3 | 22.3 | 22.3 | 11.6 (11.6–11.6) | 24.6 (24.6–24.6) | 111.5 (111.5–111.5) | 101.5 (101.4–111.2) |
| `r16k-cap` | 2.7 (2.6–2.7) | 20.3 | 22.3 | 22.3 | 22.3 | 11.6 (11.6–11.6) | 24.6 (24.6–24.7) | 111.5 (111.5–111.6) | 110.3 (110.0–110.3) |
| `r4k` | 2.7 (2.6–2.7) | 8.3 | 16.3 | 16.3 | 16.3 | 9.2 (9.2–9.2) | 18.8 (18.7–18.8) | 82.3 (82.3–82.3) | 42.1 (40.5–43.0) |
| `r4k-cap` | 2.6 (2.6–2.7) | 8.3 | 16.3 | 16.3 | 16.3 | 9.2 (9.2–9.2) | 18.8 (18.7–18.8) | 82.3 (82.3–82.3) | 40.2 (40.0–40.9) |
| `r4k-cap-w0` | 2.7 (2.6–2.7) | 8.3 | 16.3 | 16.3 | 16.3 | 9.2 (9.2–9.2) | 18.8 (18.7–18.8) | 82.3 (82.2–82.3) | 41.2 (37.7–41.8) |

### Build and runtime variants

| Build | Runtime | Config | Baseline RSS, MB | KiB/conn connected | KiB/conn after message | KiB/conn after heartbeats | KiB/conn, anonymous only | RSS at 400, MB | RSS at 1,000, MB | RSS at 5,000, MB | RSS after disconnect from 5,000, MB |
|---|---|---|---|---|---|---|---|---|---|---|---|
| glibc | multi | `default` | 2.7 (2.6–2.7) | 136.3 | 138.3 | 138.3 | 138.2 | 56.9 (56.9–56.9) | 137.9 (137.9–137.9) | 677.9 (677.9–677.9) | 31.8 (30.8–32.8) |
| glibc | multi | `r16k` | 2.7 (2.6–2.7) | 20.3 | 22.3 | 22.3 | 22.3 | 11.6 (11.6–11.6) | 24.6 (24.6–24.6) | 111.5 (111.5–111.5) | 101.5 (101.4–111.2) |
| glibc | multi | `r16k-cap` | 2.7 (2.6–2.7) | 20.3 | 22.3 | 22.3 | 22.3 | 11.6 (11.6–11.6) | 24.6 (24.6–24.7) | 111.5 (111.5–111.6) | 110.3 (110.0–110.3) |
| glibc | multi | `r4k` | 2.7 (2.6–2.7) | 8.3 | 16.3 | 16.3 | 16.3 | 9.2 (9.2–9.2) | 18.8 (18.7–18.8) | 82.3 (82.3–82.3) | 42.1 (40.5–43.0) |
| glibc | multi | `r4k-cap` | 2.6 (2.6–2.7) | 8.3 | 16.3 | 16.3 | 16.3 | 9.2 (9.2–9.2) | 18.8 (18.7–18.8) | 82.3 (82.3–82.3) | 40.2 (40.0–40.9) |
| glibc | multi | `r4k-cap-w0` | 2.7 (2.6–2.7) | 8.3 | 16.3 | 16.3 | 16.3 | 9.2 (9.2–9.2) | 18.8 (18.7–18.8) | 82.3 (82.2–82.3) | 41.2 (37.7–41.8) |
| glibc | current | `default` | 2.6 (2.6–2.6) | 136.6 | 138.6 | 138.6 | 138.6 | 56.8 (56.8–56.8) | 138.0 (138.0–138.0) | 679.3 (679.2–679.5) | 51.6 (48.2–55.3) |
| glibc | current | `r4k-cap` | 2.6 (2.5–2.6) | 9.5 | 17.4 | 17.4 | 17.4 | 9.4 (9.4–9.4) | 19.7 (19.6–19.7) | 87.7 (87.7–87.9) | 60.5 (60.5–63.1) |
| musl | current | `default` | 1.1 (1.1–1.1) | 136.7 | 139.1 | 139.1 | 139.1 | 55.7 (55.6–55.7) | 137.2 (137.1–137.2) | 680.4 (680.4–680.4) | 1.8 (1.8–1.8) |
| musl | current | `r4k-cap` | 1.1 (1.1–1.1) | 9.3 | 16.2 | 16.2 | 16.2 | 7.7 (7.7–7.7) | 17.2 (17.1–17.2) | 80.3 (80.3–80.3) | 1.5 (1.5–1.5) |
| musl | multi | `default` | 1.2 (1.2–1.2) | 136.7 | 139.1 | 139.1 | 139.1 | 55.7 (55.6–55.7) | 137.1 (137.1–137.2) | 680.3 (680.3–680.3) | 1.7 (1.7–1.7) |
| musl | multi | `r4k-cap` | 1.2 (1.2–1.2) | 9.3 | 16.2 | 16.2 | 16.2 | 7.7 (7.7–7.7) | 17.2 (17.1–17.2) | 80.3 (80.3–80.3) | 1.5 (1.5–1.5) |

### Idle CPU and heartbeat traffic

| Config | Connections | Ping interval, s | Window, s | Server CPU, % of one core | Loopback bytes per connection per minute | RSS, MB |
|---|---|---|---|---|---|---|
| `default` | 400 | 30 | 120 | 0.08 (0.07–0.10) | 354 (354–354) | 55.9 (55.7–56.0) |
| `default` | 1000 | 30 | 120 | 0.15 (0.11–0.23) | 354 (354–354) | 136.6 (136.6–136.6) |
| `r4k-cap` | 400 | 30 | 120 | 0.05 (0.05–0.06) | 354 (354–354) | 8.3 (8.1–8.3) |
| `r4k-cap` | 1000 | 30 | 120 | 0.08 (0.07–0.10) | 354 (354–354) | 17.5 (17.5–17.5) |

The loopback byte count includes TCP/IP headers and ACKs for one ping and one
pong every 30 s. There is no TLS in this measurement.

## Observations

- **The default buffer is fully resident.** The slope with defaults
  (138 KiB) is the 128 KiB read buffer plus about 10 KiB of everything else.
  The buffer is allocated when the socket is created and its pages are
  touched, so it cannot be treated as untouched virtual memory.
- **Memory outside the read buffer is about 4 KiB when just connected**
  (8.3 KiB with a 4 KiB buffer, 20.3 KiB with a 16 KiB buffer).
- **The first message adds memory that is not released while connected:**
  8 KiB per connection with a 4 KiB read buffer, 2 KiB with 16 KiB or the
  default. Which buffer grows was not investigated.
- **Heartbeats add nothing** on top of that.
- **The runtime flavour barely matters:** current-thread and multi-thread
  are within about 1 KiB per connection of each other. Under a 1-CPU limit
  the multi-thread runtime starts one worker (two threads in total).
- **musl and glibc cost the same per connection.** The musl baseline is
  lower (1.2 MB against 2.7 MB).
- **glibc keeps freed memory.** After 5,000 connections closed, RSS stayed at
  32 MB (default), 40 MB (4 KiB) and 101–110 MB (16 KiB); musl fell to under
  2 MB in every case. A likely cause, not verified, is that glibc serves
  128 KiB allocations with `mmap` and returns them on free, while smaller
  buffers stay in the heap.
- **Runs are repeatable:** the three runs of a cell agree to within 0.1 MB
  while connections are open.

## Findings about the sources

- The prior-art report says axum 0.8.9 uses tungstenite 0.30.0. It pins
  tokio-tungstenite 0.29 (tungstenite 0.29.0). The defaults are identical in
  both versions.
- The 128 KiB read-buffer default, the 64 MiB message cap and the 16 MiB
  frame cap were confirmed in the tungstenite 0.29.0 source
  (`src/protocol/mod.rs`).
- tungstenite 0.29.0 contains no compression code, so permessage-deflate is
  not available with this stack. The "is compression worth its memory cost"
  item in PROCESS §9 is moot unless the WebSocket library changes.

## Limits of this measurement

- **Not the reference machine.** An arm64 container on a laptop stands in
  for a small x86-64 VPS. Memory figures should transfer closely; CPU
  figures may not. Rerun on the reference machine when it exists.
- **No TLS.** In-process TLS would add per-connection state; that waits on
  Q17.
- **No real workload.** There is no database, session state or channel
  membership; the numbers are the WebSocket floor, not the server total.
- **Only 2 KB messages were sent.** Buffer growth for messages near the
  64 KiB cap, and whether it is released, was not measured.
- **Only axum with tungstenite was measured.** No other WebSocket library
  was tried, because the tuned figure fits the budget.
