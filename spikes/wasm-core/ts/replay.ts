// Runs a conformance script through the TypeScript core and prints one JSON
// line per step, like crates/tools/src/replay.rs.
// Usage: node dist/replay.mjs < data/conformance.jsonl
import { readFileSync } from "node:fs";
import { Core } from "./core.ts";

const core = new Core();
const lines = readFileSync(0, "utf8").split("\n").filter((l) => l.length > 0);
const out: string[] = [];
for (const line of lines) {
  const s = JSON.parse(line);
  let r: unknown;
  switch (s.op) {
    case "frame":
      try { r = core.applyFrame(JSON.stringify(s.data)); } catch { r = "error"; }
      break;
    case "send": r = core.send(s.channel, s.body, s.nonce, s.now); break;
    case "retry": r = core.retry(s.nonce); break;
    case "connected": r = core.connected(); break;
    case "open": r = core.open(s.channel); break;
    case "fetch_older": r = core.fetchOlder(s.channel); break;
    case "mark_read": r = core.markRead(s.channel); break;
    case "view": r = core.view(s.channel, s.limit, s.now); break;
    case "sidebar": r = core.sidebar(); break;
    default: throw new Error("unknown op " + s.op);
  }
  out.push(JSON.stringify(r));
}
process.stdout.write(out.join("\n") + "\n");
