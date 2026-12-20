# Rust client core as WebAssembly spike

Throwaway measurement code. Not part of the product workspace; nothing here
ships. Results and method: [`docs/spikes/wasm-core.md`](../../docs/spikes/wasm-core.md).

- `crates/protocol/` — wire types: 19 server event types, 3 client frames
- `crates/core/` — the sans-IO client core (`#![forbid(unsafe_code)]`)
- `crates/web/` — the thin wasm-bindgen binding crate over the core
- `crates/hello/` — one-function wasm-bindgen module, the size floor
- `crates/tools/` — `gen` writes the inputs to `data/`; `replay` runs the
  conformance script through the Rust core
- `ts/core.ts` — the same core in TypeScript; `ts/replay.ts` runs the script
- `build.sh` — builds every WebAssembly variant and the TypeScript bundle into
  `bench/`, and writes `results/sizes.json`
- `bench/server.mjs` — static server with the S-12 policy, with and without
  `'wasm-unsafe-eval'`, cross-origin isolated
- `bench/page.js` — the measurement page; `bench/run.mjs` drives it in
  Chromium, Firefox and WebKit through Playwright
- `analyze.py` — turns `results/` into the Markdown tables
- `results/` — sizes, raw page results and the environment

Reproduce (macOS or Linux; Rust with the `wasm32-unknown-unknown` target,
`wasm-bindgen-cli` 0.2.130, binaryen, brotli, Node):

```sh
npm install && npx playwright install chromium firefox webkit
cargo build --release -p tools && ./target/release/gen data
./target/release/replay < data/conformance.jsonl > rust.out
npx esbuild ts/replay.ts --bundle --platform=node --format=esm --outfile=ts/dist/replay.mjs
node ts/dist/replay.mjs < data/conformance.jsonl > ts.out
cmp rust.out ts.out
./build.sh
node bench/run.mjs --launches 8 --warm 5
python3 analyze.py
```
