# Spike: static-build allocator cost (musl malloc vs alternatives)

Date: 2026-12-20 · Status: **provisional** (measured in containers on an
arm64 laptop, not on the reference machine; a chat-shaped stand-in server,
not the walking skeleton) · Code and raw data:
[`spikes/musl-allocator/`](../../spikes/musl-allocator/)

## Question

O-1 requires a fully static Linux binary, which in practice means musl. The
prior-art report cites a measurement where a Rust application ran about 7x
slower on musl than on glibc because of contention in musl's allocator, on 6
to 48 cores, and recommends mimalloc, which is C. Its default was "measure
first; no allocator exception by default". This spike asks whether musl's
own allocator costs anything on the reference hardware of 1 to 2 vCPUs, and
what the alternatives cost in memory and in non-Rust code.

## Answer

- **On 1 and 2 CPUs the allocator makes no measurable difference to the
  server.** Send-to-delivered latency, CPU per message and saturation
  throughput were the same for musl's allocator, mimalloc, jemalloc,
  dlmalloc and glibc, within the run-to-run spread. At 200 messages per
  second, each fanned out to 50 connections, p99 was 2.0 to 2.4 ms on one
  CPU for all six. At saturation one CPU carried 27,000 to 28,000 messages
  per second (1.35 to 1.4 million deliveries) for every allocator.
- **The pathology is real, and it starts at two CPUs, but only where
  allocation dominates.** In a microbenchmark where every allocation is
  freed on another thread, musl's allocator got slower as CPUs were added:
  2.4 million events per second on one CPU, 1.0 million on two, 0.9 million
  on eight. mimalloc and jemalloc were 6 to 8 times faster on two CPUs and
  16 to 20 times faster on eight. The server path is dominated by system
  calls and framing, not by allocation, so this does not show up there.
- **musl's allocator uses the least memory.** Idle with 400 connections the
  server held 7.1 MiB with musl, 7.7 to 8.8 MiB with jemalloc, 8.2 MiB with
  glibc and 13.3 to 15.3 MiB with mimalloc. P-SRV-7 (64 MiB) and P-SRV-8
  (256 MiB) are far away in every case.
- **A static glibc build is not a fallback for O-1.** It links, runs and
  performs like dynamic glibc here, but the linker warns that `getaddrinfo`
  (DNS lookup, which the outbound mail client needs), `dlopen` and
  `getpwuid_r` "require at runtime the shared libraries from the glibc
  version used for linking". That breaks "needs nothing from the host
  except the kernel".
- **dlmalloc, the pure-Rust candidate, gives nothing over musl's
  allocator.** It matched it in the server and in memory, and collapsed the
  same way in the microbenchmark (one global lock). talc, the other
  pure-Rust allocator found, needs a memory source, a spinlock and `unsafe`
  set-up in our own code, and targets no-std and WebAssembly; it was not
  built.
- **Binary size:** musl 3.46 MiB, with mimalloc 3.59, with jemalloc 3.83.

## The decision this feeds (not made here)

ADR 16 (non-Rust and `unsafe` exceptions): whether the server needs a C
allocator as an exception. The numbers support the report's default:

| Option | Server at 1–2 CPUs | Memory | Non-Rust code | Notes |
|---|---|---|---|---|
| musl's allocator | baseline | lowest (7.1 MiB idle) | none beyond musl | Collapses under allocation-heavy work on 2+ CPUs |
| mimalloc | same | +6 to 8 MiB | C, about 0.13 MiB | Scales; the report's suggestion |
| jemalloc | same | +0.6 to 1.7 MiB | C, about 0.37 MiB; needs a C build with `make` | Scales best in the microbenchmark |
| dlmalloc | same | same as musl | none | No benefit over musl |
| glibc, static | same | +0.1 MiB | the C library | Fails O-1: DNS and user lookups need host libraries |

Leaning, for the ADR to confirm or reject: no allocator exception. Keep
musl's allocator, and keep the allocator a one-line switch (a cargo feature,
as in this spike) so the decision can be revisited if the walking skeleton's
load test on the reference machine shows allocation in the profile. If the
reference machine ever has more than two vCPUs, or the server grows an
allocation-heavy path (search indexing, image thumbnails, large exports),
this has to be measured again. No edit to REQUIREMENTS §5 is proposed.

## Recommendations

1. **ADR 16:** record "no allocator exception" with this spike as the
   evidence, and the conditions above that reopen it.
2. **Walking skeleton:** keep the global allocator behind one cargo feature,
   and include the allocator in the load test's profile on the reference
   machine.
3. **O-1:** note that a static glibc build does not meet it, so "glibc-linked
   build as the fallback" in the report is withdrawn.
