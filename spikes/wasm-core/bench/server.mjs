// Static server for the benchmark pages. The first path segment picks the
// Content-Security-Policy:
//   /a/...  the strict S-12 policy plus 'wasm-unsafe-eval'
//   /b/...  the strict S-12 policy as written (no 'wasm-unsafe-eval')
// Every response is cross-origin isolated (COOP + COEP), which S-12 asks for
// anyway and which gives the pages fine-grained timers.
// Usage: PORT=8737 node bench/server.mjs (bench/run.mjs imports it)
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join, normalize, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = fileURLToPath(new URL(".", import.meta.url));
const roots = { "": resolve(here), data: resolve(here, "../data") };
const port = Number(process.env.PORT ?? 8737);

const base = [
  "default-src 'none'",
  "connect-src 'self'",
  "style-src 'self'",
  "img-src 'self'",
  "base-uri 'none'",
  "form-action 'self'",
  "frame-ancestors 'none'",
  "require-trusted-types-for 'script'",
  "trusted-types 'none'",
];
export const POLICIES = {
  a: ["script-src 'self' 'wasm-unsafe-eval'", ...base].join("; "),
  b: ["script-src 'self'", ...base].join("; "),
};

const types = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".mjs": "text/javascript; charset=utf-8",
  ".wasm": "application/wasm",
  ".json": "application/json",
};

createServer(async (req, res) => {
  const url = new URL(req.url, "http://x");
  const parts = url.pathname.split("/").filter(Boolean);
  const policy = POLICIES[parts.shift()];
  let rootKey = "";
  if (parts[0] === "data") { rootKey = "data"; parts.shift(); }
  const root = roots[rootKey];
  const file = normalize(join(root, ...parts.length ? parts : ["index.html"]));
  if (!policy || !file.startsWith(root)) { res.writeHead(404).end(); return; }
  try {
    const body = await readFile(file);
    const ext = extname(file);
    res.writeHead(200, {
      "content-type": types[ext] ?? "application/octet-stream",
      "content-security-policy": policy,
      "cross-origin-opener-policy": "same-origin",
      "cross-origin-embedder-policy": "require-corp",
      "cross-origin-resource-policy": "same-origin",
      "x-content-type-options": "nosniff",
      "referrer-policy": "no-referrer",
      // Hashed assets are immutable in production; the page and data are not.
      "cache-control": ext === ".html" || rootKey === "data" ? "no-cache" : "public, max-age=31536000, immutable",
    });
    res.end(body);
  } catch {
    res.writeHead(404).end();
  }
}).listen(port, "127.0.0.1", () => console.log(`listening on http://127.0.0.1:${port}`));
