// Framework-neutral data layer shared by every app: IndexedDB as the local
// cache, an in-memory window per visited channel, the cold-start snapshot and
// the live-message feed. Each app keeps its UI state in its own reactive
// primitives and calls only these functions. Throwaway spike code
// (docs/spikes/web-framework.md).
import { type Channel, type Msg, ID_SPAN, WINDOW, channels as genChannels, messages as genMessages, CHANNELS } from "./gen.ts";

export type { Channel, Msg };
export { WINDOW, fmtTime } from "./gen.ts";

const DB_NAME = "postmatter-spike";
let dbp: Promise<IDBDatabase> | null = null;
const memory = new Map<number, Msg[]>();

function req<T>(r: IDBRequest<T>): Promise<T> {
  return new Promise((ok, fail) => {
    r.onsuccess = () => ok(r.result);
    r.onerror = () => fail(r.error);
  });
}

function db(): Promise<IDBDatabase> {
  dbp ??= new Promise((ok, fail) => {
    const r = indexedDB.open(DB_NAME, 1);
    r.onupgradeneeded = () => {
      r.result.createObjectStore("channels", { keyPath: "id" });
      r.result.createObjectStore("messages", { keyPath: "id" });
    };
    r.onsuccess = () => ok(r.result);
    r.onerror = () => fail(r.error);
  });
  return dbp;
}

async function readWindow(ch: number): Promise<Msg[]> {
  const tx = (await db()).transaction("messages", "readonly");
  const range = IDBKeyRange.bound(ch * ID_SPAN, (ch + 1) * ID_SPAN - 1);
  const out: Msg[] = [];
  await new Promise<void>((ok, fail) => {
    const c = tx.objectStore("messages").openCursor(range, "prev");
    c.onsuccess = () => {
      const cur = c.result;
      if (!cur || out.length >= WINDOW) return ok();
      out.push(cur.value as Msg);
      cur.continue();
    };
    c.onerror = () => fail(c.error);
  });
  return out.reverse();
}

async function writeAll(chs: Channel[], msgs: Msg[]): Promise<void> {
  const tx = (await db()).transaction(["channels", "messages"], "readwrite");
  for (const c of chs) tx.objectStore("channels").put(c);
  for (const m of msgs) tx.objectStore("messages").put(m);
  await new Promise<void>((ok, fail) => {
    tx.oncomplete = () => ok();
    tx.onerror = () => fail(tx.error);
  });
}

export interface Boot {
  channels: Channel[];
  current: number;
  messages: Msg[];
  source: "idb" | "net";
}

/** Warm: channels and the open channel's window from IndexedDB. Cold (empty
 * cache): the initial-sync snapshot from the server, saved after render. */
export async function boot(): Promise<Boot> {
  const tx = (await db()).transaction("channels", "readonly");
  const chs = (await req(tx.objectStore("channels").getAll())) as Channel[];
  if (chs.length > 0) {
    const messages = await readWindow(0);
    memory.set(0, messages);
    (globalThis as Record<string, unknown>).__source = "idb";
    return { channels: chs, current: 0, messages, source: "idb" };
  }
  const snap = (await (await fetch("data/snapshot.json")).json()) as { channels: Channel[]; messages: Msg[] };
  memory.set(0, snap.messages);
  setTimeout(() => void writeAll(snap.channels, snap.messages), 0);
  (globalThis as Record<string, unknown>).__source = "net";
  return { channels: snap.channels, current: 0, messages: snap.messages, source: "net" };
}

/** The in-memory window if the channel was visited, else undefined. */
export function cached(ch: number): Msg[] | undefined {
  return memory.get(ch);
}

/** The channel's window: memory first, then IndexedDB. */
export async function load(ch: number): Promise<Msg[]> {
  const m = memory.get(ch);
  if (m) return m;
  const w = await readWindow(ch);
  memory.set(ch, w);
  return w;
}

/** Keep the app's current window for a channel (after appends). */
export function remember(ch: number, msgs: Msg[]): void {
  memory.set(ch, msgs);
}

/** Append to a window, dropping the oldest beyond WINDOW. Returns a new array. */
export function appended(win: readonly Msg[], m: Msg): Msg[] {
  const out = win.length >= WINDOW ? win.slice(win.length - WINDOW + 1) : win.slice();
  out.push(m);
  return out;
}

/** Live messages, as the sync layer would deliver them. */
export function onLive(cb: (m: Msg) => void): void {
  window.addEventListener("spike:message", (e) => cb((e as CustomEvent<Msg>).detail));
}

/** Fills IndexedDB with every channel's messages (benchmark set-up). */
export async function seed(): Promise<void> {
  const msgs: Msg[] = [];
  for (let ch = 0; ch < CHANNELS; ch++) msgs.push(...genMessages(ch));
  await writeAll(genChannels(), msgs);
}