4. **Load-test design** (finding, not about allocators): on two CPUs the
   stand-in server saturated lower than on one (about 24,000 against 27,000
   messages per second), for every allocator. Cross-thread hand-off in the
   fan-out costs more than the second CPU adds. The skeleton's load
   generator should run at 1 and 2 CPUs and check this.

## Method

- **Server:** axum 0.8.9 WebSocket server on tokio 1.54 (worker threads =
  CPUs). 400 receivers in 8 channels (50 per channel); 4 sender connections.
  Each post is parsed with serde_json, written by one SQLite writer thread
  (rusqlite 0.44, bundled SQLite, WAL, group commit) on tmpfs with
  `synchronous=OFF` so the disk stays out of the measurement, serialised once
  as an event, queued to each receiver's bounded channel and acked. 4 KiB
  WebSocket read buffers, as recommended by the ws-memory spike.
- **Load generator:** a separate container on other CPUs. Open loop at 200
  (P-SRV-11) and 1,000 messages per second for 20 s after 3 s of warm-up;
  latency is from the sender's timestamp to receipt, for every delivery
  (10,000 or 50,000 per second). Closed loop: 4 senders with 16 posts in
  flight each, throughput counted from acks. Every run checked that every
  expected delivery arrived; none was lost or dropped in any run.
- **Check that deliveries are real network writes:** at 200 messages per
  second the server's network namespace sent 1.01 TCP segments per delivery.
  Under saturation the kernel merges queued frames (about 0.23 segments per
  delivery), because the server does not set `TCP_NODELAY`; this is part of
  why closed-loop throughput is high.
- **Microbenchmark:** N threads in a ring, each building a small event
  struct, serialising it to a JSON string and sending it to the next thread,
  which frees it. 5 s per run.
- **Variants:** musl 1.2.5 as bundled with Rust 1.100.1 (mallocng), with
  mimalloc 0.1.52, tikv-jemallocator 0.8.0 or dlmalloc 0.2.14 (pure Rust)
  as global allocator; glibc 2.41 dynamic and static (`crt-static`). All
  aarch64.
- **Hardware limits:** server container pinned to one or two CPUs with
  `--cpuset-cpus`, 1 GB memory, no swap.
- **Repetitions:** four of the load group, interleaved by variant. The first
  was disturbed by other work on the host (browser runs for another spike)
  and is left out; every cell is the median of the other three. The
  microbenchmark ran three times, undisturbed.
- **Environment:** Docker on OrbStack, 10 vCPUs, Linux 7.2.12, Rust 1.100.1,
  GCC 14.2.0, Debian glibc 2.41. Not the reference machine: an x86 VPS with
  one shared vCPU may behave differently, and steal time was not modelled.

## Results

Build:

| Variant | Server binary, MiB | Shared libraries needed |
|---|---|---|
| musl (mallocng) | 3.46 | 0 |
| musl + mimalloc | 3.59 | 0 |
| musl + jemalloc | 3.83 | 0 |
| musl + dlmalloc | 3.46 | 0 |
| glibc, dynamic | 3.46 | 3 |
| glibc, static | 4.34 | 0 (but see above) |

1 CPU, 200 messages per second:

| Allocator | p50 ms | p99 ms | p99.9 ms | max ms | CPU | RSS idle MiB | RSS peak MiB |
|---|---|---|---|---|---|---|---|
| musl (mallocng) | 0.9 | 2.3 | 3.3 | 6.5 | 16 % | 7.1 | 8.1 |
| musl + mimalloc | 0.7 | 2.4 | 3.0 | 10.8 | 16 % | 13.3 | 15.7 |
| musl + jemalloc | 0.7 | 2.0 | 2.7 | 9.0 | 17 % | 7.8 | 8.7 |
| musl + dlmalloc | 0.7 | 2.0 | 2.7 | 35.5 | 17 % | 6.5 | 7.5 |
| glibc, dynamic | 0.8 | 2.1 | 3.8 | 13.2 | 18 % | 8.2 | 9.1 |
| glibc, static | 0.7 | 2.1 | 3.0 | 26.9 | 17 % | 7.1 | 8.1 |

1 CPU, 1,000 messages per second:

| Allocator | p50 ms | p99 ms | p99.9 ms | max ms | CPU | RSS idle MiB | RSS peak MiB |
|---|---|---|---|---|---|---|---|
| musl (mallocng) | 1.8 | 5.3 | 7.1 | 19.0 | 45 % | 7.1 | 9.8 |
| musl + mimalloc | 1.7 | 5.3 | 7.6 | 18.2 | 39 % | 13.3 | 17.4 |
| musl + jemalloc | 1.7 | 5.1 | 6.9 | 18.8 | 40 % | 7.7 | 10.4 |
| musl + dlmalloc | 1.4 | 4.8 | 6.8 | 18.6 | 43 % | 6.5 | 9.1 |
| glibc, dynamic | 1.8 | 5.5 | 7.4 | 13.9 | 42 % | 8.2 | 10.7 |
| glibc, static | 1.4 | 5.0 | 7.2 | 19.8 | 44 % | 7.2 | 9.7 |

