// Static server for the built apps (dist/<app>/). The first path segment
// picks the Content-Security-Policy, the second the app:
//   /strict/<app>/  S-12 as strict as it can be written: script-src 'self',
//                   Trusted Types required and no policy may be created
//   /named/<app>/   the same, but the two framework policy names are allowed
//                   (svelte-trusted-html, solid-templates)
// Every response is cross-origin isolated, as S-12 asks.
// Usage: PORT=8738 node bench/server.mjs (bench/run.mjs imports it)
import { createServer } from "node:http";
import { readFile } from "node:fs/promises";
import { extname, join, normalize, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const dist = resolve(fileURLToPath(new URL("../dist", import.meta.url)));
const port = Number(process.env.PORT ?? 8738);

const base = [
  "default-src 'none'",
  "script-src 'self'",
  "connect-src 'self'",
  "style-src 'self'",
  "img-src 'self'",
  "base-uri 'none'",
  "form-action 'self'",
  "frame-ancestors 'none'",
  "require-trusted-types-for 'script'",
];
export const POLICIES = {
  strict: [...base, "trusted-types 'none'"].join("; "),
  named: [...base, "trusted-types svelte-trusted-html solid-templates"].join("; "),
};

const types = {
  ".html": "text/html; charset=utf-8",
  ".js": "text/javascript; charset=utf-8",
  ".css": "text/css; charset=utf-8",
  ".json": "application/json",
};

export const server = createServer(async (req, res) => {
  const url = new URL(req.url, "http://x");
  const parts = url.pathname.split("/").filter(Boolean);
  const policy = POLICIES[parts.shift()];
  const file = normalize(join(dist, ...(parts.length > 1 ? parts : [...parts, "index.html"])));
  if (!policy || !file.startsWith(dist)) { res.writeHead(404).end(); return; }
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
      "cache-control": ext === ".html" || ext === ".json" ? "no-cache" : "public, max-age=31536000, immutable",
    });
    res.end(body);
  } catch {
    res.writeHead(404).end();
  }
}).listen(port, "127.0.0.1");
