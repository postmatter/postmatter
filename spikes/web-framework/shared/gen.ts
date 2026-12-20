// Deterministic synthetic data, shared by the pages (seeding IndexedDB, live
// messages) and by build.mjs (the cold-start snapshot). Throwaway spike code
// (docs/spikes/web-framework.md).

export interface Channel {
  id: number;
  name: string;
  unread: number;
}

export interface Msg {
  id: number;
  ch: number;
  author: string;
  at: number;
  body: string;
}

export const CHANNELS = 50;
export const PER_CHANNEL = 100;
/** Messages kept on screen and in memory per channel (bounded window). */
export const WINDOW = 100;
/** Ids are ch * ID_SPAN + sequence, so a channel's messages form one key range. */
export const ID_SPAN = 1_000_000;

const WORDS = (
  "the a to of and in is it you that was for on are with as they be at one have this from or had by " +
  "word but what some we can out other were all there when up use your how said an each she which do " +
  "their time if will way about many then them write would like so these her long make thing see him " +
  "two has look more day could go come did number sound no most people my over know water than call " +
  "first who may down side been now find deploy review merge build release ticket meeting lunch"
).split(" ");
const NAMES = ["alice", "bob", "carol", "dave", "erin", "frank", "grace", "heidi", "ivan", "judy",
  "mallory", "niaj", "olivia", "peggy", "rupert", "sybil", "trent", "victor", "walter", "yolanda"];
const TOPICS = ["general", "random", "dev", "ops", "design", "support", "sales", "infra", "mobile", "web"];

function rng(seed: number) {
  let s = seed >>> 0 || 1;
  return () => ((s = (Math.imul(s, 1103515245) + 12345) >>> 0) / 2 ** 32);
}

export function channels(): Channel[] {
  return Array.from({ length: CHANNELS }, (_, id) => ({
    id,
    name: id < TOPICS.length ? TOPICS[id] : `${TOPICS[id % TOPICS.length]}-${Math.floor(id / TOPICS.length)}`,
    unread: id === 0 ? 0 : (id * 7) % 13,
  }));
}

function body(r: () => number): string {
  // 3 to 30 words: mean body about 85 characters, like the server spikes.
  const n = 3 + Math.floor(r() * r() * 28);
  const w: string[] = [];
  for (let i = 0; i < n; i++) w.push(WORDS[Math.floor(r() * WORDS.length)]);
  return w.join(" ");
}

export function messages(ch: number, count = PER_CHANNEL): Msg[] {
  const r = rng(ch + 1);
  const start = Date.UTC(2026, 11, 1) + ch * 60_000;
  return Array.from({ length: count }, (_, i) => ({
    id: ch * ID_SPAN + i + 1,
    ch,
    author: NAMES[Math.floor(r() * NAMES.length)],
    at: start + i * 97_000,
    body: body(r),
  }));
}

/** The n-th live message for channel ch (ids above the seeded range). */
export function live(ch: number, n: number): Msg {
  const r = rng(n * 31 + ch + 7);
  return {
    id: ch * ID_SPAN + 500_000 + n,
    ch,
    author: NAMES[n % NAMES.length],
    at: Date.UTC(2026, 11, 20) + n * 1000,
    body: body(r),
  };
}

/** "14:03", formatted the same way in every app. */
export function fmtTime(at: number): string {
  const d = new Date(at);
  return `${String(d.getUTCHours()).padStart(2, "0")}:${String(d.getUTCMinutes()).padStart(2, "0")}`;
}
