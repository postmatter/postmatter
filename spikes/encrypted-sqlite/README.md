# Encrypted SQLite spike

Throwaway measurement code. Not part of the product workspace; nothing here
ships. Results and method: [`docs/spikes/encrypted-sqlite.md`](../../docs/spikes/encrypted-sqlite.md).

- `src/main.rs` — `encsqlite seed | write | history | search | open | kdf |
  backup | vacuum | rekey | verify | props`
- `build-sqlite3mc.sh` — compiles the SQLite3 Multiple Ciphers amalgamation
  into a static library, inside the build container
- `run.sh` — fetches the source (checksum pinned), builds, and runs the groups
  below (needs Docker, `curl`, `unzip`)
- `sweep.sh`, `backup.sh`, `props.sh` — the groups, run inside the limited
  container
- `litestream.yml` — configuration for the Litestream test
- `analyze.py` — turns `results/raw/*.jsonl` into the Markdown tables
- `results/` — raw samples, the Litestream transcript and the environment

The SQLite3 Multiple Ciphers source is downloaded into `vendor/`, which is
not committed. The keys in `src/main.rs` are fixed test values.

The databases live on the Docker volume `encrypted-sqlite-spike-data` (about
3 GB after a full run); remove it with
`docker volume rm encrypted-sqlite-spike-data encrypted-sqlite-spike-cargo`.
