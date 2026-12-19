# Spike: encrypted SQLite build (SQLite3 Multiple Ciphers through rusqlite)

Date: 2026-12-19 · Status: **provisional** (measured in a container on an
arm64 laptop with a virtual disk, not on the reference machine) · Code and
raw data: [`spikes/encrypted-sqlite/`](../../spikes/encrypted-sqlite/)

## Question

S-15 requires the database to be unreadable without a key. The prior-art
report's default is page encryption with SQLite3 Multiple Ciphers, "pending a
build spike". This spike asks what that costs: how much work the build is,
what encryption adds on the write, history, search and start-up paths, how
backups behave with a key, and whether Litestream still works.

## Answer

- **The build is small and needs no `unsafe` and no fork.** The upstream
  source compiles to a static library in 29 s and links through unmodified
  rusqlite 0.44 with three environment variables. The key is given with
  `PRAGMA key`. The stripped binary grows by 0.39 MiB.
- **Medians barely move; the cost is CPU per page read or written.** With
  the key given as 32 raw bytes, start-up is unchanged (0.2 ms). A history
  page that misses SQLite's cache takes 0.27 ms with ChaCha20-Poly1305 and
  0.10 ms with AEGIS-256, against 0.08 ms plain. P-SRV-2 (5 ms) is not at
  risk. A page already in SQLite's cache costs nothing extra.
- **Encryption makes the checkpoint stall longer.** The median write
  transaction is unchanged, but the tail found in the send-path spike grows:
  at 200 messages per second with `NORMAL`, p99 went from 7.7 ms to 25 ms
  (ChaCha20) and 13 ms (AEGIS), and p99.9 from 31 ms to 84 ms and 65 ms.
  With `FULL`, p99.9 went from 18 ms to 77 ms and 73 ms. This raises the
  priority of the checkpoint design asked for in
  [`send-path.md`](send-path.md).
- **AEGIS-256 is three to five times cheaper than ChaCha20-Poly1305 here.**
  CPU over the same library without a key: history +16 % against +231 %,
  write +64 % against +134 %, bulk insert +9 % against +35 %. This machine
  has AES instructions; a CPU without them would reverse the order.
- **Backups work and stay encrypted.** SQLite's backup API and `VACUUM INTO`
  both produce a copy that opens only with the key. The backup API refuses
  an unkeyed destination and can write the copy under a different key. A
  900 MiB database copies in 2 to 12 s.
- **Litestream does not work.** Litestream 0.5.21 replicated and restored
  the plain database and refused the encrypted one: "file is not a
  database". Backups have to be made inside the server process.
- **The files hold no plain text, and tampering is detected.** No message
  or schema text was found in the database file, the WAL or the rollback
  journal. One flipped bit made every read fail; in a plain file the same
  flip went unnoticed.
- **Size cost is small:** the database file is 3.4 % (ChaCha20) or 4.0 %
  (AEGIS) larger.

## Findings that need a decision or follow-up

1. **Changing between plain and encrypted in place needs the whole database
   in memory.** `PRAGMA rekey` from plain to ChaCha20 on the 891 MiB
   database peaked at 1,001 MiB resident in a 1 GB container; decrypting
   peaked at 951 MiB. Rotating the key within one cipher peaked at 22 MiB
   and took 6 s. The likely cause is that the rewrite goes through temporary
   storage, which this library keeps in memory by default; that was not
   confirmed. Migration between formats should use the backup API or
   `VACUUM INTO` instead (23 and 37 MiB peak).
2. **Temporary storage is in memory by default** (`TEMP_STORE=2`, confirmed
   in the compile options). Temporary files are not encrypted, so this is
   the safe setting for S-15, but large sorts and rewrites then count
   against P-SRV-8.
3. **The library without a key is slower than stock SQLite on read-heavy
   queries.** Ranked search cost 35 to 50 % more CPU than rusqlite's bundled
   SQLite 3.55.0, in both run orders. The library carries SQLite 3.54.1, so
   this is either its encryption layer or the version difference; which was
   not determined.