2 CPUs, 1,000 messages per second:

| Allocator | p50 ms | p99 ms | p99.9 ms | max ms | CPU | RSS idle MiB | RSS peak MiB |
|---|---|---|---|---|---|---|---|
| musl (mallocng) | 1.4 | 4.6 | 7.8 | 25.5 | 42 % | 7.1 | 9.8 |
| musl + mimalloc | 1.4 | 4.7 | 7.1 | 11.1 | 50 % | 15.3 | 19.3 |
| musl + jemalloc | 1.5 | 4.8 | 7.7 | 20.4 | 49 % | 8.8 | 11.8 |
| musl + dlmalloc | 1.4 | 4.2 | 6.5 | 29.8 | 37 % | 6.5 | 9.2 |
| glibc, dynamic | 1.4 | 4.4 | 6.7 | 12.2 | 40 % | 8.2 | 10.8 |
| glibc, static | 1.4 | 4.7 | 9.0 | 20.6 | 41 % | 7.2 | 9.8 |

The 2 CPU, 200 messages per second table and the CPU time per message are
in [`results/tables.md`](../../spikes/musl-allocator/results/tables.md); they
show the same picture.

Saturation, messages per second (each to 50 receivers), median and range of
the three repetitions:

| Allocator | 1 CPU | 2 CPUs |
|---|---|---|
| musl (mallocng) | 27,671 (26,774–28,256) | 20,199 (19,561–26,506) |
| musl + mimalloc | 26,939 (26,702–27,049) | 23,888 (20,217–24,017) |
| musl + jemalloc | 27,053 (26,612–27,127) | 22,954 (20,419–25,278) |
| musl + dlmalloc | 28,014 (27,709–28,098) | 23,416 (19,275–23,916) |
| glibc, dynamic | 26,985 (26,887–27,031) | 24,687 (19,869–24,840) |
| glibc, static | 27,732 (27,432–28,546) | 24,175 (19,231–24,933) |

On two CPUs the spread between repetitions (about ±15 %, with one
repetition low for every allocator) is larger than the differences between
allocators.

Microbenchmark, events per second (ratio to musl's allocator):

| Allocator | 1 CPU, 1 thread | 1 CPU, 4 threads | 2 CPUs, 2 threads | 2 CPUs, 8 threads | 4 CPUs, 4 threads | 8 CPUs, 8 threads |
|---|---|---|---|---|---|---|
| musl (mallocng) | 2.41 M | 3.54 M | 1.01 M | 1.37 M | 1.03 M | 0.88 M |
| musl + mimalloc | 4.62 M (1.9x) | 4.59 M (1.3x) | 6.43 M (6.3x) | 8.46 M (6.2x) | 8.65 M (8.4x) | 13.77 M (15.6x) |
| musl + jemalloc | 5.67 M (2.3x) | 4.90 M (1.4x) | 8.33 M (8.2x) | 9.27 M (6.8x) | 12.21 M (11.9x) | 17.42 M (19.7x) |
| musl + dlmalloc | 4.85 M (2.0x) | 4.06 M (1.1x) | 1.24 M (1.2x) | 0.94 M (0.7x) | 0.84 M (0.8x) | 0.55 M (0.6x) |
| glibc, dynamic | 5.02 M (2.1x) | 4.35 M (1.2x) | 3.18 M (3.1x) | 7.88 M (5.8x) | 4.94 M (4.8x) | 8.33 M (9.4x) |
| glibc, static | 4.98 M (2.1x) | 4.35 M (1.2x) | 3.05 M (3.0x) | 8.03 M (5.9x) | 5.04 M (4.9x) | 8.50 M (9.6x) |

Peak memory in the microbenchmark: 0.5 to 1.6 MiB for musl and dlmalloc,
1.2 to 6.8 MiB for glibc, 1.4 to 11 MiB for jemalloc, 4.7 to 14.6 MiB for
mimalloc.

## Not covered

- The reference machine (x86, one shared vCPU, steal time).
- TLS, encryption at rest and the real checkpoint design; these add CPU
  that is not allocation either.
- Allocation-heavy paths that do not exist yet: search indexing, image
  decoding and thumbnails, export.
- Long-running fragmentation: runs were 20 s.
