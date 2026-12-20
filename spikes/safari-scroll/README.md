# Safari scroll spike

Throwaway measurement code. Results and method:
[`docs/spikes/safari-scroll.md`](../../docs/spikes/safari-scroll.md).

- `page/`: the test page (`test.js` holds the strategies and scenarios)
- `server.mjs`: static server with a strict CSP; stores posted results in
  `results/raw/<client>.json`
- `run.mjs`: runs the page in `--targets playwright,safari,ios`
  (Playwright's three engines; desktop Safari through `safaridriver`, which
  needs "Allow remote automation"; iOS Safari in a temporary simulator that
  the run creates and deletes)
- `analyze.py`: writes `results/tables.md`

Run: `npm ci && npx playwright install && node run.mjs && python3 analyze.py > results/tables.md`.
