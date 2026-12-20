// Runs page/ in each browser and waits for its result (docs/spikes/safari-scroll.md).
//
//   playwright  Chromium, Firefox and WebKit (Playwright builds), headless
//   safari      Safari through safaridriver: a separate automation window,
//               not the user's own windows ("Allow remote automation" must be
//               on: safaridriver --enable)
//   ios         Safari in a dedicated iOS Simulator device that this script
//               creates, boots, uses and deletes again
//
// Usage: node run.mjs [--targets playwright,safari,ios] [--reps 3]
//        [--ios-runtime com.apple.CoreSimulator.SimRuntime.iOS-27-2]
import { chromium, firefox, webkit } from "playwright";
import { execFileSync, spawn } from "node:child_process";
import { writeFileSync } from "node:fs";
import { received } from "./server.mjs";

const args = Object.fromEntries(
  process.argv.slice(2).reduce((acc, a, i, all) => (a.startsWith("--") ? [...acc, [a.slice(2), all[i + 1]]] : acc), []),
);
const TARGETS = (args.targets ?? "playwright,safari,ios").split(",");
const REPS = Number(args.reps ?? 3);
const RUNTIME = args["ios-runtime"] ?? "com.apple.CoreSimulator.SimRuntime.iOS-27-2";
const BASE = `http://127.0.0.1:${process.env.PORT ?? 8739}`;
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const env = { date: new Date().toISOString(), browsers: {} };

async function waitFor(client, ms = 300_000) {
  const t0 = Date.now();
  while (!received.has(client)) {
    if (Date.now() - t0 > ms) throw new Error(`no result from ${client}`);
    await sleep(500);
  }
}

if (TARGETS.includes("playwright")) {
  for (const t of [chromium, firefox, webkit]) {
    const b = await t.launch();
    const page = await b.newPage({ viewport: { width: 420, height: 700 } });
    await page.goto(`${BASE}/?client=${t.name()}&reps=${REPS}`);
    await page.waitForFunction(() => window.__done, null, { timeout: 300_000 });
    env.browsers[t.name()] = b.version();
    await b.close();
    console.log("done", t.name());
  }
}

if (TARGETS.includes("safari")) {
  const port = 4447;
  const drv = spawn("safaridriver", ["-p", String(port)], { stdio: "ignore" });
  await sleep(1500);
  const wd = async (method, path, body) => {
    const r = await fetch(`http://127.0.0.1:${port}${path}`, { method, body: body && JSON.stringify(body), headers: { "content-type": "application/json" } });
    return r.json();
  };
  try {
    const s = await wd("POST", "/session", { capabilities: { alwaysMatch: { browserName: "safari" } } });
    if (!s.value?.sessionId) throw new Error(`safaridriver: ${JSON.stringify(s.value)}`);
    const id = s.value.sessionId;
    env.browsers.safari = s.value.capabilities?.browserVersion;
    await wd("POST", `/session/${id}/window/rect`, { width: 420, height: 800 });
    await wd("POST", `/session/${id}/url`, { url: `${BASE}/?client=safari&reps=${REPS}` });
    await waitFor("safari");
    await wd("DELETE", `/session/${id}`);
    console.log("done safari");
  } finally {
    drv.kill();
  }
}

if (TARGETS.includes("ios")) {
  const name = "postmatter-scroll-spike";
  const udid = execFileSync("xcrun", ["simctl", "create", name, "com.apple.CoreSimulator.SimDeviceType.iPhone-17", RUNTIME], { encoding: "utf8" }).trim();
  try {
    execFileSync("xcrun", ["simctl", "boot", udid]);
    execFileSync("xcrun", ["simctl", "bootstatus", udid, "-b"], { stdio: "ignore" });
    env.browsers.ios = RUNTIME.split(".").pop();
    // A freshly booted simulator can refuse openurl for a while after
    // bootstatus returns (first-boot setup); retry.
    for (let i = 0; ; i++) {
      try {
        execFileSync("xcrun", ["simctl", "openurl", udid, `${BASE}/?client=ios-safari&reps=${REPS}`], { stdio: "pipe" });
        break;
      } catch (e) {
        if (i >= 5) throw e;
        console.log("openurl failed, retrying");
        await sleep(15_000);
      }
    }
    await waitFor("ios-safari");
    console.log("done ios-safari");
  } finally {
    execFileSync("xcrun", ["simctl", "shutdown", udid], { stdio: "ignore" });
    execFileSync("xcrun", ["simctl", "delete", udid], { stdio: "ignore" });
  }
}

writeFileSync("results/env.json", JSON.stringify(env, null, 2) + "\n");
process.exit(0);
