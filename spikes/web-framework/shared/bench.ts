// Measurement harness, imported first by every app. It drives the page only
// through the DOM (clicks, input events, live-message events) and observes the
// result in the DOM, so it is the same code for every framework. Results go to
// window.__result for bench/run.mjs. Throwaway spike code
// (docs/spikes/web-framework.md).
//
// Every timing runs from the action to the first frame after the DOM shows
// the expected result: requestAnimationFrame, then a task, which is after the
// browser has produced that frame.
import { seed } from "./data.ts";
import { ID_SPAN, CHANNELS, PER_CHANNEL, live } from "./gen.ts";

const scriptStart = performance.now();
const violations: { directive: string; blocked: string; sample: string }[] = [];
document.addEventListener("securitypolicyviolation", (e) =>
  violations.push({ directive: e.violatedDirective, blocked: e.blockedURI, sample: e.sample }));
const errors: string[] = [];
window.addEventListener("error", (e) => errors.push(String(e.message)));
window.addEventListener("unhandledrejection", (e) => errors.push(String(e.reason)));

const params = new URLSearchParams(location.search);
const mode = params.get("mode") ?? "startup";
const w = window as unknown as Record<string, unknown>;

/** Apps await this before booting; in seed mode it fills IndexedDB first. */
export const gate: Promise<void> = mode === "seed" ? seed() : Promise.resolve();

const $ = <T extends Element>(sel: string) => document.querySelector<T>(sel);

function shows(ch: number, lastId: number, count?: number): boolean {
  const ul = $<HTMLElement>("#messages");
  if (!ul || ul.dataset.ch !== String(ch)) return false;
  if (count !== undefined && ul.childElementCount !== count) return false;
  return (ul.lastElementChild as HTMLElement | null)?.dataset.id === String(lastId);
}

let step = "start";
function until(cond: () => boolean, ms = 10_000): Promise<void> {
  if (cond()) return Promise.resolve();
  return new Promise((ok, fail) => {
    const t = setTimeout(() => { mo.disconnect(); fail(new Error(`timed out at ${step}`)); }, ms);
    const mo = new MutationObserver(() => {
      if (cond()) { mo.disconnect(); clearTimeout(t); ok(); }
    });
    mo.observe(document.body, { subtree: true, childList: true, attributes: true, characterData: true });
  });
}

const painted = () => new Promise<void>((r) => requestAnimationFrame(() => setTimeout(r, 0)));

// Two numbers per action: update (until the DOM shows the result: the
// framework's work) and frame (until the next frame after that).
type Timing = { update: number; frame: number };
async function timed(label: string, action: () => void, cond: () => boolean): Promise<Timing> {
  step = label;
  const s = performance.now();
  action();
  await until(cond);
  const update = performance.now() - s;
  await painted();
  return { update, frame: performance.now() - s };
}

function stats(xs: number[]) {
  const s = [...xs].sort((a, b) => a - b);
  const q = (p: number) => s[Math.min(s.length - 1, Math.floor(s.length * p))];
  return { n: s.length, median: q(0.5), p95: q(0.95), max: s[s.length - 1] };
}

function summary(ts: Timing[]) {
  return { update: stats(ts.map((t) => t.update)), frame: stats(ts.map((t) => t.frame)) };
}

function click(ch: number) {
  $<HTMLButtonElement>(`button[data-ch="${ch}"]`)!.click();
}

function type(ta: HTMLTextAreaElement, value: string) {
  ta.value = value;
  ta.dispatchEvent(new Event("input", { bubbles: true }));
}

const countIs = (n: number) => () => $("#count")?.textContent === String(n);

async function full() {
  const out: Record<string, unknown> = {};
  // Switch to every channel: first visit reads IndexedDB, second is memory.
  const first: Timing[] = [];
  for (let ch = 1; ch < CHANNELS; ch++) first.push(await timed(`switch-idb ${ch}`, () => click(ch), () => shows(ch, ch * ID_SPAN + PER_CHANNEL)));
  const again: Timing[] = [];
  for (let ch = 0; ch < CHANNELS; ch++) {
    const c = (ch + 1) % CHANNELS;
    again.push(await timed(`switch-mem ${c}`, () => click(c), () => shows(c, c * ID_SPAN + PER_CHANNEL)));
  }
  out.switch_idb = summary(first);
  out.switch_mem = summary(again);
  // Now on channel 0. Keystrokes into the composer (counter must update).
  const ta = $<HTMLTextAreaElement>("#composer")!;
  const keys: Timing[] = [];
  let text = "";
  for (let i = 0; i < 200; i++) {
    if (text.length >= 50) { text = ""; type(ta, text); await until(countIs(0)); await painted(); }
    text += "a";
    const t = text;
    keys.push(await timed(`key ${i}`, () => type(ta, t), countIs(t.length)));
  }
  out.keystroke = summary(keys);
  type(ta, ""); await until(countIs(0));
  // Live messages into the open channel (window stays at 100).
  const liveOpen: Timing[] = [];
  for (let n = 0; n < 200; n++) {
    const m = live(0, n);
    liveOpen.push(await timed(`live-open ${n}`, () => window.dispatchEvent(new CustomEvent("spike:message", { detail: m })), () => shows(0, m.id, 100)));
  }
  out.live_open = summary(liveOpen);
  // Live messages into other channels (unread badge must change).
  const liveOther: Timing[] = [];
  for (let n = 0; n < 100; n++) {
    const ch = 1 + (n % (CHANNELS - 1));
    const badge = () => $(`button[data-ch="${ch}"] .badge`)?.textContent ?? "0";
    const want = String(Number(badge()) + 1);
    const m = live(ch, 1000 + n);
    liveOther.push(await timed(`live-other ${n}`, () => window.dispatchEvent(new CustomEvent("spike:message", { detail: m })), () => badge() === want));
  }
  out.live_other = summary(liveOther);
  // Optimistic send: text typed, then the send button; until it is on screen.
  const sends: Timing[] = [];
  for (let n = 0; n < 50; n++) {
    const t = `sent message number ${n}`;
    type(ta, t);
    await until(countIs(t.length));
    await painted();
    sends.push(await timed(`send ${n}`, () => $<HTMLButtonElement>("#send")!.click(),
      () => ($("#messages")?.lastElementChild?.querySelector(".body")?.textContent ?? "") === t));
  }
  out.send = summary(sends);
  out.dom_nodes = document.getElementsByTagName("*").length;
  const g = (w.gc as (() => void) | undefined);
  if (g) { g(); g(); }
  const mem = (performance as unknown as { memory?: { usedJSHeapSize: number } }).memory;
  if (mem) out.js_heap_bytes = mem.usedJSHeapSize;
  return out;
}

async function run() {
  await gate;
  if (mode === "seed") { w.__result = { mode, seeded: true }; return; }
  await until(() => shows(0, PER_CHANNEL, 100), 15_000);
  await painted();
  const nav = performance.getEntriesByType("navigation")[0] as PerformanceNavigationTiming | undefined;
  const startup = {
    script_ms: scriptStart,
    rendered_ms: performance.now(),
    response_end_ms: nav?.responseEnd,
    dom_interactive_ms: nav?.domInteractive,
    transfer_bytes: nav?.transferSize,
    source: w.__source,
  };
  const result: Record<string, unknown> = { mode, startup, trusted_types: "trustedTypes" in window };
  if (mode === "full") result.full = await full();
  result.violations = violations;
  result.errors = errors;
  w.__result = result;
}

run().catch((e) => {
  w.__result = { mode, error: String(e), violations, errors, trusted_types: "trustedTypes" in window };
});
