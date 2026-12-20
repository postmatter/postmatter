// Benchmark page. Query: v=<variant> (ts, or a directory under pkg/),
// mode=startup|full. Results go to window.__result for bench/run.mjs.
//
// startup: time to a usable core — import the module, instantiate the
//   WebAssembly (none for ts), apply the first sync frame, build the first
//   view. This is what the core adds to a warm or cold load (P-WEB-2/3).
// full: the same, then steady-state loops for the boundary costs.

const violations = [];
document.addEventListener("securitypolicyviolation", (e) => {
  violations.push({ directive: e.effectiveDirective, blocked: e.blockedURI, sample: e.sample });
});

const params = new URLSearchParams(location.search);
const variant = params.get("v");
const mode = params.get("mode") ?? "startup";
const NOW = 1_800_000_000_000; // fixed, so typing notices have expired
const now = () => performance.now();

async function text(path) {
  const r = await fetch(path);
  if (!r.ok) throw new Error(`${path}: ${r.status}`);
  return r.text();
}

function median(xs) {
  const s = [...xs].sort((a, b) => a - b);
  return s.length ? s[Math.floor(s.length / 2)] : null;
}
function pct(xs, p) {
  const s = [...xs].sort((a, b) => a - b);
  return s.length ? s[Math.min(s.length - 1, Math.floor(s.length * p))] : null;
}
function stats(xs) {
  return { n: xs.length, median: median(xs), p95: pct(xs, 0.95), min: Math.min(...xs), max: Math.max(...xs) };
}

async function sha256(s) {
  const d = await crypto.subtle.digest("SHA-256", new TextEncoder().encode(s));
  return [...new Uint8Array(d)].map((b) => b.toString(16).padStart(2, "0")).join("");
}

async function loadAdapter() {
  const t0 = now();
  if (variant === "ts") {
    const m = await import("./dist/ts-core.js");
    const t1 = now();
    return {
      timing: { import_ms: t1 - t0, instantiate_ms: 0 },
      memory: () => null,
      create: () => new m.Core(),
      free: () => {},
      applyFrame: (c, s) => c.applyFrame(s),
      view: (c, ch, limit) => c.view(ch, limit, NOW),
      sidebar: (c) => c.sidebar(),
    };
  }
  const m = await import(`./pkg/${variant}/web_core.js`);
  const t1 = now();
  const exports = await m.default();
  const t2 = now();
  const js = variant.startsWith("swb");
  return {
    timing: { import_ms: t1 - t0, instantiate_ms: t2 - t1 },
    memory: () => exports.memory.buffer.byteLength,
    create: () => new m.WebCore(),
    free: (c) => c.free(),
    applyFrame: js ? (c, s) => c.apply_frame_js(s) : (c, s) => JSON.parse(c.apply_frame(s)),
    view: js ? (c, ch, limit) => c.view_js(ch, limit, NOW) : (c, ch, limit) => JSON.parse(c.view_json(ch, limit, NOW)),
    sidebar: (c) => JSON.parse(c.sidebar_json()),
  };
}

async function run() {
  // Inputs are fetched before timing starts; in the product they would come
  // from IndexedDB or the socket.
  const [meta, sync] = await Promise.all([text("data/meta.json").then(JSON.parse), text("data/sync.json")]);
  const ch = meta.view_channel;

  if (mode === "memory") {
    // Chromium only, and before the core has been used at all: WebAssembly
    // linear memory only grows, so its size after this is the high-water mark
    // of the state (plus parsing transients). The JS heap is read after a
    // forced GC (needs --js-flags=--expose-gc and --enable-precise-memory-info)
    // and does not include linear memory.
    const A = await loadAdapter();
    const singles = await text("data/singles.json").then(JSON.parse);
    const heap = () => { gc(); gc(); return performance.memory.usedJSHeapSize; };
    const before = heap();
    const wasmBefore = A.memory();
    const c = A.create();
    A.applyFrame(c, sync);
    for (const f of singles) A.applyFrame(c, f);
    const after = heap();
    const memory = { js_heap_before: before, js_heap_after: after, wasm_before: wasmBefore, wasm_after: A.memory() };
    memory.messages_in_view_channel = A.view(c, ch, 100_000).messages.length;
    A.free(c);
    return { variant, mode, memory };
  }

  const t0 = now();
  const A = await loadAdapter();
  const t1 = now();
  const core = A.create();
  A.applyFrame(core, sync);
  const t2 = now();
  A.view(core, ch, 100);
  const t3 = now();
  A.sidebar(core);
  const t4 = now();

  const res = {
    variant, mode,
    isolated: self.crossOriginIsolated,
    ua: navigator.userAgent,
    startup: {
      ...A.timing,
      first_sync_ms: t2 - t1,
      first_view_ms: t3 - t2,
      first_sidebar_ms: t4 - t3,
      core_ready_ms: t4 - t0,
      since_navigation_ms: t4,
    },
    resources: performance.getEntriesByType("resource")
      .filter((e) => /\.(js|wasm)$/.test(new URL(e.name).pathname))
      .map((e) => ({ name: new URL(e.name).pathname.split("/").slice(-1)[0], duration: e.duration, transfer: e.transferSize })),
  };

  if (mode === "full") {
    const [singles, batches] = await Promise.all([
      text("data/singles.json").then(JSON.parse),
      text("data/batches.json").then(JSON.parse),
    ]);

    // B1: apply the 2,500-message sync frame to a fresh core.
    const sync_ms = [];
    for (let i = 0; i < 15; i++) {
      const c = A.create();
      const s = now();
      A.applyFrame(c, sync);
      sync_ms.push(now() - s);
      A.free(c);
    }

    // B3: build the 100-message view as JS objects. Timed in blocks of 20.
    const view_ms = [];
    for (let b = 0; b < 25; b++) {
      const s = now();
      for (let i = 0; i < 20; i++) A.view(core, ch, 100);
      view_ms.push((now() - s) / 20);
    }

    // B4: the live path — one new message arrives, the open channel's view is
    // rebuilt. Applied before B2 because the singles carry lower cursors.
    const live_ms = [];
    for (let b = 0; b < singles.length / 20; b++) {
      const s = now();
      for (let i = b * 20; i < b * 20 + 20; i++) {
        A.applyFrame(core, singles[i]);
        A.view(core, ch, 100);
      }
      live_ms.push((now() - s) / 20);
    }

    // B2: one frame of 100 new messages.
    const batch_ms = [];
    for (const f of batches) {
      const s = now();
      A.applyFrame(core, f);
      batch_ms.push(now() - s);
    }

    res.full = {
      sync_2500: stats(sync_ms.slice(3)),
      view_100: stats(view_ms.slice(5)),
      live_1_plus_view: stats(live_ms.slice(10)),
      batch_100: stats(batch_ms.slice(10)),
      wasm_memory_bytes: A.memory(),
    };
    res.digest = await sha256(JSON.stringify(A.view(core, ch, 100_000)) + JSON.stringify(A.sidebar(core)));
  }
  A.free(core);
  return res;
}

run().then(
  (r) => { r.violations = violations; window.__result = r; document.getElementById("status").textContent = "done"; },
  (e) => { window.__result = { variant, mode, error: String(e && e.stack || e), violations }; },
);
