## Build

| Variant | Server binary, MiB | Shared libraries needed |
|---|---|---|
| musl (mallocng) | 3.46 | 0 |
| musl + mimalloc | 3.59 | 0 |
| musl + jemalloc | 3.83 | 0 |
| musl + dlmalloc | 3.46 | 0 |
| glibc, dynamic | 3.46 | 3 |
| glibc, static | 4.34 | 0 |

Repetitions used: 3 (of 4); every cell is the median over them.


## 1 CPU, 200 messages per second (open loop)

| Allocator | p50 ms | p99 ms | p99.9 ms | max ms | CPU | CPU µs/msg | RSS idle MiB | RSS peak MiB | RSS after MiB | Lost |
|---|---|---|---|---|---|---|---|---|---|---|
| musl (mallocng) | 0.9 | 2.3 | 3.3 | 6.5 | 16 % | 825 | 7.1 | 8.1 | 8.1 | none |
| musl + mimalloc | 0.7 | 2.4 | 3.0 | 10.8 | 16 % | 808 | 13.3 | 15.7 | 15.7 | none |
| musl + jemalloc | 0.7 | 2.0 | 2.7 | 9.0 | 17 % | 835 | 7.8 | 8.7 | 8.7 | none |
| musl + dlmalloc | 0.7 | 2.0 | 2.7 | 35.5 | 17 % | 840 | 6.5 | 7.5 | 7.5 | none |
| glibc, dynamic | 0.8 | 2.1 | 3.8 | 13.2 | 18 % | 888 | 8.2 | 9.1 | 9.1 | none |
| glibc, static | 0.7 | 2.1 | 3.0 | 26.9 | 17 % | 850 | 7.1 | 8.1 | 8.1 | none |

## 1 CPU, 1000 messages per second (open loop)

| Allocator | p50 ms | p99 ms | p99.9 ms | max ms | CPU | CPU µs/msg | RSS idle MiB | RSS peak MiB | RSS after MiB | Lost |
|---|---|---|---|---|---|---|---|---|---|---|
| musl (mallocng) | 1.8 | 5.3 | 7.1 | 19.0 | 45 % | 447 | 7.1 | 9.8 | 9.8 | none |
| musl + mimalloc | 1.7 | 5.3 | 7.6 | 18.2 | 39 % | 393 | 13.3 | 17.4 | 17.4 | none |
| musl + jemalloc | 1.7 | 5.1 | 6.9 | 18.8 | 40 % | 400 | 7.7 | 10.4 | 10.4 | none |
| musl + dlmalloc | 1.4 | 4.8 | 6.8 | 18.6 | 43 % | 433 | 6.5 | 9.1 | 9.1 | none |
| glibc, dynamic | 1.8 | 5.5 | 7.4 | 13.9 | 42 % | 418 | 8.2 | 10.7 | 10.7 | none |
| glibc, static | 1.4 | 5.0 | 7.2 | 19.8 | 44 % | 444 | 7.2 | 9.7 | 9.7 | none |

## 2 CPUs, 200 messages per second (open loop)

| Allocator | p50 ms | p99 ms | p99.9 ms | max ms | CPU | CPU µs/msg | RSS idle MiB | RSS peak MiB | RSS after MiB | Lost |
|---|---|---|---|---|---|---|---|---|---|---|
| musl (mallocng) | 0.7 | 2.1 | 3.2 | 6.2 | 18 % | 908 | 7.1 | 8.2 | 8.2 | none |
| musl + mimalloc | 0.7 | 2.1 | 2.6 | 5.2 | 17 % | 840 | 15.3 | 17.8 | 17.8 | none |
| musl + jemalloc | 0.7 | 2.1 | 4.5 | 118.8 | 18 % | 878 | 8.7 | 10.1 | 10.1 | none |
| musl + dlmalloc | 0.6 | 2.0 | 3.1 | 8.5 | 18 % | 878 | 6.5 | 7.5 | 7.5 | none |
| glibc, dynamic | 0.7 | 2.0 | 2.6 | 5.5 | 18 % | 922 | 8.2 | 9.2 | 9.2 | none |
| glibc, static | 0.7 | 2.2 | 2.9 | 8.1 | 19 % | 965 | 7.2 | 8.2 | 8.2 | none |

## 2 CPUs, 1000 messages per second (open loop)

