# Send-path latency spike

Throwaway measurement code. Not part of the product workspace; nothing here
ships. Results and method: [`docs/spikes/send-path.md`](../../docs/spikes/send-path.md).

- `src/main.rs` — `sendpath seed | probe | run`: seeds a synthetic database,
  measures raw `fdatasync` cost, and measures send-to-delivered latency
- `sweep.sh` — the whole sweep, runs inside the container
- `run.sh` — builds for Linux and runs the sweep (needs Docker)
- `analyze.py` — turns `results/raw/*.jsonl` into the Markdown tables
- `results/` — raw samples and the environment they were taken in

The database lives on the Docker volume `send-path-spike-data` (about 1 GB
after a full run); remove it with `docker volume rm send-path-spike-data`.