4. **A single-cipher build does not compile.** With ChaCha20 as the only
   cipher the 2.8.0 amalgamation fails, because a shared header is only
   pulled in from the AES code. Keeping one AES-based cipher enabled works
   (ChaCha20, AEGIS and AES-256-GCM: 0.33 MiB over stock). Not reported
   upstream.
5. **Ranked full-text search misses P-SRV-5 with or without encryption.**
   Best-20-by-rank for a common word took 444 ms at p95 on the plain
   database and 659 to 706 ms encrypted, against a 50 ms budget. Newest-20
   queries took under 1 ms in every configuration. This is about the query
   shape, not about encryption, and belongs to the FTS5 measurement before
   M4.
6. **SQLite updates would come through a third party.** Multiple Ciphers
   2.8.0 (2026-12-10) carries SQLite 3.54.1 while rusqlite 0.44 bundles
   3.55.0.

## The decision this feeds (not made here)

For the storage ADR (PROCESS §8 item 15) and a human to settle:

| Option | Cost measured here | Notes |
|---|---|---|
| ChaCha20-Poly1305 | History miss +0.19 ms; write CPU +134 %; checkpoint tail 2 to 3 times longer | The library's default cipher; RFC 8439; no dependence on AES hardware |
| AEGIS-256 | History miss +0.02 ms; write CPU +64 %; checkpoint tail about 2 times longer | Fast only with AES instructions; S-14 asks for "audited, widely used", and its standardisation status was not checked |
| No page encryption (volume encryption only) | None | Does not meet S-15 for snapshots and backups as written |

Leaning, for the ADR to confirm or reject: ChaCha20-Poly1305, because S-14
ranks a standardised and widely deployed cipher above speed, and every
budget it touches is met except the checkpoint tail, which has to be
redesigned in either case. AEGIS-256 is the fallback if the tail cannot be
brought down otherwise. No edit to REQUIREMENTS §5 is proposed.

## Recommendations

1. **Storage ADR:** adopt SQLite3 Multiple Ciphers for page encryption and
   choose the cipher from the table above.
2. **Storage ADR:** give the key as 32 raw bytes from a key file or systemd
   credential. Deriving it from a passphrase adds 12 to 14 ms per connection
   and, with AEGIS (Argon2), 19 MiB. The key passes through SQL text
   (`PRAGMA key`), so statement logging and tracing must never be enabled on
   that statement.
