// Scroll-position tests for a chat message list (docs/spikes/safari-scroll.md).
// Runs by itself on load and posts its results to /result, so any browser
// that can open a URL can run it (Safari through safaridriver, iOS Safari in
// the Simulator, the Playwright engines for comparison).
//
// Drift is how far the row at the middle of the viewport moved on screen
// because of an operation that should not move it: 0 is right. It is read
// synchronously after the operation and again two frames later.

const params = new URLSearchParams(location.search);
const CLIENT = params.get("client") ?? "unknown";
const REPS = Number(params.get("reps") ?? 3);
const stage = document.getElementById("stage");
const frames = (n = 2) => new Promise((r) => {
  const step = (k) => (k === 0 ? setTimeout(r, 0) : requestAnimationFrame(() => step(k - 1)));
  step(n);
});

const WORDS = "the deploy is done and review the merge before lunch please ok thanks ticket build release meeting".split(" ");
let nextOld = 0;
let nextNew = 0;
function row(id) {
  const li = document.createElement("li");
  li.className = "row";
  li.dataset.id = String(id);
  const who = document.createElement("span");
  who.className = "who";
  who.textContent = `user${Math.abs(id) % 17}`;
  // 2 to 60 words: one to four lines at this width.
  const n = 2 + ((Math.abs(id) * 7919) % 59);
  const words = [];
  for (let i = 0; i < n; i++) words.push(WORDS[(Math.abs(id) + i * 13) % WORDS.length]);
  li.append(who, document.createTextNode(words.join(" ")));
  return li;
}

// Strategies: how the list keeps the reader's place.
//   native     CSS scroll anchoring (overflow-anchor: auto), no script
//   js-height  overflow-anchor: none; after a prepend, scrollTop += growth
//   js-anchor  overflow-anchor: none; keep a visible row's offset, also
//              corrected from a ResizeObserver when rows change size
//   reverse    flex-direction: column-reverse; DOM order newest first
const STRATEGIES = ["native", "js-height", "js-anchor", "reverse"];

function build(strategy, n, cv) {
  stage.replaceChildren();
  const list = document.createElement("ul");
  list.className = "list" + (strategy === "native" ? "" : strategy === "reverse" ? " reverse" : " no-anchor") + (cv ? " cv" : "");
  nextOld = -1;
  nextNew = 1;
  const rows = [];
  for (let i = 0; i < n; i++) rows.push(row(nextNew++));
  if (strategy === "reverse") rows.reverse();
  list.append(...rows);
  stage.append(list);
  const state = { list, strategy, saved: null, ro: null };
  if (strategy === "js-anchor") {
    const save = () => (state.saved = anchorOf(list));
    list.addEventListener("scroll", save, { passive: true });
    state.ro = new ResizeObserver(() => restore(state));
    for (const r of list.children) state.ro.observe(r);
  }
  return state;
}

function middleRow(list) {
  const r = list.getBoundingClientRect();
  const el = document.elementFromPoint(r.left + 30, r.top + r.height / 2);
  return el?.closest(".row") ?? null;
}

function anchorOf(list) {
  const el = middleRow(list);
  return el ? { el, off: el.getBoundingClientRect().top - list.getBoundingClientRect().top } : null;
}

function restore(state) {
  const s = state.saved;
  if (!s || !s.el.isConnected) return;
  const now = s.el.getBoundingClientRect().top - state.list.getBoundingClientRect().top;
  if (now !== s.off) state.list.scrollTop += now - s.off;
}

const maxScroll = (list) => list.scrollHeight - list.clientHeight;
// Positions in "distance from the bottom" so reverse lists (where the bottom
// is scrollTop 0 and up is negative) and normal lists read the same.
function fromBottom(state) {
  const l = state.list;
  return state.strategy === "reverse" ? -l.scrollTop : maxScroll(l) - l.scrollTop;
}
function setFromBottom(state, px) {
  const l = state.list;
  l.scrollTop = state.strategy === "reverse" ? -px : maxScroll(l) - px;
  if (state.strategy === "js-anchor") state.saved = anchorOf(l);
}

function prepend(state, k) {
  const l = state.list;
  const rows = [];
  for (let i = 0; i < k; i++) rows.push(row(nextOld--));
  if (state.strategy === "reverse") { l.append(...rows); return; }
  rows.reverse();
  if (state.strategy === "js-height") {
    const h = l.scrollHeight, t = l.scrollTop;
    l.prepend(...rows);
    l.scrollTop = t + (l.scrollHeight - h);
  } else if (state.strategy === "js-anchor") {
    state.saved ??= anchorOf(l);
    l.prepend(...rows);
    for (const r of rows) state.ro.observe(r);
    restore(state);
  } else {
    l.prepend(...rows);
  }
}

function appendNew(state) {
  const l = state.list;
  const r = row(nextNew++);
  if (state.strategy === "reverse") { l.prepend(r); return; }
  const atBottom = maxScroll(l) - l.scrollTop < 2;
  l.append(r);
  state.ro?.observe(r);
  if (atBottom) l.scrollTop = l.scrollHeight;
}

