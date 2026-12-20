// Runs the built apps in Chromium, Firefox and WebKit through Playwright and
// appends one JSON line per page load to results/raw/<phase>.jsonl.
//
// Phases:
//   csp     every app under both policies (bench/server.mjs) in every engine:
//           does it render, and what does the browser report as blocked
//   perf    per fresh profile: a cold load (empty caches, data from the
//           server), seeding IndexedDB, warm loads, then the full interaction
//           run; in Chromium, Chromium with 4x CPU slowdown, Firefox, WebKit
//   cold4g  cold and warm loads in Chromium with 4x CPU slowdown and a
//           throttled network (P-WEB-3's mid-range laptop on fast 4G)
//   memory  the full run in Chromium with precise heap figures and forced GC
//
// Usage: node bench/run.mjs [--phases csp,perf,cold4g,memory] [--launches 6]
//        [--warm 5] [--apps vanilla,preact,solid,svelte] [--only chromium,webkit]
import { chromium, firefox, webkit } from "playwright";
import { appendFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { cpus, release, tmpdir, totalmem } from "node:os";
import { join } from "node:path";
import { execFileSync } from "node:child_process";

const args = Object.fromEntries(
  process.argv.slice(2).reduce((acc, a, i, all) => (a.startsWith("--") ? [...acc, [a.slice(2), all[i + 1]]] : acc), []),
);
const PHASES = (args.phases ?? "csp,perf,cold4g,memory").split(",");
const LAUNCHES = Number(args.launches ?? 6);
const WARM = Number(args.warm ?? 5);
const APPS = (args.apps ?? "vanilla,preact,solid,svelte").split(",");
const ONLY = args.only ? args.only.split(",") : null;
const OUT = "results/raw";

process.env.PORT ??= "8738";
await import("./server.mjs");
const BASE = `http://127.0.0.1:${process.env.PORT}`;

// Network for cold4g: 9 Mbit/s down, 1.5 Mbit/s up, 150 ms round trip.
const FAST_4G = { offline: false, latency: 150, downloadThroughput: (9e6 / 8) | 0, uploadThroughput: (1.5e6 / 8) | 0 };
const CONFIGS = [
  { name: "chromium", type: chromium },
  { name: "chromium-4x", type: chromium, cpu: 4 },
  { name: "firefox", type: firefox },
  { name: "webkit", type: webkit },
].filter((c) => !ONLY || ONLY.includes(c.name));

let seed = 4242;
const rand = () => ((seed = (seed * 1103515245 + 12345) & 0x7fffffff) / 0x7fffffff);
const shuffle = (xs) => xs.map((x) => [rand(), x]).sort((a, b) => a[0] - b[0]).map((p) => p[1]);

async function withProfile(cfg, fn) {
  const dir = mkdtempSync(join(tmpdir(), "web-framework-"));
  const ctx = await cfg.type.launchPersistentContext(dir, { headless: true, args: cfg.args ?? [] });
  try {
    const page = ctx.pages()[0] ?? (await ctx.newPage());
    if (cfg.cpu || cfg.net) {
      const cdp = await ctx.newCDPSession(page);
      if (cfg.cpu) await cdp.send("Emulation.setCPUThrottlingRate", { rate: cfg.cpu });
      if (cfg.net) {
        await cdp.send("Network.enable");
        await cdp.send("Network.emulateNetworkConditions", cfg.net);
      }
    }
    const console_ = [];
    page.on("console", (m) => ["error", "warning"].includes(m.type()) && console_.push(`${m.type()}: ${m.text()}`));
    page.on("pageerror", (e) => console_.push(`pageerror: ${e}`));
    return await fn(page, console_);
  } finally {
    await ctx.close();
    rmSync(dir, { recursive: true, force: true });
  }
}

async function load(page, url, timeout = 120_000) {
  await page.goto(url);
  await page.waitForFunction(() => window.__result, null, { timeout, polling: 50 });
  return page.evaluate(() => window.__result);
}

function write(file, rec) {
  appendFileSync(join(OUT, `${file}.jsonl`), JSON.stringify(rec) + "\n");
}

mkdirSync(OUT, { recursive: true });

const env = {
  date: new Date().toISOString(),
  node: process.version,
  playwright: execFileSync("npx", ["playwright", "--version"], { encoding: "utf8" }).trim(),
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

if (PHASES.includes("csp")) {
  writeFileSync(join(OUT, "csp.jsonl"), "");
  for (const cfg of CONFIGS.filter((c) => !c.cpu)) {
    for (const app of APPS) {
      for (const policy of ["strict", "named"]) {
        const rec = await withProfile(cfg, async (page, con) => {
          const r = await load(page, `${BASE}/${policy}/${app}/?mode=startup`, 30_000).catch((e) => ({ error: String(e).split("\n")[0] }));
          return { ...r, console: con };
        });
        write("csp", { config: cfg.name, app, policy, ...rec });
        console.log("csp", cfg.name, app, policy, rec.error ? `FAILED ${rec.error}` : "rendered",
          (rec.violations ?? []).map((v) => v.directive).join(",") || "-");
      }
    }
  }
}

if (PHASES.includes("perf")) {
  for (const cfg of CONFIGS) writeFileSync(join(OUT, `${cfg.name}.jsonl`), "");
  for (let launch = 0; launch < LAUNCHES; launch++) {
    for (const cfg of CONFIGS) {
      for (const app of shuffle(APPS)) {
        await withProfile(cfg, async (page, con) => {
          const url = `${BASE}/named/${app}/`;
          write(cfg.name, { config: cfg.name, app, launch, kind: "cold", ...(await load(page, `${url}?mode=startup`)) });
          await load(page, `${url}?mode=seed`);
          for (let i = 0; i < WARM; i++) {
            write(cfg.name, { config: cfg.name, app, launch, kind: "warm", index: i, ...(await load(page, `${url}?mode=startup`)) });
          }
          const full = await load(page, `${url}?mode=full`, 300_000);
          write(cfg.name, { config: cfg.name, app, launch, kind: "full", ...full, console: con });
          console.log(launch, cfg.name, app, full.error ? `ERROR ${full.error}` :
            `warm ${full.startup.rendered_ms.toFixed(0)} ms, switch ${full.full.switch_mem.update.median.toFixed(2)} ms, key ${full.full.keystroke.update.median.toFixed(2)} ms`);
        });
      }
    }
  }
}

if (PHASES.includes("cold4g") && (!ONLY || ONLY.includes("chromium"))) {
  writeFileSync(join(OUT, "cold4g.jsonl"), "");
  const cfg = { name: "chromium-4x-4g", type: chromium, cpu: 4, net: FAST_4G };
  for (let launch = 0; launch < LAUNCHES; launch++) {
    for (const app of shuffle(APPS)) {
      await withProfile(cfg, async (page) => {
        const url = `${BASE}/named/${app}/?mode=startup`;
        write("cold4g", { config: cfg.name, app, launch, kind: "cold", ...(await load(page, url)) });
        for (let i = 0; i < 3; i++) write("cold4g", { config: cfg.name, app, launch, kind: "warm", index: i, ...(await load(page, url)) });
      });
    }
  }
}

if (PHASES.includes("memory") && (!ONLY || ONLY.includes("chromium"))) {
  writeFileSync(join(OUT, "memory.jsonl"), "");
  const cfg = { name: "memory", type: chromium, args: ["--js-flags=--expose-gc", "--enable-precise-memory-info"] };
  for (let launch = 0; launch < 3; launch++) {
    for (const app of shuffle(APPS)) {
      await withProfile(cfg, async (page) => {
        const url = `${BASE}/named/${app}/`;
        await load(page, `${url}?mode=seed`);
        const r = await load(page, `${url}?mode=full`, 300_000);
        write("memory", { config: cfg.name, app, launch, js_heap_bytes: r.full?.js_heap_bytes, dom_nodes: r.full?.dom_nodes, error: r.error });
      });
    }
  }
}
process.exit(0);
