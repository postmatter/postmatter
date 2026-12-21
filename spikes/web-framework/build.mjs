// Builds every app with the same Vite settings into dist/<app>/, writes the
// cold-start snapshot, and records asset sizes (raw, gzip, brotli) in
// results/raw/sizes.jsonl. Throwaway spike code (docs/spikes/web-framework.md).
import { build } from "vite";
import { svelte } from "@sveltejs/vite-plugin-svelte";
import solid from "@solidjs/vite-plugin";
import { appendFileSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";
import { brotliCompressSync, constants, gzipSync } from "node:zlib";
import { channels, messages } from "./shared/gen.ts";

const APPS = {
  vanilla: [],
  preact: [],
  solid: [solid()],
  svelte: [svelte()],
};
const only = process.argv[2]?.split(",");

mkdirSync("results/raw", { recursive: true });
if (!only) writeFileSync("results/raw/sizes.jsonl", "");

for (const [app, plugins] of Object.entries(APPS)) {
  if (only && !only.includes(app)) continue;
  const outDir = resolve("dist", app);
  rmSync(outDir, { recursive: true, force: true });
  await build({
    root: resolve("apps", app),
    base: "./",
    logLevel: "warn",
    configFile: false,
    plugins,
    oxc: app === "preact" ? { jsx: { runtime: "automatic", importSource: "preact" } } : undefined,
    build: {
      outDir,
      emptyOutDir: true,
      target: "es2022",
      // No inline module-preload polyfill, no data: URIs: both clash with the CSP.
      modulePreload: { polyfill: false },
      assetsInlineLimit: 0,
      sourcemap: false,
    },
  });
  mkdirSync(join(outDir, "data"), { recursive: true });
  writeFileSync(join(outDir, "data/snapshot.json"), JSON.stringify({ channels: channels(), messages: messages(0) }));

  // Sizes of what the first render needs: every JS and CSS file.
  const files = readdirSync(join(outDir, "assets")).map((f) => join(outDir, "assets", f));
  const rec = { app, js: { raw: 0, gzip: 0, brotli: 0 }, css: { raw: 0, gzip: 0, brotli: 0 }, files: [] };
  for (const f of files) {
    const buf = readFileSync(f);
    const kind = f.endsWith(".js") ? "js" : f.endsWith(".css") ? "css" : null;
    if (!kind) continue;
    const gz = gzipSync(buf, { level: 9 }).length;
    const br = brotliCompressSync(buf, { params: { [constants.BROTLI_PARAM_QUALITY]: 11 } }).length;
    rec[kind].raw += buf.length;
    rec[kind].gzip += gz;
    rec[kind].brotli += br;
    rec.files.push({ file: f.split("/").pop(), raw: buf.length, gzip: gz, brotli: br });
  }
  const html = readFileSync(join(outDir, "index.html"));
  rec.html = { raw: html.length, inline_script: /<script(?![^>]*\bsrc=)[^>]*>/.test(html.toString()) };
  rec.snapshot = { raw: statSync(join(outDir, "data/snapshot.json")).size };
  appendFileSync("results/raw/sizes.jsonl", JSON.stringify(rec) + "\n");
  console.log(app, "js br", rec.js.brotli, "css br", rec.css.brotli);
}
