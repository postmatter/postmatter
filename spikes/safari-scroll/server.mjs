// Serves page/ under the strict S-12 policy and stores what the test page
// posts to /result in results/raw/<client>.json.
// Usage: PORT=8739 node server.mjs (run.mjs imports it)
import { createServer } from "node:http";
import { readFile, writeFile, mkdir } from "node:fs/promises";
import { extname, join, normalize, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = fileURLToPath(new URL(".", import.meta.url));
const root = resolve(here, "page");
const port = Number(process.env.PORT ?? 8739);
const policy = ["default-src 'none'", "script-src 'self'", "connect-src 'self'", "style-src 'self'",
  "img-src 'self'", "base-uri 'none'", "frame-ancestors 'none'", "require-trusted-types-for 'script'",
  "trusted-types 'none'"].join("; ");
const types = { ".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8", ".css": "text/css; charset=utf-8" };
export const received = new Map();

export const server = createServer(async (req, res) => {
  const url = new URL(req.url, "http://x");
  if (req.method === "POST" && url.pathname === "/result") {
    const chunks = [];
    for await (const c of req) chunks.push(c);
    const client = (url.searchParams.get("client") ?? "unknown").replace(/[^a-z0-9._-]/gi, "_");
    await mkdir(resolve(here, "results/raw"), { recursive: true });
    await writeFile(resolve(here, `results/raw/${client}.json`), Buffer.concat(chunks));
    received.set(client, Date.now());
    console.log("result from", client);
    res.writeHead(204).end();
    return;
  }
  const file = normalize(join(root, url.pathname === "/" ? "index.html" : url.pathname));
  if (!file.startsWith(root)) { res.writeHead(404).end(); return; }
  try {
    const body = await readFile(file);
    res.writeHead(200, { "content-type": types[extname(file)] ?? "application/octet-stream",
      "content-security-policy": policy, "x-content-type-options": "nosniff", "cache-control": "no-store" });
    res.end(body);
  } catch {
    res.writeHead(404).end();
  }
}).listen(port, "127.0.0.1", () => console.log(`listening on http://127.0.0.1:${port}`));
