# WebSocket idle-memory spike

Throwaway measurement code. Not part of the product workspace; nothing here
ships. Results and method: [`docs/spikes/ws-memory.md`](../../docs/spikes/ws-memory.md).

- `src/server.rs` — axum WebSocket server, configured by environment
- `src/client.rs` — opens N connections and samples the server from `/proc`
- `sweep.sh` — one measurement group, runs inside the container
- `run.sh` — builds for Linux and runs every group (needs Docker)
- `analyze.py` — turns `results/raw/*.jsonl` into the Markdown tables
- `results/` — raw samples and the environment they were taken in
