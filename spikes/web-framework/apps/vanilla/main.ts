// Baseline: the same screen with no framework, hand-written DOM updates.
// Throwaway spike code (docs/spikes/web-framework.md).
import { gate } from "../../shared/bench.ts";
import { type Channel, type Msg, appended, boot, cached, fmtTime, load, onLive, remember } from "../../shared/data.ts";

function el<K extends keyof HTMLElementTagNameMap>(tag: K, cls?: string, text?: string): HTMLElementTagNameMap[K] {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text !== undefined) e.textContent = text;
  return e;
}

function row(m: Msg): HTMLLIElement {
  const li = el("li", "msg");
  li.dataset.id = String(m.id);
  const meta = el("div", "meta");
  meta.append(el("span", "author", m.author), el("time", undefined, fmtTime(m.at)));
  li.append(meta, el("p", "body", m.body));
  return li;
}

await gate;
const b = await boot();
const channels: Channel[] = b.channels;
let current = b.current;
let messages: Msg[] = b.messages;
const drafts = new Map<number, string>();
let sent = 0;

const root = document.getElementById("app")!;
const shell = el("div", "shell");
const nav = el("nav");
nav.id = "channels";
const navList = el("ul");
const buttons: HTMLButtonElement[] = [];
const badges: (HTMLSpanElement | null)[] = [];
const main = el("main");
const header = el("header");
const title = el("h1");
header.append(title);
const list = el("ul");
list.id = "messages";
const compose = el("div", "compose");
const ta = el("textarea");
ta.id = "composer";
const count = el("span", undefined, "0");
count.id = "count";
const send = el("button", undefined, "Send");
send.id = "send";
send.type = "button";
compose.append(ta, count, send);
main.append(header, list, compose);
nav.append(navList);
shell.append(nav, main);

function setBadge(c: Channel) {
  const i = c.id;
  if (c.unread > 0) {
    if (!badges[i]) { badges[i] = el("span", "badge"); buttons[i].append(badges[i]!); }
    badges[i]!.textContent = String(c.unread);
  } else if (badges[i]) {
    badges[i]!.remove();
    badges[i] = null;
  }
}

for (const c of channels) {
  const li = el("li");
  const btn = el("button", c.id === current ? "ch active" : "ch");
  btn.dataset.ch = String(c.id);
  btn.append(el("span", "name", `# ${c.name}`));
  buttons[c.id] = btn;
  badges[c.id] = null;
  setBadge(c);
  btn.addEventListener("click", () => void select(c.id));
  li.append(btn);
  navList.append(li);
}

function showList() {
  list.dataset.ch = String(current);
  list.replaceChildren(...messages.map(row));
}

function setDraft(v: string) {
  ta.value = v;
  count.textContent = String(v.length);
  send.disabled = v.length === 0;
}

async function select(id: number) {
  if (id === current) return;
  drafts.set(current, ta.value);
  buttons[current].className = "ch";
  current = id;
  buttons[id].className = "ch active";
  channels[id].unread = 0;
  setBadge(channels[id]);
  title.textContent = `# ${channels[id].name}`;
  setDraft(drafts.get(id) ?? "");
  const want = id;
  messages = cached(id) ?? (await load(id));
  if (want === current) showList();
}

function add(m: Msg) {
  if (m.ch === current) {
    messages = appended(messages, m);
    remember(current, messages);
    list.append(row(m));
    while (list.childElementCount > messages.length) list.firstElementChild!.remove();
  } else {
    const w = cached(m.ch);
    if (w) remember(m.ch, appended(w, m));
    channels[m.ch].unread += 1;
    setBadge(channels[m.ch]);
  }
}

ta.addEventListener("input", () => {
  count.textContent = String(ta.value.length);
  send.disabled = ta.value.length === 0;
});
send.addEventListener("click", () => {
  const text = ta.value;
  if (!text) return;
  add({ id: current * 1_000_000 + 900_000 + sent++, ch: current, author: "me", at: Date.now(), body: text });
  setDraft("");
});
onLive(add);

title.textContent = `# ${channels[current].name}`;
setDraft("");
showList();
root.append(shell);
