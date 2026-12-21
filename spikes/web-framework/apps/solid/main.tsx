// Solid 2. Templates are cloned from HTML strings, so under Trusted Types the
// app must hand Solid a policy (setTrustedTypesPolicy); the page's CSP decides
// whether creating one is allowed. Throwaway spike code
// (docs/spikes/web-framework.md).
import { gate } from "../../shared/bench.ts";
import { type Msg, appended, boot, cached, fmtTime, load, onLive, remember } from "../../shared/data.ts";
import { render, setTrustedTypesPolicy } from "@solidjs/web";
import { For, Show, createSignal } from "solid-js";

const tt = (window as unknown as { trustedTypes?: { createPolicy: (n: string, p: object) => { createHTML: (s: string) => unknown } } }).trustedTypes;
if (tt) {
  try {
    setTrustedTypesPolicy(tt.createPolicy("solid-templates", { createHTML: (s: string) => s }) as never);
  } catch (e) {
    console.warn("no Trusted Types policy for Solid:", String(e));
  }
}

await gate;
const b = await boot();
const channels = b.channels.map((c) => {
  const [unread, setUnread] = createSignal(c.unread);
  return { id: c.id, name: c.name, unread, setUnread };
});
const [current, setCurrent] = createSignal(b.current);
const [messages, setMessages] = createSignal<Msg[]>(b.messages);
const [draft, setDraft] = createSignal("");
const drafts = new Map<number, string>();
let sent = 0;

// Solid 2 applies setter values when the batch flushes: reading current()
// right after setCurrent() still returns the old value. The latest selection
// is therefore kept in a plain variable for the stale-load check.
let selected = b.current;

async function select(id: number) {
  if (id === selected) return;
  drafts.set(selected, draft());
  selected = id;
  setCurrent(id);
  channels[id].setUnread(0);
  setDraft(drafts.get(id) ?? "");
  const w = cached(id) ?? (await load(id));
  if (selected === id) setMessages(w);
}

function add(m: Msg) {
  if (m.ch === selected) {
    // Not messages(): two messages in one batch would both see the old value.
    const w = appended(cached(m.ch) ?? messages(), m);
    setMessages(w);
    remember(m.ch, w);
  } else {
    const w = cached(m.ch);
    if (w) remember(m.ch, appended(w, m));
    channels[m.ch].setUnread((u) => u + 1);
  }
}

function sendDraft() {
  const text = draft();
  if (!text) return;
  add({ id: selected * 1_000_000 + 900_000 + sent++, ch: selected, author: "me", at: Date.now(), body: text });
  setDraft("");
}

onLive(add);

function App() {
  return (
    <div class="shell">
      <nav id="channels">
        <ul>
          <For each={channels}>
            {(c) => (
              <li>
                <button class={c.id === current() ? "ch active" : "ch"} data-ch={c.id} onClick={() => void select(c.id)}>
                  <span class="name"># {c.name}</span>
                  <Show when={c.unread() > 0}><span class="badge">{c.unread()}</span></Show>
                </button>
              </li>
            )}
          </For>
        </ul>
      </nav>
      <main>
        <header><h1># {channels[current()].name}</h1></header>
        <ul id="messages" data-ch={current()}>
          <For each={messages()}>
            {(m) => (
              <li class="msg" data-id={m.id}>
                <div class="meta"><span class="author">{m.author}</span><time>{fmtTime(m.at)}</time></div>
                <p class="body">{m.body}</p>
              </li>
            )}
          </For>
        </ul>
        <div class="compose">
          <textarea id="composer" value={draft()} onInput={(e) => setDraft(e.currentTarget.value)} />
          <span id="count">{draft().length}</span>
          <button id="send" type="button" disabled={draft().length === 0} onClick={sendDraft}>Send</button>
        </div>
      </main>
    </div>
  );
}

render(() => <App />, document.getElementById("app")!);