function growAbove(state) {
  const anchor = middleRow(state.list);
  // A row ten rows above the anchor, in visual order.
  let el = anchor;
  for (let i = 0; i < 10 && el; i++) el = state.strategy === "reverse" ? el.nextElementSibling : el.previousElementSibling;
  const g = document.createElement("div");
  g.className = "grow";
  g.style.height = "150px";
  (el ?? anchor).append(g);
}

async function measure(state, op) {
  const l = state.list;
  const a = middleRow(l);
  const top0 = a.getBoundingClientRect().top;
  op();
  const sync = a.getBoundingClientRect().top - top0;
  await frames(2);
  const frame = a.getBoundingClientRect().top - top0;
  return { drift_sync: round(sync), drift_frame: round(frame) };
}
const round = (x) => Math.round(x * 10) / 10;

async function scenario(strategy, name, cv = false) {
  const state = build(strategy, cv ? 1000 : 200, cv);
  await frames(2);
  const out = { strategy, scenario: name, cv };
  if (name === "prepend-mid") {
    setFromBottom(state, maxScroll(state.list) / 2);
    await frames(2);
    Object.assign(out, await measure(state, () => prepend(state, 50)));
  } else if (name === "prepend-top") {
    setFromBottom(state, maxScroll(state.list));
    await frames(2);
    Object.assign(out, await measure(state, () => prepend(state, 50)));
  } else if (name === "new-at-bottom") {
    setFromBottom(state, 0);
    await frames(2);
    for (let i = 0; i < 5; i++) { appendNew(state); await frames(1); }
    await frames(2);
    out.gap_px = round(fromBottom(state));
  } else if (name === "new-scrolled-up") {
    setFromBottom(state, maxScroll(state.list) / 2);
    await frames(2);
    Object.assign(out, await measure(state, () => appendNew(state)));
  } else if (name === "grow-above") {
    setFromBottom(state, maxScroll(state.list) / 2);
    await frames(2);
    Object.assign(out, await measure(state, () => growAbove(state)));
  } else if (name === "scroll-up") {
    // Scroll up from the bottom in 300 px steps; each step should move the
    // middle row down by exactly 300 px. Error is the sum of deviations.
    setFromBottom(state, 0);
    await frames(3);
    let err = 0, worst = 0;
    for (let i = 0; i < 25; i++) {
      const a = middleRow(state.list);
      const t0 = a.getBoundingClientRect().top;
      const fb = fromBottom(state);
      setFromBottom(state, fb + 300);
      await frames(2);
      const moved = fromBottom(state) - fb;
      const e = Math.abs(a.getBoundingClientRect().top - t0 - moved) + Math.abs(moved - 300);
      err += e;
      worst = Math.max(worst, e);
    }
    out.error_sum_px = round(err);
    out.error_max_px = round(worst);
  }
  return out;
}

async function renderCost(cv) {
  stage.replaceChildren();
  const list = document.createElement("ul");
  list.className = "list" + (cv ? " cv" : "");
  const rows = [];
  for (let i = 1; i <= 2000; i++) rows.push(row(i));
  await frames(2);
  const t0 = performance.now();
  list.append(...rows);
  stage.append(list);
  list.scrollTop = list.scrollHeight;
  void list.scrollTop;
  const sync = performance.now() - t0;
  await frames(1);
  const t1 = performance.now();
  // Append one more row at the bottom: the live-message case on a long list.
  list.append(row(2001));
  list.scrollTop = list.scrollHeight;
  await frames(1);
  return { scenario: "render-2000", cv, layout_ms: round(sync), first_frame_ms: round(t1 - t0), append_one_ms: round(performance.now() - t1) };
}

async function main() {
  const results = [];
  const supports = {
    overflow_anchor: CSS.supports("overflow-anchor", "auto"),
    content_visibility: CSS.supports("content-visibility", "auto"),
    contain_intrinsic_size_auto: CSS.supports("contain-intrinsic-size", "auto 44px"),
  };
  const status = document.getElementById("status");
  for (let rep = 0; rep < REPS; rep++) {
    for (const s of STRATEGIES) {
      for (const name of ["prepend-mid", "prepend-top", "new-at-bottom", "new-scrolled-up", "grow-above"]) {
        status.textContent = `rep ${rep} ${s} ${name}`;
        results.push({ rep, ...(await scenario(s, name)) });
      }
      for (const cv of [false, true]) results.push({ rep, ...(await scenario(s, "scroll-up", cv)) });
    }
    for (const cv of [false, true]) results.push({ rep, strategy: "native", ...(await renderCost(cv)) });
  }
  const body = JSON.stringify({ client: CLIENT, ua: navigator.userAgent, supports, results,
    viewport: [innerWidth, innerHeight], dpr: devicePixelRatio });
  await fetch(`/result?client=${encodeURIComponent(CLIENT)}`, { method: "POST", body, headers: { "content-type": "application/json" } });
  status.textContent = "done";
  window.__done = true;
}

main().catch(async (e) => {
  document.getElementById("status").textContent = `error: ${e}`;
  await fetch(`/result?client=${encodeURIComponent(CLIENT)}`, { method: "POST", body: JSON.stringify({ client: CLIENT, ua: navigator.userAgent, error: String(e) }) });
  window.__done = true;
});
