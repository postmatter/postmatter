# Static-build allocator spike

Throwaway measurement code. Not part of the product workspace; nothing here
ships. Results and method: [`docs/spikes/musl-allocator.md`](../../docs/spikes/musl-allocator.md).

- `src/lib.rs`: the global allocator picked by feature, and `/proc` statistics
- `src/bin/server.rs`: chat-shaped server (WebSocket fan-out, SQLite writer
  thread, JSON); `/stats` reports CPU time and memory
- `src/bin/loadgen.rs`: receivers and senders; open-loop latency or
  closed-loop throughput, one JSON line per run
- `src/bin/allocbench.rs`: allocation microbenchmark with cross-thread frees
- `Dockerfile`, `build.sh`: builds the six variants into `bin/` (not committed)
- `run.sh`: builds and runs the groups `load` and `bench` (needs Docker)
- `analyze.py`: turns `results/raw/*.jsonl` into `results/tables.md`
  (`--skip-reps 1` drops the first, disturbed repetition)
- `results/`: raw data and the environment
