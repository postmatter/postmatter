// Preact 11 with @preact/signals. Throwaway spike code
// (docs/spikes/web-framework.md).
import { gate } from "../../shared/bench.ts";
import { type Channel, type Msg, appended, boot, cached, fmtTime, load, onLive, remember } from "../../shared/data.ts";
import { render } from "preact";
import { signal } from "@preact/signals";

await gate;
const b = await boot();
const channels = signal<Channel[]>(b.channels);
const current = signal(b.current);
const messages = signal<Msg[]>(b.messages);
const draft = signal("");
const drafts = new Map<number, string>();
let sent = 0;

async function select(id: number) {
  if (id === current.value) return;
  drafts.set(current.value, draft.value);
  current.value = id;
  channels.value = channels.value.map((c) => (c.id === id && c.unread ? { ...c, unread: 0 } : c));
  draft.value = drafts.get(id) ?? "";
  const w = cached(id) ?? (await load(id));
  if (current.value === id) messages.value = w;
}

function add(m: Msg) {
  if (m.ch === current.value) {
    messages.value = appended(messages.value, m);
    remember(m.ch, messages.value);
  } else {
    const w = cached(m.ch);
    if (w) remember(m.ch, appended(w, m));
    channels.value = channels.value.map((c) => (c.id === m.ch ? { ...c, unread: c.unread + 1 } : c));
  }
}

function sendDraft() {
  const text = draft.value;
  if (!text) return;
  add({ id: current.value * 1_000_000 + 900_000 + sent++, ch: current.value, author: "me", at: Date.now(), body: text });
  draft.value = "";
}

onLive(add);

function Row({ m }: { m: Msg }) {
  return (
    <li class="msg" data-id={m.id}>
      <div class="meta"><span class="author">{m.author}</span><time>{fmtTime(m.at)}</time></div>
      <p class="body">{m.body}</p>
    </li>
  );
}

function Sidebar() {
  const cur = current.value;
  return (
    <nav id="channels">
      <ul>
        {channels.value.map((c) => (
          <li key={c.id}>
            <button class={c.id === cur ? "ch active" : "ch"} data-ch={c.id} onClick={() => void select(c.id)}>
              <span class="name"># {c.name}</span>
              {c.unread > 0 && <span class="badge">{c.unread}</span>}
            </button>
          </li>
        ))}
      </ul>
    </nav>
  );
}

function Messages() {
  return (
    <ul id="messages" data-ch={current.value}>
      {messages.value.map((m) => <Row key={m.id} m={m} />)}
    </ul>
  );
}

function Composer() {
  const d = draft.value;
  return (
    <div class="compose">
      <textarea id="composer" value={d} onInput={(e) => (draft.value = (e.currentTarget as HTMLTextAreaElement).value)} />
      <span id="count">{d.length}</span>
      <button id="send" type="button" disabled={d.length === 0} onClick={sendDraft}>Send</button>
    </div>
  );
}

function Title() {
  return <header><h1># {channels.value[current.value].name}</h1></header>;
}

function App() {
  return (
    <div class="shell">
      <Sidebar />
      <main>
        <Title />
        <Messages />
        <Composer />
      </main>
    </div>
  );
}

render(<App />, document.getElementById("app")!);
