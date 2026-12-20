// Runs the benchmark pages in Chromium, Firefox and WebKit through Playwright
// and appends one JSON line per page load to results/raw/<config>.jsonl.
//
// Each launch uses a fresh browser profile, so its first load is cold (empty
// HTTP and code caches). The next loads in the same profile are warm. Then
// one load runs the steady-state loops.
//
// Usage: node bench/run.mjs [--launches 8] [--warm 5] [--only chromium,webkit]
import { chromium, firefox, webkit } from "playwright";
import { appendFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { cpus, release, tmpdir, totalmem } from "node:os";
import { join } from "node:path";
import { execFileSync } from "node:child_process";

const args = Object.fromEntries(
  process.argv.slice(2).reduce((acc, a, i, all) => (a.startsWith("--") ? [...acc, [a.slice(2), all[i + 1]]] : acc), []),
);
const LAUNCHES = Number(args.launches ?? 8);
const WARM = Number(args.warm ?? 5);
const ONLY = args.only ? args.only.split(",") : null;
const VARIANTS = (args.variants ?? "ts,json-z,json-3,swb-z").split(",");
const OUT = "results/raw";

process.env.PORT ??= "8737";
await import("./server.mjs");
const BASE = `http://127.0.0.1:${process.env.PORT}`;

const CONFIGS = [
  { name: "chromium", type: chromium, throttle: 1 },
  { name: "chromium-4x", type: chromium, throttle: 4 },
  { name: "firefox", type: firefox, throttle: 1 },
  { name: "webkit", type: webkit, throttle: 1 },
].filter((c) => !ONLY || ONLY.includes(c.name));

// Seeded shuffle so the run order is reproducible but variants interleave.
let seed = 12345;
const rand = () => ((seed = (seed * 1103515245 + 12345) & 0x7fffffff) / 0x7fffffff);
const shuffle = (xs) => xs.map((x) => [rand(), x]).sort((a, b) => a[0] - b[0]).map((p) => p[1]);

async function withProfile(cfg, fn) {
  const dir = mkdtempSync(join(tmpdir(), "wasm-core-"));
  const ctx = await cfg.type.launchPersistentContext(dir, { headless: true });
  try {
    const page = ctx.pages()[0] ?? (await ctx.newPage());
    if (cfg.throttle > 1) {
      const cdp = await ctx.newCDPSession(page);
      await cdp.send("Emulation.setCPUThrottlingRate", { rate: cfg.throttle });
    }
    const errors = [];
    page.on("pageerror", (e) => errors.push(String(e)));
    page.on("console", (m) => m.type() === "error" && errors.push(m.text()));
    return await fn(page, errors);
  } finally {
    await ctx.close();
    rmSync(dir, { recursive: true, force: true });
  }
}

async function load(page, url, timeout = 180_000) {
  await page.goto(url);
  await page.waitForFunction(() => window.__result, null, { timeout, polling: 50 });
  return page.evaluate(() => window.__result);
}

function write(cfg, rec) {
  appendFileSync(join(OUT, `${cfg.name}.jsonl`), JSON.stringify({ config: cfg.name, ...rec }) + "\n");
}

mkdirSync(OUT, { recursive: true });

// Environment.
const env = {
  date: new Date().toISOString(),
  node: process.version,
  playwright: JSON.parse(execFileSync("npx", ["playwright", "--version"], { encoding: "utf8" }).replace(/^Version (.*)\s*$/, '"$1"')),
  os: `macOS ${execFileSync("sw_vers", ["-productVersion"], { encoding: "utf8" }).trim()} (Darwin ${release()})`,
  cpu: cpus()[0].model,
  cores: cpus().length,
  memory_gib: Math.round(totalmem() / 2 ** 30),
  power: execFileSync("pmset", ["-g", "batt"], { encoding: "utf8" }).split("\n")[0],
  browsers: {},
};
for (const t of [chromium, firefox, webkit]) {
  const b = await t.launch();
  env.browsers[t.name()] = b.version();
  await b.close();
}
writeFileSync("results/env.json", JSON.stringify(env, null, 2) + "\n");
console.log(env);

// CSP check: the strict policy without 'wasm-unsafe-eval' (path /b/).
for (const cfg of CONFIGS.filter((c) => c.throttle === 1)) {
  for (const v of ["ts", "json-z"]) {
    const rec = await withProfile(cfg, async (page, errors) => {
      const r = await load(page, `${BASE}/b/index.html?v=${v}&mode=startup`, 30_000).catch((e) => ({ error: String(e) }));
      return { ...r, page_errors: errors };
    });
    appendFileSync(join(OUT, "csp-b.jsonl"), JSON.stringify({ config: cfg.name, variant: v, ...rec }) + "\n");
    console.log("csp-b", cfg.name, v, rec.error ? "FAILED: " + rec.error.split("\n")[0] : "ok", rec.violations?.map((x) => x.directive));
  }
}

// Memory (Chromium only; forced GC and precise heap figures).
if (!ONLY || ONLY.includes("chromium")) {
  const cfg = { name: "memory", type: { launchPersistentContext: (d, o) => chromium.launchPersistentContext(d, { ...o, args: ["--js-flags=--expose-gc", "--enable-precise-memory-info"] }) }, throttle: 1 };
  for (let launch = 0; launch < 3; launch++) {
    for (const v of ["ts", "json-z", "swb-z"]) {
      await withProfile(cfg, async (page) => {
        const r = await load(page, `${BASE}/a/index.html?v=${v}&mode=memory`);
        write(cfg, { launch, kind: "memory", ...r });
        console.log("memory", v, r.error ?? r.memory);
      });
    }
  }
}

// Main runs, under the policy with 'wasm-unsafe-eval' (path /a/).
for (let launch = 0; launch < LAUNCHES; launch++) {
  for (const cfg of CONFIGS) {
    for (const v of shuffle(VARIANTS)) {
      await withProfile(cfg, async (page, errors) => {
        const url = `${BASE}/a/index.html?v=${v}`;
        write(cfg, { launch, kind: "cold", ...(await load(page, `${url}&mode=startup`)), page_errors: [...errors] });
        for (let w = 0; w < WARM; w++) {
          write(cfg, { launch, kind: "warm", warm_index: w, ...(await load(page, `${url}&mode=startup`)) });
        }
        const full = await load(page, `${url}&mode=full`);
        write(cfg, { launch, kind: "full", ...full, page_errors: [...errors] });
        console.log(launch, cfg.name, v, full.error ? "ERROR " + full.error : `ready ${full.startup.core_ready_ms.toFixed(1)} ms, live ${full.full.live_1_plus_view.median.toFixed(3)} ms`);
      });
    }
  }
}
process.exit(0);
