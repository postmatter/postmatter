<script lang="ts">
  import { type Boot, type Msg, appended, cached, fmtTime, load, onLive, remember } from "../../shared/data.ts";

  let { boot }: { boot: Boot } = $props();
  // The initial values are wanted here: boot data seeds the state once.
  // svelte-ignore state_referenced_locally
  const channels = $state(boot.channels.map((c) => ({ ...c })));
  // svelte-ignore state_referenced_locally
  let current = $state(boot.current);
  // svelte-ignore state_referenced_locally
  let messages = $state.raw<Msg[]>(boot.messages);
  let draft = $state("");
  const drafts = new Map<number, string>();
  let sent = 0;

  async function select(id: number) {
    if (id === current) return;
    drafts.set(current, draft);
    current = id;
    channels[id].unread = 0;
    draft = drafts.get(id) ?? "";
    const w = cached(id) ?? (await load(id));
    if (current === id) messages = w;
  }

  function add(m: Msg) {
    if (m.ch === current) {
      messages = appended(messages, m);
      remember(m.ch, messages);
    } else {
      const w = cached(m.ch);
      if (w) remember(m.ch, appended(w, m));
      channels[m.ch].unread += 1;
    }
  }

  function sendDraft() {
    if (!draft) return;
    add({ id: current * 1_000_000 + 900_000 + sent++, ch: current, author: "me", at: Date.now(), body: draft });
    draft = "";
  }

  onLive(add);
</script>

<div class="shell">
  <nav id="channels">
    <ul>
      {#each channels as c (c.id)}
        <li>
          <button class={c.id === current ? "ch active" : "ch"} data-ch={c.id} onclick={() => void select(c.id)}>
            <span class="name"># {c.name}</span>
            {#if c.unread > 0}<span class="badge">{c.unread}</span>{/if}
          </button>
        </li>
      {/each}
    </ul>
  </nav>
  <main>
    <header><h1># {channels[current].name}</h1></header>
    <ul id="messages" data-ch={current}>
      {#each messages as m (m.id)}
        <li class="msg" data-id={m.id}>
          <div class="meta"><span class="author">{m.author}</span><time>{fmtTime(m.at)}</time></div>
          <p class="body">{m.body}</p>
        </li>
      {/each}
    </ul>
    <div class="compose">
      <textarea id="composer" bind:value={draft}></textarea>
      <span id="count">{draft.length}</span>
      <button id="send" type="button" disabled={draft.length === 0} onclick={sendDraft}>Send</button>
    </div>
  </main>
</div>