| Allocator | p50 ms | p99 ms | p99.9 ms | max ms | CPU | CPU µs/msg | RSS idle MiB | RSS peak MiB | RSS after MiB | Lost |
|---|---|---|---|---|---|---|---|---|---|---|
| musl (mallocng) | 1.4 | 4.6 | 7.8 | 25.5 | 42 % | 420 | 7.1 | 9.8 | 9.8 | none |
| musl + mimalloc | 1.4 | 4.7 | 7.1 | 11.1 | 50 % | 499 | 15.3 | 19.3 | 19.3 | none |
| musl + jemalloc | 1.5 | 4.8 | 7.7 | 20.4 | 49 % | 489 | 8.8 | 11.8 | 11.8 | none |
| musl + dlmalloc | 1.4 | 4.2 | 6.5 | 29.8 | 37 % | 370 | 6.5 | 9.2 | 9.2 | none |
| glibc, dynamic | 1.4 | 4.4 | 6.7 | 12.2 | 40 % | 397 | 8.2 | 10.8 | 10.8 | none |
| glibc, static | 1.4 | 4.7 | 9.0 | 20.6 | 41 % | 409 | 7.2 | 9.8 | 9.8 | none |

## Saturation (closed loop, 4 senders x 16 in flight)

| Allocator | 1 CPU msg/s | 1 CPU CPU | 1 CPU peak MiB | 2 CPUs msg/s | 2 CPUs CPU | 2 CPUs peak MiB |
|---|---|---|---|---|---|---|
| musl (mallocng) | 27,671 | 100 % | 10.8 | 20,199 | 179 % | 9.9 |
| musl + mimalloc | 26,939 | 100 % | 19.3 | 23,888 | 179 % | 19.3 |
| musl + jemalloc | 27,053 | 100 % | 11.6 | 22,954 | 177 % | 12.1 |
| musl + dlmalloc | 28,014 | 100 % | 10.2 | 23,416 | 173 % | 9.2 |
| glibc, dynamic | 26,985 | 100 % | 11.9 | 24,687 | 176 % | 10.9 |
| glibc, static | 27,732 | 100 % | 10.9 | 24,175 | 175 % | 9.9 |

## Microbenchmark: events per second, every allocation freed on another thread

| Allocator | 1 CPU, 1 threads | 1 CPU, 4 threads | 2 CPU, 2 threads | 2 CPU, 8 threads | 4 CPU, 4 threads | 8 CPU, 8 threads |
|---|---|---|---|---|---|---|
| musl (mallocng) | 2.41 M | 3.54 M | 1.01 M | 1.37 M | 1.03 M | 0.88 M |
| musl + mimalloc | 4.62 M (1.9x) | 4.59 M (1.3x) | 6.43 M (6.3x) | 8.46 M (6.2x) | 8.65 M (8.4x) | 13.77 M (15.6x) |
| musl + jemalloc | 5.67 M (2.3x) | 4.90 M (1.4x) | 8.33 M (8.2x) | 9.27 M (6.8x) | 12.21 M (11.9x) | 17.42 M (19.7x) |
| musl + dlmalloc | 4.85 M (2.0x) | 4.06 M (1.1x) | 1.24 M (1.2x) | 0.94 M (0.7x) | 0.84 M (0.8x) | 0.55 M (0.6x) |
| glibc, dynamic | 5.02 M (2.1x) | 4.35 M (1.2x) | 3.18 M (3.1x) | 7.88 M (5.8x) | 4.94 M (4.8x) | 8.33 M (9.4x) |
| glibc, static | 4.98 M (2.1x) | 4.35 M (1.2x) | 3.05 M (3.0x) | 8.03 M (5.9x) | 5.04 M (4.9x) | 8.50 M (9.6x) |

Peak resident memory of the microbenchmark, MiB:

| Allocator | 1 CPU, 1 threads | 1 CPU, 4 threads | 2 CPU, 2 threads | 2 CPU, 8 threads | 4 CPU, 4 threads | 8 CPU, 8 threads |
|---|---|---|---|---|---|---|
| musl (mallocng) | 0.5 | 1.5 | 0.9 | 1.6 | 1.5 | 1.4 |
| musl + mimalloc | 4.7 | 8.7 | 6.6 | 14.6 | 8.6 | 12.6 |
| musl + jemalloc | 1.4 | 3.0 | 2.7 | 10.4 | 5.4 | 11.0 |
| musl + dlmalloc | 0.6 | 1.5 | 0.9 | 1.7 | 1.4 | 1.7 |
| glibc, dynamic | 2.0 | 4.1 | 3.1 | 6.8 | 4.2 | 6.5 |
| glibc, static | 1.2 | 3.4 | 2.3 | 5.9 | 3.5 | 5.8 |
