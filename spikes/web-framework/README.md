# Web framework bake-off spike

Throwaway measurement code. Not part of the product workspace; nothing here
ships. Results and method: [`docs/spikes/web-framework.md`](../../docs/spikes/web-framework.md).

- `apps/<app>/`: the same channel screen in no framework (`vanilla`), Preact
  11 with signals, Solid 2 and Svelte 5
- `shared/gen.ts`: deterministic synthetic channels and messages
- `shared/data.ts`: the framework-neutral data layer (IndexedDB cache,
  in-memory windows, cold-start snapshot, live messages)
- `shared/bench.ts`: the measurement harness every app imports first; it
  drives and observes the page only through the DOM
- `shared/app.css`: one stylesheet for all apps
- `build.mjs`: builds every app with identical Vite settings into `dist/`
  and records sizes
- `bench/server.mjs`: static server with the two CSP variants
- `bench/run.mjs`: Playwright runner (phases csp, perf, cold4g, memory)
- `analyze.py`: turns `results/raw/*.jsonl` into `results/tables.md`
- `results/`: raw data and the environment

Run: `npm ci && npx playwright install && node build.mjs && node bench/run.mjs`.
