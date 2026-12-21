# Dependency audit spike

Throwaway measurement code. Not part of the product workspace; nothing here
ships. Results and method: [`docs/spikes/dependency-audit.md`](../../docs/spikes/dependency-audit.md).

- `src/main.rs`: a stand-in for the server that uses each candidate
  dependency once; features `tls-aws-lc`, `tls-graviola` and `tls-ring` pick
  the rustls provider (none by default)
- `Dockerfile`: tool image with pinned cargo-geiger, cargo-deny, cargo-vet
  and tokei, plus musl-gcc
- `run.sh`: builds the image and runs every group (needs Docker)
- `tree.py`: dependency-tree facts from `cargo tree` and `cargo metadata`
- `audit.sh`: the groups `build`, `geiger`, `native`, `deny` and `vet`, run
  inside the container
- `geiger_compact.py`: reduces cargo-geiger's JSON to per-crate counts
- `deny.toml`, `vet-imports.toml`: the cargo-deny policy and the public
  cargo-vet audit sets that were tested
- `analyze.py`: turns `results/raw/*.jsonl` into the Markdown tables
  (`results/tables.md`)
- `results/`: raw data and the environment

The crate registry lives on the Docker volume `dependency-audit-cargo`;
remove it with `docker volume rm dependency-audit-cargo`.