3. **Storage ADR:** make backups in-process with the backup API or
   `VACUUM INTO`; drop Litestream from the plan. The copy is already
   encrypted under the database key; wrapping it for an offline recipient
   (the report's age proposal) is still needed if the server must not be
   able to read its own backups.
4. **`unsafe` / non-Rust exception ADR:** record what this adds: the cipher
   implementations inside the Multiple Ciphers C source, on top of SQLite
   itself, and no new crate. Build only the ciphers needed.
5. **Build:** the server needs a step that compiles the C library before
   cargo runs, or a build script that does the same; pin the source by
   checksum. A third-party `sqlite3mc-src` crate exists on crates.io and was
   not evaluated.
6. **Walking skeleton:** measure the checkpoint scheme with encryption on,
   and rerun this sweep on the reference machine. If it is x86, the cipher
   ranking must be measured again.
7. **Threat model:** write down what page encryption does not cover. Page
   size and reserved bytes are readable in the file header, file sizes and
   write patterns are visible, and a root user on the live host has the key.
   Whether an old copy of a page or of the whole file can be put back
   unnoticed was not tested.

## Method

- **Library:** SQLite3 Multiple Ciphers 2.8.0 (SQLite 3.54.1), amalgamation
  from the upstream release with its SHA-256 pinned, compiled with the same
  options rusqlite uses for its bundled SQLite. Linked statically through
  libsqlite3-sys 0.41 with `SQLITE3_LIB_DIR`, `SQLITE3_INCLUDE_DIR` and
  `SQLITE3_STATIC`; rusqlite's pre-generated bindings were used.
- **Configurations:** "stock" is rusqlite's bundled SQLite 3.55.0 on the
  plain database. The other three are the Multiple Ciphers build with no
  key, with ChaCha20-Poly1305 and with AEGIS-256, each on its own database.
  Overheads are stated against the no-key row, which is the same library.
- **Database:** the send-path spike's schema and data: 5,000,000 synthetic
  messages (mean body 85 bytes) in 500 channels with an FTS5 index, 4 KiB
  pages, WAL mode, 16 MiB page cache. Runs add about 100,000 messages.
- **Start-up:** a new process opens the database, gives the key, reads the
  channel list and one history page; 63 starts per configuration.
- **History:** 2,000 pages of 50 messages per run, either anywhere in any
  channel (nearly every query misses SQLite's cache) or the newest page of a
  channel.
- **Search:** 200 queries per kind per run. Words are chosen by frequency:
  common, mid and rare. "Newest 20" orders by row id; "best 20 by rank"
  orders by FTS5 rank and so scores every match.
- **Write:** one message per transaction (channel counter, row, FTS5 entry,
  commit) on one thread with SQLite's automatic checkpoint, paced at 200 per
  second (4,000 transactions) and unpaced. Latency is the transaction only;
  there is no queue or fan-out as in the send-path spike.
- **CPU figures** are the thread's on-CPU time from the kernel's scheduler
  statistics, so they exclude waiting for the disk.
- **Backup and rekey:** run once on the big databases after the sweep, with
  no writer active. Each copy was then opened with the key, with another key
  and with none, and checked with `quick_check`, a row count and a search.
- **File facts and tampering:** on a 2,000-message database.
- **Litestream:** version 0.5.21 from its public image, replicating to a
  directory while the spike wrote 100 messages per second for 20 s, then
  `litestream restore`. Run for a plain database as the control and for a
  ChaCha20 database.
- **Environment:** Linux container pinned to one CPU with 1 GB and no swap;
  databases on a Docker volume (btrfs on OrbStack's virtual disk). Rust
  1.100.1, release build, GCC 14.2.0, Debian glibc 2.41, aarch64, kernel
  7.2.12-orbstack. Three runs; every cell is the median of its runs and
  "max" is the worst of all runs.

## Results

Build:

| Build | C compile | Stripped binary, MiB | Over stock, MiB |
|---|---|---|---|
| rusqlite bundled SQLite, no encryption | inside cargo | 2.33 | |
| Multiple Ciphers, all eight ciphers | 29 s | 2.72 | +0.39 |
| Multiple Ciphers, ChaCha20 + AEGIS + AES-256-GCM | 28 s | 2.66 | +0.33 |

Bulk insert of 5,000,000 messages and resulting file:

| Database | CPU, s | CPU over plain | File, MiB | File over plain | Reserved bytes per page |
|---|---|---|---|---|---|
| Plain | 16.5 | | 858 | | 0 |
| ChaCha20-Poly1305 | 22.2 | +35 % | 888 | +3.4 % | 32 |
| AEGIS-256 | 18.0 | +9 % | 893 | +4.0 % | 64 |

Start-up, milliseconds:

| Configuration | Ready p50 | Ready max | First page p50 |
|---|---|---|---|
| Stock SQLite, plain | 0.21 | 4.13 | 0.25 |
| Multiple Ciphers, no key | 0.19 | 3.66 | 0.23 |
| ChaCha20-Poly1305 | 0.23 | 1.08 | 0.32 |
| AEGIS-256 | 0.23 | 1.21 | 0.27 |

Opening a small database with the key derived from a passphrase (the
cipher's default derivation) took 14.4 ms with ChaCha20 (PBKDF2) and 12.1 ms
with AEGIS (Argon2, peak memory 23 MiB against 4 MiB); with a raw key,
0.03 ms.

History page of 50 messages, any page of any channel, milliseconds:

| Configuration | p50 | p99 | Max | CPU per query, µs | CPU over no key |
|---|---|---|---|---|---|
| Stock SQLite, plain | 0.076 | 0.25 | 1.18 | 89 | |
| Multiple Ciphers, no key | 0.077 | 0.25 | 0.97 | 88 | |
| ChaCha20-Poly1305 | 0.267 | 0.57 | 1.48 | 291 | +231 % |
| AEGIS-256 | 0.097 | 0.26 | 1.04 | 102 | +16 % |

History, newest page of a channel, milliseconds:

| Configuration | p50 | p99 | Max |
|---|---|---|---|
| Stock SQLite, plain | 0.015 | 0.050 | 0.71 |
| Multiple Ciphers, no key | 0.017 | 0.052 | 0.11 |
| ChaCha20-Poly1305 | 0.018 | 0.150 | 1.09 |
| AEGIS-256 | 0.018 | 0.064 | 0.17 |

Full-text search, milliseconds:

| Query | Configuration | p50 | p95 | Max | CPU over no key |
|---|---|---|---|---|---|
| Two mid words, newest 20 | Stock SQLite, plain | 0.21 | 0.41 | 1.20 | |
| | Multiple Ciphers, no key | 0.17 | 0.36 | 0.45 | |
| | ChaCha20-Poly1305 | 0.29 | 0.55 | 0.77 | +56 % |
| | AEGIS-256 | 0.23 | 0.44 | 1.04 | +25 % |
| Mid word, best 20 by rank | Stock SQLite, plain | 15.0 | 351 | 496 | |
| | Multiple Ciphers, no key | 24.9 | 456 | 657 | |
| | ChaCha20-Poly1305 | 60.6 | 496 | 694 | +31 % |
| | AEGIS-256 | 30.4 | 433 | 680 | +2 % |
| Common word, best 20 by rank | Stock SQLite, plain | 109 | 444 | 991 | |
| | Multiple Ciphers, no key | 153 | 662 | 1,364 | |
| | ChaCha20-Poly1305 | 197 | 706 | 1,505 | +17 % |
| | AEGIS-256 | 154 | 659 | 1,463 | +1 % |

Single-word newest-20 queries had a p95 below 0.14 ms in every
configuration.

Write transaction at 200 per second, milliseconds:

| synchronous | Configuration | p50 | p99 | p99.9 | CPU per transaction, µs | CPU over no key |
|---|---|---|---|---|---|---|
| NORMAL | Stock SQLite, plain | 0.23 | 9.2 | 27.6 | 403 | |
| NORMAL | Multiple Ciphers, no key | 0.20 | 7.7 | 30.8 | 362 | |
| NORMAL | ChaCha20-Poly1305 | 0.29 | 25.2 | 83.9 | 847 | +134 % |
| NORMAL | AEGIS-256 | 0.21 | 13.1 | 64.7 | 595 | +64 % |
| FULL | Stock SQLite, plain | 1.92 | 11.9 | 19.1 | 842 | |
| FULL | Multiple Ciphers, no key | 1.95 | 9.9 | 18.2 | 721 | |
| FULL | ChaCha20-Poly1305 | 1.83 | 18.0 | 76.7 | 986 | +37 % |
| FULL | AEGIS-256 | 1.86 | 16.9 | 73.4 | 906 | +26 % |

Unpaced, the slowest configuration (ChaCha20, `FULL`) sustained 606
transactions per second, three times P-SRV-11. Unpaced throughput varied by
a factor of two between configurations that should be equal (stock 4,330
and no key 8,437 per second with `NORMAL`), so it is not used for comparison.

Backup and rekey on the 5,000,000-message databases:

| Operation | Database | Wall, s | CPU, s | Peak memory, MiB |
|---|---|---|---|---|
| Backup API | Plain | 2.1 | 0.6 | 23 |
| Backup API | ChaCha20-Poly1305 | 11.9 | 5.1 | 23 |
| Backup API | AEGIS-256 | 1.7 | 1.2 | 23 |
| `VACUUM INTO` | Plain | 3.6 | 2.8 | 37 |
| `VACUUM INTO` | ChaCha20-Poly1305 | 7.3 | 4.5 | 37 |
| `VACUUM INTO` | AEGIS-256 | 2.4 | 1.8 | 37 |
| Rekey: encrypt a plain database | to ChaCha20-Poly1305 | 5.4 | 4.8 | 1,001 |
| Rekey: rotate the key | ChaCha20-Poly1305 | 6.1 | 5.3 | 22 |
| Rekey: decrypt | from ChaCha20-Poly1305 | 8.3 | 6.3 | 951 |

Every encrypted copy opened with the key, passed `quick_check`, and failed
with "file is not a database" with another key or none. Rekeying worked in
WAL mode.

Behaviour, identical for ChaCha20-Poly1305 and AEGIS-256:

| Check | Result |
|---|---|
| Message or schema text in the database file, WAL or rollback journal | Not found (found in all three for the plain database) |
| File starts with `SQLite format 3` | No |
| Header bytes 16 to 23 (page size, reserved bytes) | Readable |
| Open with a wrong key or no key | "file is not a database" |
| Backup API, destination given the same key | Copy opens with that key only |
| Backup API, destination given another key | Copy opens with the other key only |
| Backup API, destination given no key | Refused: "backup is not supported with incompatible source and target databases" |
| `VACUUM INTO` | Copy is encrypted with the source key |
| One bit flipped inside a page | Every read fails: "database disk image is malformed" (plain database: read succeeds, `quick_check` ok) |
| Litestream 0.5.21 | "cannot open store: initialize local database: file is not a database"; nothing replicated |

The full tables come from `python3 spikes/encrypted-sqlite/analyze.py`; the
Litestream transcript is in `spikes/encrypted-sqlite/results/litestream.txt`.

## Observations

- ChaCha20's extra 0.19 ms on a history miss would be about 2 µs per 4 KiB
  page if such a query reads about 100 pages (50 rows and their index
  entries); the pages read were not counted.
- Write CPU roughly doubles while the median latency does not move, and the
  tail grows. That fits the extra work landing in the checkpoint, but where
  the CPU goes was not profiled.
- The no-key build matched stock SQLite on history in the sweep (88 and
  89 µs) but was slower in the reversed-order check (133 and 59 µs), so that
  comparison is not settled. Ranked search was slower in both orders
  (`results/raw/order-check.jsonl`).
- The scheduler statistics are too coarse for a single start-up, so no CPU
  figure is given there.

## Findings about the sources

- The report says no maintained `-sys` crate exists for Multiple Ciphers and
  that it "means a custom build". No `-sys` crate was needed: the stock
  `libsqlite3-sys` links an external static library through its documented
  environment variables.
- The report found no documentation of Litestream against an encrypted
  file. It fails at start, in the current release.
- The report expected page encryption to be transparent to FTS5 and WAL.
  Confirmed.

## Limits

- Not the reference machine, and arm64. Cipher speed depends on the CPU; an
  x86 server will give different absolute and possibly different relative
  numbers.
- The whole database fitted in the operating system's cache, so reads never
  waited for the disk. On a machine where they do, decryption is a smaller
  share of the time.
- One connection and one thread; no readers during writes, no writer during
  backups. The backup API restarts when another connection writes, which was
  not exercised.
- Schema, queries and data are guesses at the real ones. Word frequencies in
  the synthetic text are far from natural language, which matters most for
  ranked search.
- Security properties were taken from behaviour on a small database, not
  from an audit of the library. Replay of old pages, key handling inside
  the process and memory wiping were not examined.
- A static musl build was tried by hand and not scripted: it built and
  passed the behaviour checks on Alpine with the kernel headers installed
  (2.9 MiB), and failed with Debian's `musl-gcc` wrapper, which lacks them.
- Attachments and exports (the rest of S-15 and S-7) are out of scope.
