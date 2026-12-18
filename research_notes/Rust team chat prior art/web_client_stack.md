# Web client stack for the MVP chat web client (state as of 2026-12-18)

Evidence tags used on every finding:
- **[R]** = page/data opened and read in this session (includes npm/crates.io registry JSON, bundlephobia API, and the raw krausest results file, which I downloaded and summarised myself)
- **[S]** = search-result snippet only, page not opened
- **[PK]** = prior knowledge, not re-verified in this session (URL given is where I expect the claim to live; treat as unverified)

Version facts marked "[R] npm registry" / "[R] crates.io" come from `https://registry.npmjs.org/<package>` (`dist-tags.latest`) and `https://crates.io/api/v1/crates/<crate>` queried 2026-12-18.

Sections 1-10 answer the original key questions. Sections 11-13 answer the coordinator's scope addition (shared Rust core in the browser; Slint; web security posture). The final section is a cross-cutting summary.

---

## 1. UI framework comparison (Solid, Svelte 5, Preact, React 19, Vue/Vapor, Qwik, Lit, vanilla, Rust-WASM)

### Takeaway
On measured update speed, memory and shipped bytes, the fine-grained JS frameworks (Solid, Svelte 5, Vue Vapor) sit within ~10-25% of hand-written vanilla JS and are 4-10x smaller than React or any Rust-WASM UI framework; Rust-WASM UI frameworks (Leptos/Dioxus/Yew) ship 49-115 KB brotli for a trivial table app and so consume a third to three quarters of the 150 KB budget before any product code. The main open risk in the "fastest" camp is churn: Solid 2.0 went stable only on 2026-11-17 (ecosystem and AI-agent training data still mostly 1.x), and Vue Vapor is still RC; Svelte 5 and Preact 11 are the stable, small, low-churn options.

### Cited Findings

**Current versions (registries, queried 2026-12-18)**
- solid-js `latest` = 2.0.5 (2026-12-06); `v1-latest` = 1.9.21; `next` = 2.0.0-rc.23 — [R] [npm registry](https://registry.npmjs.org/solid-js)
- svelte 5.61.1 (2026-12-15) — [R] [npm registry](https://registry.npmjs.org/svelte)
- preact 11.3.0 (2026-12-05); @preact/signals 2.12.0 — [R] [npm registry](https://registry.npmjs.org/preact), [signals](https://registry.npmjs.org/@preact%2fsignals)
- react / react-dom 19.3.1 (2026-10-14) — [R] [npm registry](https://registry.npmjs.org/react)
- vue `latest` = 3.5.48 (2026-12-18); `rc` = 3.6.0-rc.20. Vapor mode therefore has NOT shipped in a stable Vue release — [R] [npm registry](https://registry.npmjs.org/vue). Consistent with snippets reporting 3.6 still in RC in Sep-Oct 2026 and Vapor "feature-complete" but not guaranteed until 3.6.0 — [S] [newreleases.io vue 3.6.0-rc.1](https://newreleases.io/project/github/vuejs/core/release/v3.6.0-rc.1), [Vuetify vapor guide](https://0.vuetifyjs.com/guide/integration/vapor). Some blog posts claim Vapor is "stable"; the registry contradicts them — [S] [dev.to](https://dev.to/grimicorn/vue-36-vapor-mode-opt-out-of-the-virtual-dom-50en)
- Qwik: `@builder.io/qwik` 1.20.5; Qwik 2 (`@qwik.dev/core`) is still 2.0.0-rc.6 — [R] [npm registry](https://registry.npmjs.org/@qwik.dev%2fcore)
- lit 3.3.3 (2026-05-14) — [R] [npm registry](https://registry.npmjs.org/lit)
- Leptos 0.8.23 (2026-12-04), Dioxus 0.7.10 (2026-11-27), Yew 0.23.0 (2026-03-10) — all still pre-1.0 — [R] [crates.io leptos](https://crates.io/api/v1/crates/leptos), [dioxus](https://crates.io/api/v1/crates/dioxus), [yew](https://crates.io/api/v1/crates/yew)

**Solid 2.0 status**
- `solid-js@2.0.0` was released by ryansolid on 17 Nov (2026); headline: async inside the reactive graph (computations may return Promises/async iterators, optimistic state that rolls back), dev-build diagnostics with stable error codes/source locations/suggested fixes explicitly pitched as "built for agent-written code", "primitives, not one stack". Removed APIs: `createResource`, `batch`, `startTransition`, `on`, `produce`, `createComputed`, `createMutable`. 23 RCs over 14 weeks after API freeze; 971 PRs merged, 753 issues closed. Solid 1.x remains on the `1.x` branch / `solid-js@v1-latest` — [R] [solid-js@2.0.0 release](https://github.com/solidjs/solid/releases/tag/solid-js@2.0.0)
- GitHub's "Latest" badge on the releases page is on solid-js@1.9.21 (12 Dec) while 2.0.5 is 6 Dec, i.e. 1.x is still actively patched in parallel. 2.0.x notes: stores now use one signal per touched key; "an app with stores ships about 0.65 to 1.3 KB less brotli, and an app without stores ships no store code at all"; a store read between a setter and its flush now returns the old value until `flush()` (behaviour change) — [R] [solid releases](https://github.com/solidjs/solid/releases)
- Ecosystem on Solid 2: `@solidjs/router` 2.0.1 (2026-11-20); `@solidjs/start` 2.2.5 (2026-12-08); BUT `@solidjs/testing-library` `latest` is still 0.8.10 from 2024-09-25 with `next` = 1.0.0-rc.2 (the Solid-2 testing library appears to be still RC) — [R] [router](https://registry.npmjs.org/@solidjs%2frouter), [start](https://registry.npmjs.org/@solidjs%2fstart), [testing-library](https://registry.npmjs.org/@solidjs%2ftesting-library)
- virtua's README lists `solid-js >= 2.0` as its Solid requirement — [R] [virtua README](https://raw.githubusercontent.com/inokawa/virtua/main/README.md)
- Conflict: one blog claims SolidStart was "retired with no migration path"; InfoQ reports SolidStart v2 stable, and npm shows `@solidjs/start` 2.2.5 published 2026-12-08, so the "retired" claim looks wrong — [S] [InfoQ](https://www.infoq.com/news/2026/09/solid-start-v2/), [S] [byteiota](https://byteiota.com/?p=27361), [R] [npm registry](https://registry.npmjs.org/@solidjs%2fstart). (SolidStart is not needed for an embedded SPA anyway.)

**krausest js-framework-benchmark — current data**
Source: raw `webdriver-ts-results/src/results.ts` on master, last commit 2026-12-14 ("incremental run"), 222 framework entries — [R] [results.ts](https://raw.githubusercontent.com/krausest/js-framework-benchmark/master/webdriver-ts-results/src/results.ts), [interactive table](https://krausest.github.io/js-framework-benchmark/current.html) (the HTML table is JS-rendered and could not be read by the fetch tool).

IMPORTANT caveat: the "slowdown" column below is **my own unweighted geometric mean** of (median total ms / fastest keyed implementation) across the 9 CPU benchmarks (create 1k, replace 1k, partial update, select, swap, remove, create 10k, append 1k, clear). The official table uses a *weighted* geometric mean, so absolute values will differ slightly from the site; ordering is what matters. Chrome version of the run was not extracted. Keyed implementations only.

| Implementation (version in benchmark) | Slowdown (unweighted geomean) | Memory after 1k rows (MB) | Memory after 5 create/clear cycles (MB) | Brotli size (KB) | First paint (ms) | Create 1k rows (ms) |
|---|---|---|---|---|---|---|
| vanillajs-lite | 1.03 | 1.69 | 0.67 | 1.4 | 45.1 | 19.9 |
| vanillajs | 1.04 | 1.86 | 0.65 | 2.5 | 58.7 | 19.9 |
| vanillajs web components (wc) | 1.10 | 1.98 | 0.66 | 2.5 | 53.2 | 21.5 |
| wasm-bindgen 0.2.84 (raw Rust, no framework) | 1.10 | 1.75 | 0.70 | 14.5 | 73.8 | 21.8 |
| vue-vapor 3.6.0-rc.5 | 1.13 | 3.09 | 1.07 | 18.7 | 85.1 | 21.4 |
| inferno 10.0.0 | 1.14 | 2.57 | 0.83 | 9.3 | 67.7 | 21.0 |
| ripple 0.3.112 | 1.16 | 2.38 | 0.86 | 9.6 | 61.1 | 20.6 |
| **solid 1.9.3** | 1.17 | 2.67 | 0.77 | **4.5** | 47.5 | 21.1 |
| **solid-next 2.0.0-rc.18** | 1.18 | 2.87 | 1.11 | **20.3** | 86.6 | 21.2 |
| solid-store 1.9.3 | 1.24 | 2.91 | 0.88 | 5.5 | 58.9 | 22.0 |
| solid-store-next 2.0.0-rc.18 | 1.25 | 3.05 | 1.29 | 20.2 | 93.2 | 21.7 |
| **svelte 5.42.1 (runes)** | 1.25 | 2.86 | 0.99 | 9.7 | 61.8 | 21.7 |
| lit-html 3.2.0 | 1.31 | 2.57 | 0.78 | 4.5 | 57.3 | 22.1 |
| leptos 0.7.0 | 1.32 | 2.63 | 0.99 | 48.8 | 232.6 | 24.8 |
| vue 3.5.39 (VDOM) | 1.32 | 3.91 | 1.21 | 23.3 | 94.8 | 23.7 |
| dioxus 0.7.2 | 1.34 | 2.08 | 1.98 | 114.9 | 535.5 | 23.4 |
| preact-classes 11.0.0 | 1.34 | 3.47 | 0.80 | 6.2 | 53.1 | 25.2 |
| lit 3.2.0 | 1.36 | 2.76 | 0.89 | 7.3 | 58.6 | 23.1 |
| sycamore 0.9.0-beta.2 | 1.37 | 2.09 | 0.81 | 47.2 | 219.3 | 24.5 |
| preact-signals 11.0.0 + 2.3.1 | 1.42 | 4.81 | 8.88 | 8.3 | 52.0 | 26.3 |
| yew 0.23.0 | 1.57 | 2.26 | 1.05 | 56.8 | 259.8 | 30.8 |
| angular (control flow) 22.2.2 | 1.59 | 4.54 | 2.21 | 44.7 | 159.4 | 33.4 |
| preact-hooks 11.0.0 | 1.85 | 3.26 | 0.81 | 5.9 | 60.3 | 25.1 |
| react-hooks 19.2.0 | 1.89 | 4.39 | 1.95 | 51.4 | 228.9 | 24.6 |
| react-compiler-hooks 19.0.0 | 1.98 | 4.52 | 1.93 | 50.0 | 219.3 | 24.9 |
| qwik 1.20.2 | 3.17 | 9.90 | 9.26 | 30.5 | 104.0 | 76.0 |

All rows — [R] computed from [results.ts](https://raw.githubusercontent.com/krausest/js-framework-benchmark/master/webdriver-ts-results/src/results.ts).

Notable observations from that table (all [R], same source):
- Solid 1.9.3 ships 4.5 KB brotli for the benchmark app; the Solid **2.0.0-rc.18** entry ships **20.3 KB brotli** (4.5x larger) with ~same speed and ~40% more retained memory after clear. Whether this reflects final 2.0.x or a non-tree-shaken/RC build is unverified; 2.0.x release notes claim later size reductions for stores. This must be measured before committing to Solid 2.
- The React Compiler entry (19.0.0) is not faster than plain React hooks (1.98 vs 1.89) in this benchmark; React's cost here is the ~50 KB brotli runtime and ~2x memory.
- Rust-WASM UI frameworks: Leptos 48.8 KB, Sycamore 47.2 KB, Yew 56.8 KB, Dioxus 114.9 KB brotli for this trivial app, with first paint 220-535 ms vs 45-62 ms for vanilla/Solid 1/Svelte. Raw wasm-bindgen without a framework is 14.5 KB and near-vanilla speed.
- preact-signals shows a large retained-memory figure (8.88 MB after create/clear cycles vs ~0.8 MB for preact classes/hooks) in this dataset — cause unverified.
- Qwik 1.x is the slowest mainstream option for client-side update workloads (3.17x).

**Whole-package size (bundlephobia API, min / min+gzip; NOT tree-shaken, so upper bounds)** — queried 2026-12-18
- preact 11.3.0: 12.2 KB / 5.0 KB gzip; @preact/signals 2.12.0: 11.7 KB / 4.3 KB gzip — [R] [bundlephobia preact](https://bundlephobia.com/package/preact), [signals](https://bundlephobia.com/package/@preact/signals)
- solid-js 1.9.21 (core entry only, excludes `solid-js/web`): 22.9 KB / 8.6 KB gzip — [R] [bundlephobia solid-js](https://bundlephobia.com/package/solid-js@1.9.21)
- svelte 5.61.1 (main entry, whole runtime, heavily tree-shaken in real builds): 30.4 KB / 11.9 KB gzip — [R] [bundlephobia svelte](https://bundlephobia.com/package/svelte)
- A TodoMVC size comparison (Ryan Carniato; pre-Svelte-5/Solid-2, stale) measured vendor brotli: Preact 4.39 KB, Solid 3.86 KB, Svelte 1.85 KB, Vue 16.89 KB, React 36.22 KB — [S] [dev.to this-is-learning](https://dev.to/this-is-learning/javascript-framework-todomvc-size-comparison-504f)

**AI coding agents**
- Solid 2.0's release notes explicitly position dev-mode diagnostics (stable error code + source location + suggested fix; detection of waterfalls, runaway effects, fan-out) as support for agent-written code — [R] [solid-js@2.0.0 release](https://github.com/solidjs/solid/releases/tag/solid-js@2.0.0). Vendor claim, not an independent evaluation.

### Inferences
- For "smallest and fastest possible chat UI", the realistic shortlist is **Svelte 5**, **Solid (1.9 or 2.0)** and **Preact 11 + signals**. All three leave >130 KB of the 150 KB budget for product code. React 19 would consume ~50 KB brotli (one third of the budget) and about 2x the memory for no update-speed benefit; Vue 3.5 ~23 KB; Vue Vapor is fast but not stable.
- Solid presents a version dilemma in Dec 2026: 1.9.x is the proven tiny/fast one but is now the legacy line; 2.0 is one month old, has a possibly much larger runtime (20 KB in the RC benchmark entry — unverified for 2.0.5), an RC-only testing library, and removed several 1.x APIs that every LLM trained before late 2026 will emit by default. Its error-code diagnostics partially mitigate that, but expect agent output to mix 1.x and 2.x idioms.
- Svelte 5 has been stable since Oct 2024, is within ~7% of Solid in the benchmark, and ships ~10 KB brotli for the benchmark app. It is the lowest-churn choice in the fine-grained camp. Known agent failure mode: emitting Svelte 4 syntax — caught by compiler/lint.
- Preact 11 + signals is the "React-shaped" option: agents write JSX/hooks fluently, runtime ~5-8 KB, signals bypass VDOM diffing on hot paths. Slower than Solid/Svelte in the benchmark (1.4-1.85x vs ~1.2x), unlikely to be user-visible at chat update rates. It is also the framework with the cleanest fit to strict Trusted Types (see section 13).
- Rust-WASM UI frameworks fail the stated budgets on bytes and startup, are pre-1.0, and have weaker browser test tooling and component ecosystems. A Rust *core* (not UI) in WASM is a separate question — section 11.
- Vanilla/web components are the absolute floor (1.4-2.5 KB) but push state management, keyed reconciliation and accessibility onto the one developer; Lit (4.5-7.3 KB) is a middle ground.
- Qwik is a poor fit (no SSR here; slowest client-side updates).

### Gaps
- Official *weighted* geometric means and the Chrome version for the 2026-12 krausest run were not extracted; my numbers are an unweighted recomputation.
- No measurement of solid-js 2.0.5 production bundle size was found; the 20.3 KB figure is from the rc.18 benchmark entry only.
- No credible independent evidence comparing AI-agent code quality across these frameworks was found; statements about agent behaviour are inference.
- Svelte benchmark entry is 5.42.1 and Solid-next is rc.18; neither is the current release.
- TypeScript ergonomics were not researched from sources. `typescript` `latest` is 7.1.2 ([R] [npm registry](https://registry.npmjs.org/typescript)); framework tooling compatibility with TS 7 was not checked.

---

## 2. What fast, well-regarded clients do (Linear, Discord, Slack, Zulip, Element, Campfire, Superhuman, Figma, Notion, Stoat, Mattermost)

### Takeaway
The recurring recipe for "instant" is architectural, not framework-specific: keep a local replica (in-memory object graph, persisted to IndexedDB/SQLite), render from it first, apply writes optimistically and sync deltas over one socket; lazily load everything not needed for the first screen; and race cache vs network rather than trusting either. Stoat (ex-Revolt) is the one chat product that has moved its official web client to Solid.js.

### Cited Findings
- **Notion (WASM SQLite, July 2024 — pre-2025, possibly stale in details):** SQLite caching made page navigation ~20% faster in all modern browsers; larger on slow connections (Australia 28%, China 31%, India 33%). Architecture: one dedicated Web Worker per tab hosting SQLite on OPFS; a SharedWorker routes all queries to a single "active tab" worker; each tab holds an infinitely-open Web Lock so the SharedWorker detects tab close and elects a new active tab. They chose the OPFS SyncAccessHandle Pool VFS because it needs no cross-origin isolation. The earlier `opfs` VFS variant produced corruption (wrong data, duplicate row IDs) from concurrent multi-tab writes. The WASM library is "a few hundred kilobytes" and its download slowed initial page load; fix was to load it asynchronously, so the **initial page is seldom served from SQLite**. p95 got worse on slow-disk devices until they **raced SQLite against the API** — [R] [Notion blog](https://www.notion.com/blog/how-we-sped-up-notion-in-the-browser-with-wasm-sqlite)
- Roy Hashimoto (wa-sqlite author) noted each Notion query takes two message hops to the SQLite worker — [S] [sqlite.org forum](https://sqlite.org/forum/info/6ddbe25685e1a6b434b9f4cf5efe62bf80db0067101fd302ec2477895520589e?t=c)
- **Slack ("Rebuilding Slack on the desktop", 2019 — stale but foundational):** React with Redux (+redux-thunk) as the data model; the old client eagerly downloaded all user-relevant data at session start; new rule is that all data access must assume a **lazily loaded, incomplete data model**; one Redux store per workspace holding data, connectivity state and its WebSocket; incremental migration behind explicit interop bridges. No load-time numbers in the post — [R] [slack.engineering](https://slack.engineering/rebuilding-slack-on-the-desktop/)
- Slack's follow-up describes Service Worker asset + boot-data caching to speed warm boots — [PK] [Service Workers at Slack](https://slack.engineering/service-workers-at-slack-our-quest-for-faster-boot-times/) (2019; not opened)
- **Linear (third-party analyses, not first-party):** local replica in IndexedDB; on boot loaded into an in-memory MobX object pool; first load uses a full bootstrap endpoint streaming newline-delimited JSON with heavy data (comments, history) deferred; returning users do a delta sync only; writes apply locally first, are queued as transactions, then synced — [S] [reverse-linear-sync-engine](https://github.com/wzhudev/reverse-linear-sync-engine), [S] [architecture map](https://ggprompts.github.io/htmlstyleguides/architecture/linear/index.html), [S] [fujimon.com via HN reader](https://hn.jakechampion.name/reader/https://www.fujimon.com/blog/linear-sync-engine). A "performance.dev/what-makes-linear-feel-instant" page returned HTTP 404 when fetched.
- **Stoat (formerly Revolt):** "Stoat For Web" is the official web client, built with Solid.js as a PWA; it replaced the legacy client (Revite) as the default on 2025-10-01; latest release found v0.15.2 (18 Aug 2026) — [S] [Stoat wiki](https://wiki.rvlt.gg/index.php/For_Web), [S] [stoatchat/for-web releases](https://github.com/stoatchat/for-web/releases), [S] [stoatchat org](https://github.com/stoatchat/)
- **Element:** FOSDEM 2026 talk "Lighter, faster, simpler: An Element Web for the future" describes moving Element Web from matrix-js-sdk to matrix-rust-sdk compiled to WASM; "Aurora" is a proof-of-concept running Element Web's React components on the Rust SDK; sliding sync is credited for Element X's "instant launch"; migration incomplete, no ship date found — [S] [FOSDEM 2026 talk page](https://fosdem.org/2026/schedule/event/an-element-web-client-for-the-future), [S] [slides](https://fosdem.org/2026/events/attachments/DZJVTS-an-element-web-client-for-the-future/slides/267347/fosdem_20_qomzgfn.pdf), [S] [Matrix Conf 2025 Aurora talk](https://cfp.2025.matrix.org/matrix-conf-2025/talk/DAA8PD)
- **Campfire (37signals ONCE):** single-tenant Rails monolith; real-time via Turbo Streams over Action Cable plus Stimulus; vanilla CSS, no frameworks or preprocessors — [S] [openapps.pro summary](https://openapps.pro/apps/campfire), [S] [dev.37signals.com](https://dev.37signals.com/)
- **Discord:** current desktop/web is React, mobile React Native; published performance posts concern mobile. No first-party write-up of the web message list found — [S] [Discord blog](https://discord.com/blog/supercharging-discord-mobile-our-journey-to-a-faster-app). In Nov 2026 Discord's CTO said the client is moving to Rust (see section 11).
- **Mattermost webapp:** React + Redux — [PK] [mattermost webapp](https://github.com/mattermost/mattermost/tree/master/webapp)
- **Zulip web:** TypeScript/jQuery/Handlebars client, no SPA framework; renders a bounded window of the message list — [PK] [Zulip docs](https://zulip.readthedocs.io/en/latest/overview/architecture-overview.html)
- **Superhuman:** "100 ms rule" — every interaction under 100 ms, ideally <50 ms — [PK] [Superhuman blog](https://blog.superhuman.com/superhuman-is-built-for-speed/)
- **Figma:** C++ compiled to WASM rendering to WebGL/WebGPU; not transferable to a DOM chat UI — [PK] [Figma blog](https://www.figma.com/blog/webassembly-cut-figmas-load-time-by-3x/)

### Inferences
- Techniques directly transferable to the MVP: (1) in-memory normalised store as the rendering source of truth; (2) persist it incrementally and hydrate from it before the network answers; (3) delta sync on reconnect keyed by a server sequence/cursor; (4) optimistic writes with a client-side transaction queue; (5) lazy/incomplete data model from day one; (6) race cache against network so slow disks never make it worse.
- Notion's experience is a caution against anything WASM on the *first-render* path: even Notion does not use WASM SQLite for the initial page.
- No fast, well-regarded chat client uses a Rust-WASM UI framework on the web; Element's plan (and 1Password's, section 11) is Rust for the SDK/sync core with a JS UI on top.
- Campfire shows server-rendered fragments are viable for a small team, but the model (round trip per interaction, no local cache) conflicts with the <=100 ms cached-switch goal and with native clients needing a JSON API.

### Gaps
- Linear details are second-hand; first-party talks/posts were not opened.
- No primary-source numbers for Slack boot times, Discord web, Zulip web, Superhuman or Mattermost.
- FOSDEM Element talk content is from snippets (page redirected to archive.fosdem.org; not re-fetched).
- No write-up of Stoat's rewrite rationale or measured gains was found.

---

## 3. Local cache on the web (IndexedDB, SQLite-WASM/OPFS, snapshots, eviction, Service Worker)

### Takeaway
For fastest warm start at this scale, the evidence favours an in-memory store hydrated from IndexedDB (via a ~1.5 KB wrapper such as `idb`), not SQLite-WASM: SQLite adds a few hundred KB of WASM, must run in a worker, needs single-tab coordination, and even Notion does not use it for first paint. A Service Worker app shell makes the static-asset part of the warm load network-independent.

### Cited Findings
- `idb` 8.0.4: 3.65 KB min / **1.49 KB gzip**; `dexie` 4.4.7: 97.9 KB min / **31.1 KB gzip** — [R] [bundlephobia idb](https://bundlephobia.com/package/idb), [dexie](https://bundlephobia.com/package/dexie)
- web.dev IndexedDB guidance (qualitative): structured clone happens on the main thread and blocks proportionally to object size; do not store the whole state tree as one record — split into individual records and write only what changed; keep app state in memory too so the UI works if storage fails; writes can fail (private browsing, low disk); render from storage first then revalidate; version schema upgrades via `onupgradeneeded` — [R] [web.dev IndexedDB best practices](https://web.dev/articles/indexeddb-best-practices-app-state)
- SQLite WASM persistence options (official docs):
  - `kvvfs` on localStorage/sessionStorage: ~5 MB limit, writes fail when full.
  - `opfs` VFS: Worker only; requires COOP/COEP headers + SharedArrayBuffer; exclusive file locks; not supported in Safari < 17; ~8-10 concurrent workers workable in 2026-03 testing with short transactions.
  - `opfs-wl` (Web Locks based, added in 3.53.0): Worker only, COOP/COEP, needs `Atomics.waitAsync()`.
  - `opfs-sahpool` (added 3.43): Worker only, **no COOP/COEP needed**, fastest OPFS option, but single connection — no multi-tab access out of the box; async install fails if another tab holds it; since 3.54 it wipes storage if initialisation fails unless `preserveOnInitFailure` is set.
  - OPFS baseline: Chromium since ~mid-2022, Firefox 111+, Safari 16.4+. Incognito/guest modes may have low quota or no persistence.
  — [R] [sqlite.org/wasm persistence](https://sqlite.org/wasm/doc/trunk/persistence.md)
- `@sqlite.org/sqlite-wasm` latest 3.55.0-build1 (2026-12-09), unpacked 2.47 MB; `wa-sqlite` npm latest is 1.0.0 from 2024-01-05 (npm package stale) — [R] [npm sqlite-wasm](https://registry.npmjs.org/@sqlite.org%2fsqlite-wasm), [wa-sqlite](https://registry.npmjs.org/wa-sqlite)
- Notion: WASM SQLite regressed initial load until loaded asynchronously; multi-tab required SharedWorker + Web Locks + single active tab; corruption under concurrent tab writes with the `opfs` VFS; p95 regressions on slow disks required racing cache vs network — [R] [Notion blog](https://www.notion.com/blog/how-we-sped-up-notion-in-the-browser-with-wasm-sqlite)
- Linear's client (third-party analysis) uses IndexedDB as the persistent replica loaded into an in-memory object pool at boot — [S] [reverse-linear-sync-engine](https://github.com/wzhudev/reverse-linear-sync-engine)
- Safari/WebKit: ITP deletes all script-writable storage (IndexedDB, localStorage, Cache API, SW registrations) for a site after 7 days of Safari use without user interaction on that site; home-screen web apps are exempt — [PK] [WebKit blog 2020](https://webkit.org/blog/10218/full-third-party-cookie-blocking-and-more/). Safari 17 moved to quota as a share of disk and supports `navigator.storage.persist()` — [PK] [WebKit storage policy](https://webkit.org/blog/14403/updates-to-storage-policy/)
- localStorage is synchronous, string-only, ~5 MB per origin — [PK] [MDN storage quotas](https://developer.mozilla.org/en-US/docs/Web/API/Storage_API/Storage_quotas_and_eviction_criteria)

### Inferences
- Recommended MVP shape: in-memory normalised store + IndexedDB persistence with small per-entity records (`channels`, `messages` keyed by `[channel_id, seq]`, `meta` for sync cursors/last-open channel). Warm start: open DB, read `meta` + channel list + last ~50 messages of the last-open channel in one read transaction, render, then connect the socket and delta-sync. No WASM on the critical path. Must be measured in CI (section 10).
- A tiny synchronous hint in localStorage (theme, last channel id, sidebar width; never secrets) lets the shell paint the correct skeleton in the first frame.
- Treat the cache as disposable (Safari eviction, private mode, user clearing): server is the source of truth; call `navigator.storage.persist()` after login; include a cache schema version and wipe-and-rebootstrap on mismatch.
- Security note (see section 13): IndexedDB holds message plaintext readable by any script on the origin and by anyone with access to the browser profile; it must be wiped on logout (`Clear-Site-Data`), and a "do not cache on this device" option is cheap to support if the store is already optional.
- Multi-tab with IndexedDB is far simpler than SQLite-OPFS: IDB transactions are safe across tabs; BroadcastChannel propagates updates.
- Client-side SQLite only pays when rich local queries are needed (offline full-text search). With SQLite FTS on the server, search can stay server-side.
- Service Worker: precache hashed JS/CSS/HTML shell (cache-first); never cache API/WebSocket traffic in the SW. Pitfalls: (a) a new SW waits until all tabs close — show "update available, reload"; (b) `index.html` must be revalidated or users stick on an old shell; (c) ship a kill-switch SW. Hashed assets with `Cache-Control: immutable` from the Rust binary already give disk-cache warm loads; the SW adds offline start. Standard practice [PK] ([web.dev service worker lifecycle](https://web.dev/articles/service-worker-lifecycle)). Security trade-offs of the SW are in section 13.

### Gaps
- No published benchmark for "navigation start to first IndexedDB-hydrated render" vs SQLite-WASM/OPFS; conclusion rests on Notion's qualitative report plus SQLite docs. Needs a spike.
- SQLite WASM file size not stated in the official doc.
- Current Safari eviction/persist behaviour not re-verified.

---

## 4. Message list rendering (virtualisation vs CSS-only, anchoring, jump-to-message)

### Takeaway
For MVP (text messages, pages of ~50-100), a non-virtualised, bottom-anchored list with a bounded DOM window plus `content-visibility: auto` is the smallest and least bug-prone approach; add a virtualiser (virtua or TanStack Virtual, both with explicit reverse/chat support) only when images/threads make long histories heavy. CSS scroll anchoring (`overflow-anchor`) still cannot be relied on in stable Safari, so prepend-anchoring needs a small JS fallback there.

### Cited Findings
- **virtua** (0.56.1, 2026-12-18): supports React >= 16.14, Vue >= 3.2, **Solid >= 2.0**, **Svelte >= 5.0**, Angular >= 20; "start from ~3kB gzipped", tree-shakeable; reverse scroll, bi-directional infinite scroll, scroll restoration supported; **reverse scroll on iOS Safari is partial ("user must release scroll") for virtua, react-virtuoso and TanStack alike** — [R] [virtua README](https://raw.githubusercontent.com/inokawa/virtua/main/README.md), [R] [npm registry](https://registry.npmjs.org/virtua)
- Whole-package sizes (not tree-shaken): virtua 24.7 KB min / 10.2 KB gzip; `@tanstack/virtual-core` 3.22.2 44.0 KB min / 12.3 KB gzip; react-virtuoso 4.18.27 64.7 KB min / 20.8 KB gzip — [R] [bundlephobia virtua](https://bundlephobia.com/package/virtua), [virtual-core](https://bundlephobia.com/package/@tanstack/virtual-core), [react-virtuoso](https://bundlephobia.com/package/react-virtuoso). Older blog figures of ~2-5 KB for TanStack Virtual conflict with this — [S] [pkgpulse](https://www.pkgpulse.com/guides/tanstack-virtual-vs-react-window-vs-react-virtuoso-2026)
- **TanStack Virtual chat support** (blog dated 2026-05-25): `anchorTo: 'end'` keeps the visible item in place when older items are prepended; requires stable keys via `getItemKey`; `followOnAppend: true | 'smooth'` follows new messages only if the user is near the end (`scrollEndThreshold`); helpers `isAtEnd()`, `getDistanceFromEnd()`, `scrollToEnd()`; headless — [R] [TanStack blog](https://tanstack.com/blog/tanstack-virtual-chat). `@tanstack/solid-virtual` 3.14.4 published 2026-12-18 — [R] [npm registry](https://registry.npmjs.org/@tanstack%2fsolid-virtual)
- A third-party benchmark reported virtua and TanStack roughly tied with react-window on mount and Virtuoso ~60% slower with dynamic heights — [S] [upd.dev mirror](https://upd.dev/TanStack/virtual/src/branch/main/benchmarks) (methodology unverified)
- **`content-visibility`**: Baseline Newly available since Safari 26.0 (2025-09-15); iOS Safari 18.x partial, full from 26.0; Safari 26 fixed find-in-page for skipped content; skipped content stays in the DOM and accessibility tree — [S] [web.dev Baseline post](https://web.dev/blog/css-content-visibility-baseline), [S] [caniuse](https://caniuse.com/css-content-visibility), [S] [Safari 26 release notes](https://developer.apple.com/documentation/safari-release-notes/safari-26-release-notes), [S] [MDN](https://developer.mozilla.org/en-US/docs/Web/CSS/content-visibility)
- **CSS scroll anchoring (`overflow-anchor`)**: caniuse lists it as not supported in Safari/iOS Safari through 26.5; Safari Technology Preview 241 notes "Added stable support for CSS scroll anchoring"; WebKit bug 298514 has a March 2026 comment "We have an implementation, but it has some issues with async scrolling" — [S] [caniuse overflow-anchor](https://caniuse.com/css-overflow-anchor), [S] [STP 241 notes](https://developer.apple.com/documentation/safari-technology-preview-release-notes/stp-release-241), [S] [WebKit bug 298514](https://bugs.webkit.org/show_bug.cgi?id=298514)
- Scale reference: Solid/Svelte-class frameworks create **1,000** table rows in ~21 ms total (script + paint) — [R] [results.ts](https://raw.githubusercontent.com/krausest/js-framework-benchmark/master/webdriver-ts-results/src/results.ts)

### Inferences
- Virtualisation is unnecessary while the DOM holds a bounded window (latest 50-100 on open, grow by pages of 50 on scroll-up, trim to a few hundred rows when the user returns to the bottom). `content-visibility: auto` + `contain-intrinsic-block-size: auto <estimate>` per row removes layout/paint cost for off-screen rows.
- Bottom anchoring without a library: (a) `flex-direction: column-reverse` scroller (bottom is the scroll origin; has DOM-order/accessibility caveats) [PK]; or (b) normal order + on-append `scrollTop = scrollHeight` when near bottom + on-prepend anchoring. Chromium/Firefox anchor prepends natively; **Safari stable does not**, so measure `scrollHeight` before/after insertion in the same frame and adjust `scrollTop`.
- Jump-to-message: model the list as a *window around an anchor message id* (REST `before`/`after`/`around` cursors), `scrollIntoView({block:'center'})`, "jump to latest" swaps the window back. Designing store/API this way from MVP avoids a rewrite for search/permalinks/threads.
- If a virtualiser is needed later: virtua for Svelte 5 or Solid 2 (~3 KB entry); TanStack Virtual's `anchorTo:'end'` API is the most chat-specific. All flag iOS Safari reverse scroll as partial.
- Note for strict CSP (section 13): virtualisers position rows with inline styles set through the CSSOM (`el.style`), which CSP `style-src` does not block; a CSS-only list avoids the question entirely.
- Reserve layout up front for late-loading content (fixed avatar boxes; server-provided image dimensions later).

### Gaps
- No primary source on how Discord, Slack or Element implement scroll anchoring/jump-to-message on web.
- `content-visibility` and `overflow-anchor` support data are snippet-level; whether scroll anchoring reached stable Safari by Dec 2026 is unconfirmed.
- No measured data on `content-visibility:auto` with bottom-anchored chat lists; needs a spike.

---

## 5. Realtime transport from the browser

### Takeaway
A single same-origin WebSocket carrying JSON text frames remains the right MVP choice: universal, simplest to test, and `JSON.parse` is native and typically at least as fast as JS MessagePack decoders. WebTransport only became Baseline with Safari 26.4 (March 2026), requires HTTP/3 on the server, and buys nothing for ordered chat events at this scale.

### Cited Findings
- WebTransport: Safari added support in 26.4 (March 2026), making it Baseline; iOS Safari unsupported through 26.3; the floor is OS-coupled; an Interop 2026 focus area — [S] [webrtc.ventures](https://webrtc.ventures/2026/04/webtransport-is-now-baseline-what-it-means-for-real-time-media/), [S] [caniuse](https://caniuse.com/webtransport), [S] [WebKit Interop 2026](https://webkit.org/blog/17818/announcing-interop-2026/). A VideoSDK page claiming Safari 17 support is contradicted — [S] [videosdk](https://www.videosdk.live/developer-hub/webtransport/safari-webtransport)
- Chrome timer throttling (Chrome 88 post, 2021 — old but canonical): **intensive throttling** applies when the page has been hidden > 5 minutes, timer chain count >= 5, silent >= 30 s, and WebRTC not in use; such timers are checked **once per minute**. Exemptions listed: audio, WebRTC; **WebSockets are not listed as an exemption**. Recommended alternative to polling: WebSockets/SSE/push (message events are not timers) — [R] [developer.chrome.com](https://developer.chrome.com/blog/timer-throttling-in-chrome-88)
- Real-world effect: an XWiki bug report describes heartbeat pings stretching to ~60 s in a throttled tab and the WebSocket being dropped after ~5 minutes; fix proposed was raising allowed lag from 60 to 80 s — [S] [XWiki Jira XWIKI-23928](https://jira.xwiki.org/browse/XWIKI-23928)
- Encoding evidence (thin, mostly old or vendor-claimed): msgpack-lite benchmark on a 1 KB document: `JSON.parse` 863,800 ops vs msgpack-lite decode 600,300; another found node-msgpack unpack ~3.5x slower than `JSON.parse`; msgpackr and json-pack claim to beat native JSON (vendor claims); one WebSocket payload comparison: JSON 117 B, MessagePack 102 B, Protobuf 75 B, custom binary 70 B — [S] [msgpack-lite](https://socket.dev/npm/package/msgpack-lite/overview/0.1.20), [S] [dev.to decoder speed](https://dev.to/sergeyzenchenko/how-to-improve-messagepack-javascript-decoder-speed-by-2-6-times-28c5), [S] [msgpackr README](https://cdn.deno.land/msgpackr/versions/v1.11.9/raw/README.md), [S] [dev.to format comparison](https://dev.to/nate10/performance-analysis-of-json-buffer-custom-binary-protocol-protobuf-and-messagepack-for-websockets-2apn)
- msgpackr 2.1.4 costs 42.0 KB min / **14.7 KB gzip** of client bundle — [R] [bundlephobia msgpackr](https://bundlephobia.com/package/msgpackr)
- permessage-deflate (RFC 7692) keeps per-connection compression state on both ends — [PK] [RFC 7692](https://www.rfc-editor.org/rfc/rfc7692)
- Multi-tab precedent: Notion uses a SharedWorker plus an infinitely-held Web Lock per tab to elect a single active tab — [R] [Notion blog](https://www.notion.com/blog/how-we-sped-up-notion-in-the-browser-with-wasm-sqlite)

### Inferences
- WebSocket vs SSE vs WebTransport: WebSocket gives bidirectional frames on one connection. SSE is server->client only (two code paths; HTTP/1.1 connection limits across tabs). WebTransport's datagram/multi-stream wins are irrelevant for ordered chat events, need an HTTP/3 listener (more exposed surface — against the owner's "reduce surface" goal) and a WebSocket fallback anyway.
- JSON text frames: binary encodings save ~10-35% bytes per the one comparison found, at 15 KB of decoder, harder debugging and more parsing code (attack surface). Keep the protocol versioned so a binary encoding can be negotiated later.
- permessage-deflate: leave off for MVP (tiny frames; per-connection memory/CPU; compression-plus-secrets side channels of the CRIME/BREACH family are an additional reason to avoid compressing mixed attacker/victim content [PK]). Send large sync payloads over REST with HTTP compression.
- Connection latency: same origin as the page; open the socket in parallel with IndexedDB hydrate; authenticate with the session cookie on the handshake (section 13) so no extra auth round trip is needed; send the resume cursor in the first frame.
- Heartbeat/reconnect: let the **server** send protocol pings (browser pongs automatically, no JS timer); client detects liveness lazily on `visibilitychange`/`online`/`pageshow` or on send. Client timers must tolerate >= 60 s granularity in hidden tabs, so server idle timeouts >= ~90-120 s. Reconnect with exponential backoff + full jitter (0.5 s base, ~30 s cap), immediately on `visibilitychange`/`online`. Always resume by cursor; fall back to REST refetch if the gap is too large.
- Mobile Safari suspends backgrounded pages and sockets: treat every return-to-foreground as a probable dead socket (prior knowledge; no source found).
- Multi-tab: one socket per tab is simplest at 100-200 users; BroadcastChannel for read-state/logout. Upgrade path: Web Locks leader election with fan-out over BroadcastChannel. SharedWorker availability on mobile browsers is historically patchy [PK], so not a hard dependency.

### Gaps
- No current, rigorous in-browser benchmark of JSON vs MessagePack/CBOR/protobuf for small frames.
- No source for iOS Safari background WebSocket suspension behaviour.
- Whether Chrome exempts pages with an active WebSocket from *intensive* throttling is unclear (2017 report says exempt from Chrome 57 budget throttling — [S] [TNW](https://thenextweb.com/apps/2017/01/26/chrome-throttle-background-tabs-google/); the Chrome 88 post lists no exemption).
- WebSocket over HTTP/2 / HTTP/3 browser support and 0-RTT behaviour not verified; permessage-deflate cost numbers not sourced.

---

## 6. Perceived-latency techniques

### Takeaway
"Instant" comes from never waiting on the network for anything the user initiated: optimistic sends with client-generated IDs, cached conversation switches, a plain `<textarea>` composer that never triggers list re-render, system fonts, and reserved layout. Rich-text editor libraries cost 37-72 KB gzip — a quarter to half of the whole budget — and are not needed for Markdown-in-textarea.

### Cited Findings
- Editor weight (whole package, min+gzip): `lexical` 0.54.0 = 227.7 KB min / **72.4 KB gzip**; `@tiptap/core` 3.35.2 = 121.4 KB min / **37.3 KB gzip** (core only, before ProseMirror-dependent extensions) — [R] [bundlephobia lexical](https://bundlephobia.com/package/lexical), [tiptap core](https://bundlephobia.com/package/@tiptap/core). Third-party blog figures vary widely (Lexical 22-47 KB, Tiptap 45-110 KB, ProseMirror ~40 KB) — [S] [liveblocks comparison](https://liveblocks.io/blog/which-rich-text-editor-framework-should-you-choose-in-2025), [S] [devpick](https://devpick.pages.dev/lexical-vs-tiptap-core)
- Linear-style optimistic flow: user action -> update local state instantly -> queue transaction -> sync -> receive deltas — [S] [reverse-linear-sync-engine](https://github.com/wzhudev/reverse-linear-sync-engine)
- Solid 2.0 builds optimistic state with automatic rollback into the reactive core — [R] [solid-js@2.0.0 release](https://github.com/solidjs/solid/releases/tag/solid-js@2.0.0)
- Notion: race the local cache against the API — [R] [Notion blog](https://www.notion.com/blog/how-we-sped-up-notion-in-the-browser-with-wasm-sqlite)
- web.dev: render from persisted state first and revalidate in the background — [R] [web.dev IndexedDB best practices](https://web.dev/articles/indexeddb-best-practices-app-state)
- Superhuman's stated bar is <100 ms per interaction, target <50 ms — [PK] [Superhuman blog](https://blog.superhuman.com/superhuman-is-built-for-speed/)
- INP is built on the Event Timing API; Long Animation Frames (LoAF) API shipped in Chrome 123 (Chromium-only) — [PK] [web.dev INP](https://web.dev/articles/inp), [PK] [Chrome LoAF](https://developer.chrome.com/docs/web-platform/long-animation-frames)
- Same-document View Transitions are supported in Chromium, Safari 18+, Firefox 144+ — [PK] [MDN View Transitions](https://developer.mozilla.org/en-US/docs/Web/API/View_Transition_API)

### Inferences
- **Optimistic send**: client generates the message ID (UUIDv7/ULID — sortable, idempotency key) and inserts into the store in the same handler as the keypress, painting next frame; server echoes the same client ID with authoritative sequence/timestamp; reconcile by patching in place; on failure mark "failed — retry" in place. Server must dedupe on the client ID.
- **Conversation switch <=100 ms**: keep last N messages of recently visited channels in memory (and IDB), render synchronously on click, revalidate after. Preload on intent (`pointerenter`/`pointerdown`/focus) and unread channels during idle time. Start the switch on `pointerdown`.
- **Input latency**: native `<textarea>` (uncontrolled; auto-grow via `field-sizing: content` or a tiny handler). Fine-grained frameworks do not re-render the list on keystroke. Debounce draft persistence. contenteditable/rich editors bring IME/paste/selection edge cases, 37-72 KB, and an HTML-injection surface; lazy-load if ever needed.
- **Fonts**: system font stack = zero bytes, zero FOUT/CLS, and no font files/third-party origins to cover in CSP. Defer a self-hosted variable font unless branding demands it.
- **Layout stability**: fixed avatar boxes, reserved sidebar width from a localStorage hint, skeleton matching final layout.
- **Long tasks**: batch socket events per animation frame; chunk initial sync application; parse Markdown lazily/memoised; keep per-frame work under ~8 ms.
- **View Transitions**: optional polish; never block the cached switch on a transition.
- **Measure**: `PerformanceObserver` for `event` and `long-animation-frame`, custom `performance.mark/measure` around "send -> painted" and "switch -> painted", asserted in CI (section 10).

### Gaps
- Support status of View Transitions, Event Timing in Safari, and LoAF not re-verified.
- No measured comparison of textarea vs contenteditable input latency.
- CodeMirror 6 bundle size not obtained; variable-font sizes not sourced.

---

## 7. Styling / design system at minimal weight

### Takeaway
Plain modern CSS (custom properties, nesting, `@layer`, container queries, `light-dark()`, OKLCH) in external stylesheet files is sufficient for a small bespoke chat UI with zero runtime, zero build dependency and full compatibility with a strict CSP — the approach 37signals took for Campfire. Tailwind v4 is the mainstream build-time alternative. Use the headless library native to the chosen framework only for the genuinely hard widgets.

### Cited Findings
- Campfire is built with "vanilla CSS, and no frameworks or preprocessors" — [S] [dev.37signals.com](https://dev.37signals.com/)
- tailwindcss `latest` = 4.3.5 (2026-11-06) — [R] [npm registry](https://registry.npmjs.org/tailwindcss); unocss 66.14.0 — [R] [npm registry](https://registry.npmjs.org/unocss)
- Headless libraries, current versions: `bits-ui` (Svelte) 2.24.2; `@kobalte/core` (Solid) 2.1.1 (2026-12-14); `@ark-ui/solid` 5.40.3; `@base-ui/react` 1.10.0 (Base UI is past 1.0; renamed from `@base-ui-components/react`) — [R] [bits-ui](https://registry.npmjs.org/bits-ui), [kobalte](https://registry.npmjs.org/@kobalte%2fcore), [ark-ui solid](https://registry.npmjs.org/@ark-ui%2fsolid), [base-ui](https://registry.npmjs.org/@base-ui%2freact)
- `lucide` icons 1.94.0, 25.8 MB unpacked — [R] [npm registry](https://registry.npmjs.org/lucide)
- CSS nesting, `@layer`, container queries, `light-dark()`, `oklch()` are Baseline in evergreen browsers — [PK] [MDN light-dark()](https://developer.mozilla.org/en-US/docs/Web/CSS/color_value/light-dark)

### Inferences
- **Plain CSS** recommended: one tokens file (`:root { color-scheme: light dark; --bg: light-dark(...); }`), `@layer reset, tokens, base, components`, component-scoped styles (Svelte's built-in scoped `<style>` extracted to a CSS file at build, or CSS Modules via Vite). A few KB brotli, no class-name runtime, dark mode free, and `style-src 'self'` works.
- **Tailwind v4**: zero runtime, emits a static CSS file (CSP-friendly), agents are very fluent in it; costs a build dependency and long class strings. Acceptable alternative; does not threaten the budget.
- Runtime CSS-in-JS is excluded outright: it injects `<style>` elements at runtime, which requires `style-src 'unsafe-inline'` or nonces (section 13), plus runtime cost. vanilla-extract/Panda (build-time) add machinery with no payoff at this size.
- **Headless primitives**: only for popover/menu, dialog, combobox, tooltip. Native features cover a growing share with zero JS: `<dialog>`, Popover API, CSS anchor positioning [PK, Safari status unverified]. For MVP, defer the library until the emoji picker/combobox arrives. Check each library for inline-style injection under the strict CSP before adopting.
- **Icons**: inline SVG for the ~15-25 icons used, or one SVG sprite; never an icon font or a barrel import.
- **Design references**: Linear (density, keyboard-first, restrained colour), Campfire (simple, vanilla CSS), Zulip (dense threading), Discord/Slack (familiar 3-pane), Stoat for-web (open-source Solid chat UI). Traits: system type at 14-15 px, 4/8 px grid, subtle borders, OKLCH neutral ramp + one accent, 100-150 ms transitions, respects `prefers-reduced-motion`/`prefers-color-scheme`.

### Gaps
- (Trimmed per coordinator guidance.) Tailwind output size and per-component costs of headless libraries not measured; Kobalte/Ark compatibility with Solid 2.0 not verified; Popover/anchor-positioning Safari status not verified; design references are prior knowledge.

---

## 8. Build tooling and type generation

### Takeaway
Vite 8 (Rolldown-based, stable since March 2026; 8.4.x current) is the default for every shortlisted framework; pair it with a hard size budget in CI (size-limit) and generate TypeScript types from the Rust side (OpenAPI for REST, direct Rust->TS for the WebSocket event union) so Rust stays the single source of truth.

### Cited Findings
- Vite 8 shipped stable on 2026-03-12 with Rolldown as the single bundler; 8.1 on 2026-06-23 — [S] [Vite 8 announcement](https://vite.dev/blog/announcing-vite8), [S] [Vite 8.1](https://vite.dev/blog/announcing-vite8-1). Current `vite` = 8.4.4 (2026-12-15) — [R] [npm registry](https://registry.npmjs.org/vite)
- At Vite 8 launch Rolldown itself was reported as release-candidate with an alpha minifier — [S] [The Register](https://theregister.com/2026/03/16/vite_8_rolldown) (March 2026; may be stale)
- vitest 5.1.2; typescript 7.1.2 — [R] [vitest](https://registry.npmjs.org/vitest), [typescript](https://registry.npmjs.org/typescript)
- `openapi-typescript` 7.13.0, `openapi-fetch` 0.17.0 (2.9 KB gzip runtime); `@hey-api/openapi-ts` 0.99.0 (still 0.x); `orval` 8.54.0 — [R] [openapi-typescript](https://registry.npmjs.org/openapi-typescript), [openapi-fetch](https://bundlephobia.com/package/openapi-fetch), [hey-api](https://registry.npmjs.org/@hey-api%2fopenapi-ts), [orval](https://registry.npmjs.org/orval)
- Rust-side generators, current crates.io versions: `ts-rs` 12.0.1 (2026-01-31), `specta` 1.0.5 (2026-12-08), `typeshare` 1.0.5 (2026-01-02), `utoipa` 6.0.0 (2026-09-22) — [R] [ts-rs](https://crates.io/api/v1/crates/ts-rs), [specta](https://crates.io/api/v1/crates/specta), [typeshare](https://crates.io/api/v1/crates/typeshare), [utoipa](https://crates.io/api/v1/crates/utoipa)
- 1Password open-sourced a tool that generates TypeScript equivalents from annotated Rust structs (typeshare) and uses it between its Rust core and TS front ends — [R] [Syntax.fm #776 transcript](https://syntax.fm/show/776/how-1password-uses-wasm-and-rust-for-local-first-dev-with-andrew-burkhart/transcript)
- `size-limit` 14.3.0; `@lhci/cli` 0.18.0 — [R] [size-limit](https://registry.npmjs.org/size-limit), [lhci](https://registry.npmjs.org/@lhci%2fcli)

### Inferences
- Vite 8.x + the framework's plugin; no meta-framework. Output: content-hashed files + precompressed `.br` variants generated at build time and embedded in the Rust binary. Dynamic `import()` for everything not in the first render.
- Type pipeline: (1) REST: Rust emits OpenAPI 3.1 (utoipa or similar) -> `openapi-typescript` -> `openapi-fetch`; the same spec feeds Swift/Kotlin codegen later. (2) WebSocket events: a Rust `#[serde(tag = "type")] enum` -> TS discriminated union via ts-rs/specta/typeshare (typeshare also targets Swift/Kotlin). With a shared Rust *protocol crate* (section 11) these derive directly from the same types the server and the native core use. Check generated files in CI ("generated output is up to date").
- Runtime validation libraries (zod/valibot) are unnecessary for a trusted same-origin API; rely on generated types + contract tests, but do validate/limit sizes defensively when rendering (never trust message content — section 13).
- Budget enforcement: `size-limit` on brotli output per entry, failing CI on regression.
- Bun is fine as package manager/script runner; using its bundler forfeits framework plugins and Vitest integration.
- Supply-chain note (security requirement): every npm dependency is exposed surface. The recommended stack keeps runtime deps to roughly: framework, `idb` (or ~50 lines of own IDB code), `openapi-fetch` (or a ~30-line typed fetch wrapper). Pin with a lockfile, enable `npm audit`/provenance checks, and prefer writing 100 lines over adding a dependency.

### Gaps
- (Trimmed per coordinator guidance.) Rolldown's current stability, Bun's current capabilities, and TS 7 compatibility with framework tooling were not verified.

---

## 9. Markdown rendering (minimal weight, safe)

### Takeaway
Full CommonMark parsers cost 12-53 KB gzip, disproportionate for chat formatting; a small purpose-built "chat Markdown" tokenizer that emits a typed AST rendered as framework elements (never HTML strings) is both the smallest and the safest option, with syntax highlighting lazy-loaded.

### Cited Findings
- Whole-package sizes (min / min+gzip): `marked` 18.4.2 = 60.9 KB / **18.4 KB**; `micromark` 4.0.3 = 53.4 KB / **15.2 KB**; `markdown-it` 15.1.0 = 100.3 KB / **41.4 KB**; `dompurify` 3.5.1 = 30.7 KB / **12.2 KB** — [R] [marked](https://bundlephobia.com/package/marked), [micromark](https://bundlephobia.com/package/micromark), [markdown-it](https://bundlephobia.com/package/markdown-it), [dompurify](https://bundlephobia.com/package/dompurify)
- TanStack Markdown's own comparison (gzip): its parser 4.9 KB; Marked 12.5 KB; micromark 15.4 KB; unified+remark+rehype 36.8 KB; commonmark.js 48.1 KB; markdown-it 52.7 KB (interested party; feature sets differ) — [S] [TanStack Markdown comparison](https://tanstack.com/markdown/latest/docs/comparison)
- micromark's maintainers: marked is "battle tested and small, but doesn't match CommonMark or GFM, and is unsafe by default" — [S] [micromark readme](https://www.npmjs.com/package/micromark)
- Sanitizer API (`Element.setHTML()`): reported in Chrome 146, Edge 146, Firefox 148; **not in Safari**; not Baseline; Chrome guidance is to feature-detect and load DOMPurify only when missing — [S] [Chrome guide](https://developer.chrome.com/docs/modern-web-guidance/guides/security/sanitize-untrusted-html), [S] [MDN setHTML](https://developer.mozilla.org/docs/Web/API/Element/setHTML), [S] [Mozilla Hacks](https://hacks.mozilla.org/2026/02/goodbye-innerhtml-hello-sethtml-stronger-xss-protection-in-firefox-148/)

### Inferences
- Chat needs a small fixed subset (bold, italic, strike, inline code, fenced code, quote, links/autolinks, simple lists; later mentions/channel refs/custom emoji, which are not CommonMark anyway). A hand-written two-pass tokenizer is ~1-3 KB gzip (estimate), fully under project control, and suits table-driven + fuzz tests.
- Safety by construction: typed AST -> framework elements/text nodes; no `innerHTML`, no sanitizer needed (saves DOMPurify's 12 KB and removes the mXSS class). Links: allow-list schemes (`https`, `http`, `mailto`), `rel="noopener noreferrer"`, show the real host. This is also what makes `require-trusted-types-for 'script'` enforceable (section 13).
- If the Rust protocol/core crate is shared (section 11), the tokenizer is a natural candidate to live in Rust and be exposed to all clients — but for the web that drags it behind the lazy WASM load; a TS port with shared conformance vectors keeps first paint WASM-free.
- Server stores raw text; each client renders. Do not render server-side HTML (couples format to HTML, bad for native clients and optimistic rendering).
- Parse lazily per message, memoise by (message id, edit version). Syntax highlighting: plain `<pre><code>` first, dynamic-import a highlighter on first need. Not needed for MVP.

### Gaps
- No measured size for a custom chat-Markdown parser; highlighter sizes not researched; Sanitizer API support is snippet-level.

---

## 10. Web test tooling and perf budgets in CI

### Takeaway
Vitest (browser mode stable since 4.0; 5.x current) for unit/component tests in a real browser plus Playwright (1.66) for end-to-end and latency-budget assertions is the standard stack and works with every shortlisted framework; enforce budgets with explicit `performance.measure` assertions and a size-limit gate rather than Lighthouse scores alone.

### Cited Findings
- Vitest 4.0 (2025-10-22) made Browser Mode stable; providers are separate packages (`@vitest/browser-playwright` etc.); added visual regression via `toMatchScreenshot` (docs recommend a consistent environment such as Docker), `toBeInViewport`, Playwright trace support — [S] [Vitest 4 blog](https://main.vitest.dev/blog/vitest-4), [S] [VoidZero announcement](https://voidzero.dev/posts/announcing-vitest-4), [S] [InfoQ](https://www.infoq.com/news/2025/12/vitest-4-browser-mode), [S] [visual regression guide](https://v4.vitest.dev/guide/browser/visual-regression-testing)
- Current `vitest` = 5.1.2 (2026-11-25) — [R] [npm registry](https://registry.npmjs.org/vitest)
- Current `@playwright/test` = 1.66.1 (2026-12-17) — [R] [npm registry](https://registry.npmjs.org/@playwright%2ftest)
- `@solidjs/testing-library` `latest` 0.8.10 (2024-09-25); `next` 1.0.0-rc.2 — [R] [npm registry](https://registry.npmjs.org/@solidjs%2ftesting-library)
- WASM testing: after wasm-pack's reorganisation, a practitioner write-up recommends `wasm-bindgen-test-runner` with geckodriver, or Vitest browser mode for features like web workers — [R] [nickb.dev](https://nickb-dev.pages.dev/blog/life-after-wasm-pack-an-opinionated-deconstruction)
- Chrome documents `--disable-background-timer-throttling` as intended for test suites — [S] [Chrome background tabs post](https://developer.chrome.com/blog/background_tabs)
- krausest's harness measures total = script + paint from Chrome traces with CPU throttling — [R] [results.ts](https://raw.githubusercontent.com/krausest/js-framework-benchmark/master/webdriver-ts-results/src/results.ts)

### Inferences
- Pyramid: (1) pure-logic unit tests (store, sync/reconciliation, Markdown tokenizer, codecs) — framework-independent; (2) component tests in Vitest browser mode for scroll anchoring/composer (jsdom is inadequate for layout); (3) Playwright E2E against the real Rust binary with a temp SQLite: two contexts exchanging messages, reconnect (`context.setOffline`), multi-tab, SW update flow, WebKit + Firefox projects.
- Perf budgets in CI: bytes via `size-limit`; warm-load <=500 ms via primed SW+IDB reload and an app-emitted `performance.measure`, median of N runs under CDP CPU throttling; switch <=100 ms and send->visible via marks at input and post-render rAF; scroll smoothness via scripted scroll through seeded 10k history with LoAF collection (Chromium). Fixed runner class, baseline with tolerance, medians of >= 5 runs.
- **Security tests in the same harness** (owner's requirement): Playwright assertions that the response carries the exact CSP/COOP/cookie attributes; that `document.cookie` cannot see the session; that a page on another origin cannot open the WebSocket (Origin check); that a corpus of XSS payloads sent as messages renders inert (no `securitypolicyviolation` events, no script execution); and that a CSP violation observer is silent during the whole E2E suite.
- Visual regression in a pinned Docker image guards "good-looking" against agent-introduced style drift.

### Gaps
- Vitest 5 and Playwright 1.6x release notes were not read; Testing Library status for Svelte 5 / Preact 11 not checked.
- No source documenting a team enforcing frame-level latency budgets in CI for a chat client; the scheme is an inferred design.

---

## 11. Shared Rust client core in the browser (WASM) versus a TypeScript sync layer (scope addition)

### Takeaway
A Rust client core compiled to WASM and driven from a JS/TS UI is a proven pattern (1Password, Element's Rust-SDK migration), but every precedent found loads the WASM asynchronously off the first-render path because it is large, and each reports friction around async runtimes, threading and storage that does not map cleanly from native to the browser. For this product the evidence supports: share the Rust **protocol crate** with the web via generated TypeScript types now, write the (small, server-authoritative) web sync layer in TS for the MVP, and keep the Rust core `wasm32`-compilable in CI so it can be adopted on the web later behind a lazy load if the duplication proves costly. No measured `.wasm` size for a comparable core was found — a spike is required.

### Cited Findings
**Toolchain status**
- `wasm-bindgen` 0.2.130 (2026-10-30) and `wasm-pack` 0.15.2 (2026-12-16) are both receiving releases — [R] [crates.io wasm-bindgen](https://crates.io/api/v1/crates/wasm-bindgen), [crates.io wasm-pack](https://crates.io/api/v1/crates/wasm-pack), [npm wasm-pack](https://registry.npmjs.org/wasm-pack)
- The Rust project announced in July 2025 that the `rustwasm` GitHub org would be archived (Sept 2025), with wasm-bindgen moving to a new org with new maintainers — [S] [Inside Rust blog](https://blog.rust-lang.org/inside-rust/2025/07/21/sunsetting-the-rustwasm-github-org). A forum thread reports wasm-pack was also transferred to a new maintainer and that wasm-bindgen/web-sys/wasm-pack/gloo are not deprecated — [S] [users.rust-lang.org](https://users.rust-lang.org/t/future-of-rust-wasm/133089). A Sept 2025 practitioner post states wasm-pack was "sunset and archived in July 2025" — [R] [nickb.dev](https://nickb-dev.pages.dev/blog/life-after-wasm-pack-an-opinionated-deconstruction); this conflicts with the Dec 2026 wasm-pack releases on crates.io/npm above, so wasm-pack appears to have resumed under new maintainership (who maintains it now was not verified).
- wasm-pack-free pipeline recommended by that post: `cargo build --release --target wasm32-unknown-unknown` -> `wasm-bindgen --target web` (CLI version must match the library version) -> `wasm-opt` at a chosen level (pin a known-good binaryen); tests via `wasm-bindgen-test-runner` or Vitest browser mode — [R] [nickb.dev](https://nickb-dev.pages.dev/blog/life-after-wasm-pack-an-opinionated-deconstruction)

**Size evidence**
- A raw wasm-bindgen (no framework) implementation of the krausest benchmark app totals **14.5 KB brotli** (47 KB uncompressed, including JS glue) with near-vanilla speed and 73.8 ms first paint; Rust UI frameworks on the same app: Sycamore 47.2 KB, Leptos 48.8 KB, Yew 56.8 KB, Dioxus 114.9 KB brotli — [R] [results.ts](https://raw.githubusercontent.com/krausest/js-framework-benchmark/master/webdriver-ts-results/src/results.ts)
- Rust-and-WebAssembly book tutorial: a ~240 KB module shrank to 37,424 bytes after LTO + `opt-level = "z"` + `wasm-opt -Oz`; `opt-level = "s"` sometimes beats `"z"`; wasm-opt typically nets ~10% further; `twiggy` attributes size to functions — [S] [rustwasm book: shrinking size](https://rustwasm.github.io/book/game-of-life/code-size.html), [S] [code-size reference](https://rustwasm.github.io/book/reference/code-size.html)
- The Leptos book names serde as a notable source of WASM size and suggests `miniserde`/`serde-lite` as alternatives — [S] [Leptos book: binary size](https://book.leptos.dev/deployment/binary_size.html)
- A third-party vodozemac (Matrix crypto) WASM build reports ~400 KB raw / ~150 KB gzipped — [S] [pkgstats vodozemac-wasm](https://www.pkgstats.com/pkg:@dtelecom/vodozemac-wasm)
- `@matrix-org/matrix-sdk-crypto-wasm` 19.3.1 (2026-12-17) is 6.1 MB unpacked on npm (includes JS, typings and the .wasm; .wasm size alone not extracted); its README says to use a dynamic import "particularly in a Web environment, because the WASM artifact is large", and matrix-js-sdk async-imports it to keep it out of the main bundle — [R] [npm registry](https://registry.npmjs.org/@matrix-org%2fmatrix-sdk-crypto-wasm), [S] [package README](https://cdn.jsdelivr.net/npm/@matrix-org/matrix-sdk-crypto-wasm@18.0.0/README.md), [S] [comm-central note](https://searchfox.org/comm-central/source/chat/protocols/matrix/lib/matrix-sdk/rendezvous/channels)
- Notion's WASM SQLite ("a few hundred kilobytes") regressed initial page load until it was loaded asynchronously after first paint — [R] [Notion blog](https://www.notion.com/blog/how-we-sped-up-notion-in-the-browser-with-wasm-sqlite)

**Who does this, and what they report**
- **1Password** (engineer interview): the web app is in beta and the shared Rust core is *being ported* to WASM so the web client stops maintaining forked logic; the core's crate graph had to be split into smaller services/per-app crates because compiling the back-end crate pulled in the whole core; "the browser app only does a couple things right now from the Rust core"; the native core relies heavily on Tokio, "which doesn't map one-to-one onto WASM"; WASM threading differs from native; a bridge crate syncs core state into the React/Redux store; TypeScript types are generated from annotated Rust structs with their open-sourced tool; the speaker noted little guidance exists on WASM size trade-offs. No size/startup numbers given — [R] [Syntax.fm #776 transcript](https://syntax.fm/show/776/how-1password-uses-wasm-and-rust-for-local-first-dev-with-andrew-burkhart/transcript). 1Password's browser extension "brain" was rewritten in Rust + WebAssembly as of 1Password X 1.17 — [S] [1Password release notes](https://releases.1password.com/b5x/stable/1.17.0/)
- **Element / matrix-rust-sdk**: Element Web already uses the Rust crypto crate via WASM (async-imported); the full Rust SDK in WASM for Element Web is still a migration in progress with "Aurora" as a proof of concept — [S] [FOSDEM 2026 talk](https://fosdem.org/2026/schedule/event/an-element-web-client-for-the-future), [S] [Matrix Conf 2025](https://cfp.2025.matrix.org/matrix-conf-2025/talk/DAA8PD). `matrix-sdk` crate is 0.21.0 (2026-12-17) — [R] [crates.io](https://crates.io/api/v1/crates/matrix-sdk)
- **Discord**: on 2026-11-05 CTO Stanislav Vishnevskiy said Discord is moving its whole client to Rust: desktop on GPUI (not Tauri), mobile keeping native UI while sharing Rust app code; not yet in user testing; reporting is from news outlets, no official engineering post found, and nothing found about a web/WASM target — [S] [InfoQ](https://infoq.com/news/2026/11/discord-rust-rewrite-gpui-zed), [S] [InvenGlobal](https://www.invenglobal.com/articles/28182/discord-cto-confirms-the-desktop-and-mobile-apps-are-being-rebuilt-in-rust)
- **Signal**: `@signalapp/libsignal-client` 0.109.3 (2026-12-10) is the Rust libsignal exposed to TypeScript — [R] [npm registry](https://registry.npmjs.org/@signalapp%2flibsignal-client); it is a Node native addon used by the Electron desktop app, not a browser WASM build — [PK] [libsignal repo](https://github.com/signalapp/libsignal) (unverified)
- `uniffi` (for Swift/Kotlin bindings to the same core) is 0.33.0 (2026-11-25), still 0.x — [R] [crates.io](https://crates.io/api/v1/crates/uniffi)

### Inferences
- **Realistic size**: no measurement exists for "serde + protocol + sync + storage logic". Bracketing from the evidence: a trivial wasm-bindgen app is ~15 KB brotli; framework-bearing apps 47-57 KB; crypto-heavy cores ~150 KB gzip and up. A lean chat core (serde_json, protocol types, sync state machine, no async runtime, no crypto, `panic=abort`, `opt-level="z"`, LTO, `wasm-opt -Oz`, no `std::fmt`-heavy error paths) plausibly lands around **50-120 KB brotli** — an estimate, not a measurement. That is 33-80% of the 150 KB first-render budget, so it **cannot sit on the first-render path**; it must be lazy-loaded after first paint, exactly as Notion, Element and 1Password do.
- **The lazy-load problem**: if first paint must happen before the core loads, something else must read the local cache and render — i.e. a TS bootstrap that understands the cache format. Either (a) the persisted cache is a JS-readable format (IndexedDB records or a JSON snapshot) that both the TS bootstrap and the Rust core read/write, or (b) the first paint shows only a skeleton until WASM instantiates (extra download + compile; tens of ms on desktop for ~100 KB with streaming compilation and code caching [PK, unverified], worse on low-end mobile). Option (a) means the "local cache" part of the shared core is not actually shared on the web.
- **Storage does not port**: natively the core would use SQLite (rusqlite). On `wasm32-unknown-unknown` there is no filesystem; choices are IndexedDB via `web-sys` (async, callback-shaped, awkward from Rust), or SQLite-WASM on OPFS (worker-only, single-tab coordination, hundreds of KB — section 3). So the core needs a storage trait with a web backend that is different code anyway.
- **Network does not port either**: the browser owns the WebSocket (`web-sys::WebSocket`), TLS, cookies and reconnect signals (`visibilitychange`, `online`); a native core would use tokio + rustls. As 1Password reports, Tokio does not map onto WASM. The portable part is therefore a **sans-IO core**: protocol types, (de)serialisation, the sync/reconciliation state machine, optimistic-queue logic, Markdown tokenizer — pure functions driven by events, with IO injected per platform. That is the design to aim for regardless of the web decision (it is also the most testable and has no need for `unsafe`).
- **Boundary overhead**: wasm-bindgen copies strings across the boundary (UTF-16 <-> UTF-8 transcode) and structured values need serialisation (`serde-wasm-bindgen` or JSON strings); per-call overhead is small but per-object marshalling is not free. Keep the interface coarse: feed raw frame strings in, get batched "view-model deltas" out once per animation frame; never call into WASM per rendered row. The UI still needs its own JS-side reactive store mirroring core state (1Password's Redux bridge is exactly this) — so a JS state layer exists either way.
- **Worker placement**: running the core in a dedicated Worker keeps parsing/sync off the main thread, but every UI read becomes an async `postMessage` hop with structured clone (Notion noted two hops per query), which works against "switch within 100 ms from memory" unless the main thread holds the mirror store. With 100-200 users the sync workload is tiny; main-thread execution in rAF-batched chunks is simpler and adequate. A Worker also cannot run the passkey (WebAuthn) ceremony, which requires a window context [PK].
- **Security interactions** (section 13): WASM requires `'wasm-unsafe-eval'` in `script-src`, a (narrow) weakening of an otherwise strict CSP; the wasm-bindgen JS glue is more generated code to trust; the `#[wasm_bindgen]` and UniFFI macros expand to `unsafe` FFI code inside the crate that uses them, so a project-wide `#![forbid(unsafe_code)]` requires isolating bindings in thin dedicated binding crates where the lint is relaxed and audited [PK — verify against current wasm-bindgen/uniffi]. On the plus side, a WASM core never needs to see the session secret if auth is an HttpOnly cookie (the browser attaches it to the WebSocket handshake).
- **WASM component model**: not a browser deployment target today — browsers run core WASM modules; components need a JS transpile step (jco) and add size. Not relevant for the MVP [PK, unverified for late 2026].
- **Option comparison**

  | | A. TS sync layer + types generated from Rust protocol crate | B. Rust core in WASM, lazy-loaded | C. Rust core in WASM on first-render path |
  |---|---|---|---|
  | First-render bytes | ~0 extra | ~0 extra, but needs TS bootstrap for cached paint | +50-120 KB (est.) — breaks budget |
  | Logic duplication with native | sync state machine written twice (TS + Rust) | protocol + sync shared; storage/network still per-platform | same as B |
  | CSP | no `wasm-unsafe-eval` | needs `wasm-unsafe-eval` | needs it |
  | Debuggability / agent ergonomics | browser devtools, fast HMR | two toolchains, slower loop, source-map/DWARF debugging | same as B |
  | Risk | drift between TS and Rust behaviour | lazy-load complexity, storage split | fails latency/size goals |

- **Recommendation**: Option A for the MVP with three guard-rails that preserve the path to B: (1) one Rust `protocol` crate is the source of truth, with TS types generated (typeshare/ts-rs/specta) and Swift/Kotlin via UniFFI later; (2) the Rust `client-core` crate is written sans-IO and compiled for `wasm32-unknown-unknown` in CI from day one, with its size tracked by the same budget tooling; (3) a shared, language-neutral conformance suite (JSON test vectors: event sequences -> expected state; Markdown inputs -> expected AST) that both the TS sync layer and the Rust core must pass. Keeping the protocol server-authoritative and cursor-based (no client-side merge logic) keeps the TS sync layer to a few hundred lines, which is what makes duplication tolerable. Revisit B once E2E encryption or other heavy shared logic appears — the point at which Element and 1Password found WASM worth it.
- **Spike to settle it** (about a day): build the sans-IO core skeleton (serde_json + ~15 event types + reducer), compile with the size profile above, record raw/brotli size, instantiate time (cold and code-cached) in Chrome/Safari/Firefox, and the cost of delivering 100 messages across the boundary as one batch.

### Gaps
- No measured `.wasm` size or instantiate time for a serde + sync core was found; the 50-120 KB brotli range is an estimate bracketed by unrelated data points.
- The actual `.wasm` file size inside `@matrix-org/matrix-sdk-crypto-wasm` was not extracted (only the 6.1 MB unpacked package size).
- No published JS<->WASM boundary benchmarks for late-2026 engines were found.
- Current wasm-pack maintainership, and whether `#[wasm_bindgen]`/UniFFI can coexist with `forbid(unsafe_code)`, were not verified.
- Discord's plans are from press reports of CTO statements; nothing first-party on architecture or any web target.
- Signal's use of libsignal on desktop (Node addon vs WASM) is prior knowledge.
- Component-model browser status not researched.

---

## 12. Slint as the UI layer (web, iOS, Android) versus native UI over a UniFFI Rust core (scope addition)

### Takeaway
Slint (1.19.1, Nov 2026) is not suitable for the web client: its own documentation says running Slint in the browser is "currently not recommended for building general-purpose web applications", it renders to a WebGL canvas with no DOM, and screen-reader accessibility is unavailable there. On iOS/Android it is usable and improving but younger than SwiftUI/Compose, and no production chat-like app built with it was found; the lower-risk shape is DOM web UI + (later) SwiftUI/Compose over a UniFFI-exported Rust core, with Slint a defensible option only for a desktop app.

### Cited Findings
- Current version: `slint` crate and `slint-ui` npm package are both **1.19.1** (2026-11-24) — [R] [crates.io](https://crates.io/api/v1/crates/slint), [npm registry](https://registry.npmjs.org/slint-ui)
- Recent trajectory: 1.15 (Feb 2026) improved Android and iOS ports with safe-area and virtual-keyboard-area support; 1.16 (Apr 2026) enabled clipboard by default for WASM and made Inter the default font; 1.17 (June 2026) was pitched as "another big step toward making Slint desktop-ready" (drag and drop, system tray icons, tooltips); Slint viewer apps exist on Google Play and the App Store — [S] [Slint 1.15](https://slint.dev/blog/slint-1.15-released), [S] [Slint 1.16](https://slint.dev/blog/slint-1.16-released), [S] [Slint 1.17](https://slint.dev/blog/slint-1.17-released)
- **Web, per Slint's own docs**: "running Slint in the browser is currently not recommended for building general-purpose web applications"; suited to demos or tools/dashboards where consistent native-style rendering matters more than web integration; Slint "renders your UI into a HTML `<canvas>` element using WebGL, without using the DOM or CSS"; "Accessibility features (such as screen readers) are not available"; "Slint renders text directly, instead of benefiting from the browser's text rendering"; the UI "does not behave like a typical web application"; for the C++/Emscripten backend, copy/paste and IME "aren't supported yet" (the page does not state IME status for the Rust/winit backend) — [R] [Slint docs: web platform](https://docs.slint.dev/latest/docs/slint/guide/platforms/web/) (the fetched page is the "next"/unreleased docs)
- **Mobile, per Slint's docs**: Rust and C++ are supported for Android and iOS; `Window.safe-area-insets`; Slint asks the OS to show/hide the virtual keyboard on text-input focus and scrolls focused fields in a `ScrollView` into view; Android/iOS keyboard-overlay models are unified "so custom keyboards may have edge cases"; touch-target sizing is left to the developer; the page states no support tier and does not discuss platform accessibility — [R] [Slint docs: mobile general](https://docs.slint.dev/latest/docs/slint/guide/platforms/mobile/general/)
- **Licensing** (choose one of three): 
  - *Royalty-free license (v2.0)*: free for proprietary desktop, mobile and web applications; requires attribution (show the `AboutSlint` widget in an About screen/splash, or the Slint badge on a public download page); excludes embedded systems, distributing Slint standalone, and "distributing an application that exposes Slint's APIs"; phones are not "embedded".
  - *GPLv3*: your own code may stay under a GPL-compatible licence such as MIT, but the combined work must be distributed under the GPL; a proprietary fork would need a Slint proprietary licence or to remove Slint.
  - *Commercial*: covers embedded and custom terms; pricing at slint.dev/pricing.
  — [R] [Slint FAQ](https://raw.githubusercontent.com/slint-ui/slint/HEAD/FAQ.md), [S] [LICENSE.md](https://raw.githubusercontent.com/slint-ui/slint/HEAD/LICENSE.md)
- Precedent for the alternative: Discord's announced direction is native mobile UI sharing Rust app code, with a Rust-native toolkit (GPUI) only on desktop — [S] [InfoQ](https://infoq.com/news/2026/11/discord-rust-rewrite-gpui-zed). Element X uses SwiftUI / Jetpack Compose over matrix-rust-sdk via UniFFI — [PK] [matrix-rust-sdk](https://github.com/matrix-org/matrix-rust-sdk)

### Inferences
- **Web verdict: no.** Beyond the vendor's own "not recommended", a canvas-rendered chat UI loses exactly the things a chat client leans on: accessible text, native text selection/copy, find-in-page, browser spellcheck and IME in the composer, link behaviour, password-manager/passkey UI integration, extensions, and browser zoom/reflow. It would also ship a renderer + font shaping + (default) font inside the WASM, which cannot fit a 150 KB first-render budget (Slint WASM bundle size was not found; for scale, Rust DOM frameworks that ship *no* renderer are already 47-115 KB brotli). It additionally needs `'wasm-unsafe-eval'` and WebGL on the critical path.
- **Mobile verdict: possible, but not the low-risk choice.** Slint on iOS/Android only gained safe-area and keyboard-area handling in Feb 2026 and its docs give no accessibility statement for mobile. A chat app is dominated by platform-integration surface where native toolkits are strongest: text input (IME, autocorrect, dictation, emoji keyboard), VoiceOver/TalkBack, push notifications with inline reply, share sheets, photo pickers, passkeys (AuthenticationServices / Credential Manager), background behaviour, system text selection and link previews. With Slint each of these is either custom-drawn or bridged by hand in Swift/Kotlin anyway. One developer plus AI agents also benefits from SwiftUI/Compose's vastly larger corpus of examples.
- **Desktop**: Slint (or staying with the web client in a browser/PWA) is reasonable; 1.17's "desktop-ready" framing suggests even desktop was still maturing in mid-2026.
- **Licensing**: the royalty-free licence fits a proprietary or source-available product on desktop/mobile/web at no cost with attribution. If the product is to be open source under a permissive licence, note the nuance: binaries that include Slint are either GPLv3 as a combined work or use the royalty-free licence (with attribution), and downstream forks inherit that choice — a constraint that native SwiftUI/Compose does not impose.
- **Architecture that keeps options open**: sans-IO Rust core (section 11) + UniFFI bindings (0.33, pre-1.0 but used in production by Mozilla and Matrix [PK]) + thin native UI. The same core could later drive a Slint desktop UI directly in Rust with no binding layer — so choosing native mobile UI now does not foreclose Slint elsewhere.
- For the stated v1 scope (web first; iOS/Android later) nothing about Slint needs deciding for the MVP; the only MVP-relevant action is keeping the core UI-agnostic.

### Gaps
- No production chat-like (or comparable consumer mobile) application built with Slint was found; not finding one is weak evidence, not proof of absence (no dedicated showcase search was run).
- Slint WASM bundle size, startup time and IME behaviour for the Rust/winit web backend were not found.
- Slint's mobile accessibility (VoiceOver/TalkBack via AccessKit) status and any platform support-tier statement were not found in the pages read.
- Releases 1.18/1.19 notes were not read (only 1.15-1.17 snippets and the registry version).
- UniFFI maturity statements are prior knowledge.

---

## 13. Web security posture for the client (scope addition)

### Takeaway
A fully strict policy is achievable for this client with the recommended stack: static external JS/CSS only (no inline, no eval, no third-party origins), Trusted Types enforced (Baseline across engines since Feb 2026), Markdown rendered as DOM nodes rather than HTML, and the session held solely in a `__Host-` HttpOnly SameSite=Strict cookie that also authenticates the same-origin WebSocket — provided the server validates `Origin` on the handshake. The choices that weaken it are precisely the heavier options: WASM (needs `'wasm-unsafe-eval'`), runtime CSS-in-JS (needs inline styles), HTML-string Markdown pipelines (need a sanitizer), and a Service Worker (persistent, privileged code).

### Cited Findings
- **Trusted Types**: Chrome/Edge since 83 (May 2020); Safari 26 (released 2025-09-15); Firefox 148 (released 2026-02-24) enabled it by default — making Trusted Types Baseline Newly Available as of 2026-02-24 — [S] [Mozilla intent to ship](https://groups.google.com/a/mozilla.org/g/dev-platform/c/WA8vLAbvzB0), [S] [Firefox 148 release notes](https://developer.mozilla.org/Firefox/Releases/148), [S] [web.dev Baseline digest Feb 2026](https://web.dev/blog/baseline-digest-feb-2026), [S] [caniuse trusted-types](https://caniuse.com/trusted-types). (An older feature-explorer snapshot still shows "limited availability"; it predates these releases.)
- **Sanitizer API / `setHTML()`**: Chrome 146, Edge 146, Firefox 148; not in Safari; not Baseline — [S] [Chrome guide](https://developer.chrome.com/docs/modern-web-guidance/guides/security/sanitize-untrusted-html), [S] [Mozilla Hacks](https://hacks.mozilla.org/2026/02/goodbye-innerhtml-hello-sethtml-stronger-xss-protection-in-firefox-148/)
- **WASM and CSP**: WebAssembly compilation is blocked by a CSP without `'unsafe-eval'` or the narrower `'wasm-unsafe-eval'`; Chrome supports `'wasm-unsafe-eval'` since 97, Firefox since 102; WebKit added it (bug 235408) and a March 2025 WebKit bug about Safari rejecting it in extension contexts was later fixed — [S] [Mozilla bug 1740263](https://bugzilla.mozilla.org/show_bug.cgi?id=1740263), [S] [W3C webappsec list](https://lists.w3.org/Archives/Public/public-webappsec/2022May/0004.html), [S] [WebKit bug 290153](https://bugs.webkit.org/show_bug.cgi?id=290153), [S] [WebAssembly CSP proposal](https://github.com/WebAssembly/content-security-policy/blob/main/proposals/CSP.md)
- **Framework inline-style behaviour**: Svelte's built-in transitions historically injected inline styles requiring `style-src 'unsafe-inline'` (issue #6662); a later change made the injected `<style>` element start with a fixed string so a CSP hash can be used instead; `eslint-plugin-svelte` has a `no-inline-styles` rule "mainly useful when adding Content Security Policy" — [S] [sveltejs/svelte#6662](https://github.com/sveltejs/svelte/issues/6662), [S] [svelte PR 7800](https://redirect.github.com/sveltejs/svelte/pull/7800), [S] [eslint-plugin-svelte rule](https://sveltejs.github.io/eslint-plugin-svelte/rules/no-inline-styles) (these threads largely predate Svelte 5; current behaviour unverified)
- CSP governs inline `<style>` elements via `style-src-elem` and `style="..."` attributes via `style-src-attr`; inline styles need `'unsafe-inline'`, a nonce or a hash — [S] [MDN style-src](https://developer.mozilla.org/docs/Web/HTTP/Headers/Content-Security-Policy/style-src), [S] [MDN style-src-attr](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Content-Security-Policy/style-src-attr)
- **Cookie-authenticated WebSockets**: browsers attach cookies to the WebSocket handshake, which makes cookie-authenticated sockets exposed to Cross-Site WebSocket Hijacking — "essentially a CSRF vulnerability on the WebSocket handshake"; the protocol does not itself enforce `Origin`, so the server must check the handshake `Origin` header and reject untrusted origins; OWASP additionally recommends SameSite (Lax or Strict) cookies as defence in depth, and a per-connection unpredictable token is the other classic countermeasure — [S] [PortSwigger CSWSH](https://portswigger.net/web-security/websockets/cross-site-websocket-hijacking), [S] [OWASP WebSocket Security Cheat Sheet](https://cheatsheetseries.owasp.org/cheatsheets/WebSocket_Security_Cheat_Sheet), [S] [Christian Schneider on CSWSH](https://christian-schneider.net/CrossSiteWebSocketHijacking.html)
- Service-worker/Cache/IndexedDB persistence facts used below: SQLite-WASM `opfs*` VFSes other than sahpool require COOP/COEP headers — [R] [sqlite.org/wasm persistence](https://sqlite.org/wasm/doc/trunk/persistence.md); web.dev notes users and other code can read/modify stored data and apps must tolerate that — [R] [web.dev IndexedDB best practices](https://web.dev/articles/indexeddb-best-practices-app-state)
- Notion could not adopt cross-origin isolation (COOP/COEP) because of third-party scripts — a problem a zero-third-party app does not have — [R] [Notion blog](https://www.notion.com/blog/how-we-sped-up-notion-in-the-browser-with-wasm-sqlite)
- `__Host-` cookie prefix semantics (must be `Secure`, `Path=/`, no `Domain`, so it is host-locked and cannot be set by sibling subdomains or over HTTP) — [PK] [MDN Set-Cookie](https://developer.mozilla.org/en-US/docs/Web/HTTP/Reference/Headers/Set-Cookie) (the search run did not cover it)

### Inferences
**Target response headers for the embedded SPA** (design proposal; each directive should be asserted in E2E tests):
```
Content-Security-Policy:
  default-src 'none';
  script-src 'self';
  style-src 'self';
  img-src 'self' blob:;            (add data: only if needed)
  font-src 'self';                 (drop entirely with a system font stack)
  connect-src 'self';              (same-origin REST + WebSocket; list wss://host explicitly if a browser fails to match ws under 'self')
  worker-src 'self';  manifest-src 'self';
  base-uri 'none';  form-action 'self';  frame-ancestors 'none';  object-src 'none';
  require-trusted-types-for 'script';  trusted-types <policy-names-or-'none'>;
Cross-Origin-Opener-Policy: same-origin
Cross-Origin-Resource-Policy: same-origin
X-Content-Type-Options: nosniff
Referrer-Policy: no-referrer
Permissions-Policy: (deny everything not used)
Strict-Transport-Security: max-age=63072000; includeSubDomains
```
Because every asset is embedded in and served by the Rust binary, there are no third-party origins at all — the single biggest reduction in exposed surface, and it also means no nonce machinery is needed (static `'self'`-only policy; `index.html` stays a static cacheable file).

**What a no-inline policy implies per choice**
- *Vite output*: a production build emits external hashed module scripts and CSS files; `index.html` must contain no inline `<script>`/`<style>`. Things to check/disable: any inline theme-flash-prevention script (move it to a tiny external blocking script, or solve with CSS `color-scheme`/`light-dark()`), the module-preload polyfill and legacy plugin (not needed for evergreen targets), and inlined small assets as `data:` URIs (`build.assetsInlineLimit: 0` if `img-src`/`font-src` exclude `data:`) [PK — verify against Vite 8 docs].
- *Styling*: plain CSS files, Svelte scoped styles extracted to CSS, CSS Modules and Tailwind v4 all emit static stylesheets and work with `style-src 'self'`. Runtime CSS-in-JS (emotion/styled-components style) injects `<style>` elements and is incompatible without nonces/`'unsafe-inline'` — excluded.
- *Inline `style` usage by frameworks/libraries*: CSP blocks `style` *attributes* parsed from markup or set with `setAttribute('style', ...)`, but not properties set through the CSSOM (`el.style.setProperty(...)`) [PK — CSP3 behaviour; verify per browser]. So dynamic values (virtualiser offsets, auto-growing textarea height) are fine if the framework applies them via CSSOM: object/directive forms (`style={{...}}` in Solid/Preact, `style:prop` in Svelte) generally do; string `style="..."` in templates may be serialised as attributes. Safest convention: no `style` attributes in templates; use classes and CSS custom properties set via `style.setProperty`. Svelte transitions were the known historical offender (cited above; Svelte 5 status unverified) — prefer CSS transitions/Web Animations and enable the `no-inline-styles` lint.
- *Trusted Types and frameworks*: `require-trusted-types-for 'script'` blocks string assignment to `innerHTML` and similar sinks. Compile-to-DOM frameworks commonly create static templates by assigning compiler-generated HTML strings to a `<template>`'s `innerHTML` (Solid, Svelte 5) — a Trusted Types sink — so they need a named Trusted Types policy (ideally one provided by the framework, restricted to compile-time strings) listed in the `trusted-types` directive; Preact builds DOM with `createElement` and should run under `trusted-types 'none'` as long as `dangerouslySetInnerHTML` is never used; Lit has built-in Trusted Types support [all PK — **must be verified for the chosen framework's current version**; this is a real differentiator between candidates under the owner's security requirement]. Regardless of framework: lint-ban `innerHTML`, `outerHTML`, `insertAdjacentHTML`, `document.write`, `{@html}` (Svelte), `innerHTML=` (Solid), `dangerouslySetInnerHTML` (Preact), `eval`, `new Function`, and string arguments to `setTimeout`.
- *WASM*: any WASM module (Rust core, SQLite-WASM, Slint) requires adding `'wasm-unsafe-eval'` to `script-src`. It does not re-enable JS `eval`, but it lets any script that already runs on the origin compile arbitrary WASM, and it adds generated JS glue to audit. Staying WASM-free for the MVP keeps `script-src 'self'` exact. If WASM is added later, serve it same-origin with `application/wasm` and use `instantiateStreaming`.
- *Workers*: dedicated workers and the service worker are governed by `worker-src 'self'`; worker scripts get their own CSP from their own response headers, so the server must send the same strict CSP on every JS response, not just on `index.html`.

**Safe Markdown without `innerHTML`**: section 9's design (tokenizer -> typed AST -> framework-created elements and text nodes) means message content can only ever become text nodes and a fixed set of element types; URLs pass a scheme allow-list (`https:`, `http:`, `mailto:`) parsed with `new URL()`, rendered with `rel="noopener noreferrer"`; no user-controlled attribute names, no `style`, no `class` from content. With Trusted Types enforced, a regression that introduces an HTML sink fails loudly in every browser rather than silently creating XSS. The Sanitizer API is not usable as the sole mechanism (no Safari) and is unnecessary with this design. Also sanitise at the edges that are *not* HTML: bidi-override and zero-width characters in display names/links (spoofing), message length limits, and never interpolate content into CSS, URLs or `postMessage` targets.

**Subresource Integrity for embedded assets**: with a single origin serving both HTML and assets from one binary, SRI's classic benefit (detecting a compromised third-party CDN) does not apply — an attacker able to alter the JS can alter the HTML carrying the hashes. It still has modest value: (a) integrity on `<script type="module">`/`<link rel="modulepreload">`/stylesheets detects corruption by intermediaries or caches where TLS is terminated by a separate reverse proxy; (b) it documents intent and is nearly free to generate at build time. Dynamic `import()` chunks are not covered by tag-level SRI unless listed via modulepreload or an import-map `integrity` section [PK — browser support for import-map integrity unverified]. More valuable for this threat model: content-hashed immutable filenames, reproducible builds, a build manifest of asset hashes embedded in (and logged by) the binary, release signing of the binary itself, and `Integrity-Policy`/`require-sri-for` only if it proves widely supported [unverified].

**Service-worker risks** (trade-off against the warm-start benefit in section 3)
- A SW is long-lived privileged code that sits in front of every request in scope; if a malicious or buggy SW is ever installed (via XSS combined with a same-origin script that can act as a SW, or a bad release) it persists across reloads until replaced. Mitigations: serve exactly one SW script at a fixed root path, never serve user-controlled bytes with a JavaScript MIME type from the origin (uploads later must go to a separate origin or be served with `Content-Disposition: attachment` + `nosniff` + a sandboxing CSP), never send `Service-Worker-Allowed`, keep the SW tiny and dependency-free (precache manifest + cache-first for hashed assets, network-only for `/api` and the socket), serve the SW script with `Cache-Control: no-cache` so update checks always hit the server, and ship a kill-switch release path. `Clear-Site-Data: "cache", "storage"` on logout removes caches, IndexedDB and SW registrations.
- The SW must never cache authenticated API responses (shared-device leakage) — message data belongs only in the IDB cache, which is wiped on logout.
- If minimum exposed surface outranks offline start, the MVP can ship **without** a SW: immutable hashed assets + HTTP cache already give near-instant warm loads (one conditional request for `index.html`). The SW can be added later, measured against the 500 ms budget. This is the lower-risk default.
- Stale-client risk: SW/HTTP caching can keep a vulnerable client version alive; include a client build id in the WebSocket hello so the server can demand a reload below a minimum version.

**Session only in an HttpOnly `__Host-` SameSite=Strict cookie**
- Cookie: `Set-Cookie: __Host-session=<opaque random id>; Secure; HttpOnly; SameSite=Strict; Path=/` — opaque server-side session (revocable; nothing sensitive client-side), not a JWT. `__Host-` prevents sibling-subdomain cookie injection/fixation; `HttpOnly` keeps it away from any XSS; no token is ever placed in `localStorage`/IndexedDB/JS memory.
- *REST*: same-origin `fetch` sends the cookie automatically. CSRF defences in depth: SameSite=Strict, plus server-side rejection of state-changing requests whose `Origin`/`Sec-Fetch-Site` is not same-origin, plus accepting only `application/json` bodies. No CORS headers are emitted at all.
- *WebSocket*: the browser attaches the cookie to the same-origin handshake, so no token in the URL (which would leak into logs) and no first-message auth round trip. The server **must** validate `Origin` equals its own origin on the upgrade (CSWSH — cited above) and should reject handshakes lacking the cookie before allocating state. SameSite=Strict blocks cross-*site* handshakes from carrying the cookie, but SameSite is site-scoped, not origin-scoped: a sibling subdomain is same-site, hence the Origin check is the primary control and the app should live on its own registrable host or ensure no untrusted sibling subdomains exist. Sessions revoked mid-connection must close the socket server-side (the handshake is the only time the cookie is seen).
- *SameSite=Strict UX*: when a user arrives via an external link (email, another site) the top-level navigation carries no cookie, but the SPA shell is public static content; the app's own subsequent same-origin requests are same-site and do carry the cookie, so the user appears logged in without an interstitial. Only server-rendered authenticated pages would suffer from Strict; this design has none. Email-backup login links should be one-time tokens exchanged by a same-origin POST from the shell.
- *Workers / WASM*: `fetch` and `WebSocket` opened from same-origin dedicated workers, shared workers and the service worker carry the cookie under the same rules; WASM has no network or cookie access of its own and can only call the JS APIs it is handed — so neither a Worker-hosted sync layer nor a future Rust WASM core ever needs (or can read) the session secret. `navigator.credentials` (passkey ceremonies) is window-only, so login UI stays on the main thread [PK].
- *Native clients later* cannot rely on browser cookie semantics; they need a separate bearer credential kept in the OS keystore. Design the server's session model so both credential types map to the same session/device record with per-device revocation.
- *What HttpOnly does not solve*: XSS can still act as the user while the page is open (send messages, read the DOM and IndexedDB). Hence the layered controls above (no HTML sinks, Trusted Types, strict CSP, zero third-party code, minimal dependencies) and treating the local message cache as sensitive: wipe on logout, optional "don't keep history on this device" mode, and consider not persisting at all on shared/untrusted devices.

**Post-quantum note (owner's preference)**: for the web client, cryptographic agility lives in the browser's TLS stack and WebAuthn authenticators, not in app code. Hybrid ML-KEM key exchange in TLS 1.3 is offered by current major browsers if the server's TLS library enables it [PK — unverified this session; belongs to the server/transport research track]; passkey signature algorithms are constrained by what authenticators support (ES256/EdDSA today; PQ WebAuthn algorithms not generally deployed) [PK, unverified]. The client design should avoid any JS/WASM application-layer crypto in the MVP so there is nothing non-PQ to migrate.

### Gaps
- Trusted Types, `wasm-unsafe-eval`, Sanitizer API and CSWSH facts are snippet-level; no page was opened for them.
- Whether Solid 2.0, Svelte 5.6x and Preact 11 run cleanly under `require-trusted-types-for 'script'` (and which policy names they register), and whether Svelte 5 transitions still need inline styles, was **not verified** — test this in the framework spike before choosing.
- CSSOM-vs-attribute treatment of inline styles under `style-src` is prior knowledge; verify in Chromium, Firefox and Safari.
- Vite 8 specifics (inline preload polyfill, asset inlining defaults, SRI plugin availability, import-map integrity) not verified.
- `__Host-` prefix and SameSite=Strict behaviour on WebSocket handshakes were not covered by the search results; statements are prior knowledge (RFC 6265bis / MDN).
- Post-quantum TLS/WebAuthn status in browsers not researched here.
- No source was found on Safari's handling of `connect-src 'self'` for `wss:`.

---

## Cross-cutting summary of flags for the decision-maker

### Takeaway
The data supports a stack of: fine-grained framework (Svelte 5 as lowest-churn; Solid as fastest/smallest *if* 2.0's real bundle size and ecosystem readiness check out; Preact+signals as the React-shaped option and likely the cleanest under Trusted Types) + Vite 8 + plain external CSS + in-memory store persisted to IndexedDB via `idb` + single same-origin JSON WebSocket authenticated by a `__Host-` HttpOnly cookie + non-virtualised windowed list with `content-visibility` + custom AST-based Markdown renderer + Vitest browser mode and Playwright with explicit performance *and* security gates. WASM (Rust core, SQLite, Slint) and a Service Worker are deliberately kept off the MVP: each costs bytes on or near the first-render path and each weakens the otherwise exact strict-CSP posture.

### Cited Findings
- Illustrative first-render budget from measured component sizes: framework runtime ~5-12 KB (Preact 5.0 KB gzip; Svelte benchmark app 9.7 KB brotli; Solid 1.9 4.5 KB brotli / Solid 2 rc 20.3 KB brotli) + idb 1.5 KB + openapi-fetch 2.9 KB + optional virtualiser 3-10 KB — [R] [results.ts](https://raw.githubusercontent.com/krausest/js-framework-benchmark/master/webdriver-ts-results/src/results.ts), [R] [bundlephobia idb](https://bundlephobia.com/package/idb), [R] [bundlephobia openapi-fetch](https://bundlephobia.com/package/openapi-fetch), [R] [virtua README](https://raw.githubusercontent.com/inokawa/virtua/main/README.md)
- Items that would each consume a large slice of 150 KB and should be avoided or lazy-loaded: React 19 runtime (~50 KB brotli), Leptos/Yew (49-57 KB) or Dioxus (115 KB), Lexical (72 KB gzip), markdown-it (41 KB gzip), Dexie (31 KB gzip), SQLite WASM ("a few hundred kilobytes"), crypto-class Rust WASM cores (~150 KB gzip reported for one) — [R] [results.ts](https://raw.githubusercontent.com/krausest/js-framework-benchmark/master/webdriver-ts-results/src/results.ts), [R] [bundlephobia lexical](https://bundlephobia.com/package/lexical), [R] [markdown-it](https://bundlephobia.com/package/markdown-it), [R] [dexie](https://bundlephobia.com/package/dexie), [R] [Notion blog](https://www.notion.com/blog/how-we-sped-up-notion-in-the-browser-with-wasm-sqlite), [S] [vodozemac-wasm](https://www.pkgstats.com/pkg:@dtelecom/vodozemac-wasm)
- Slint's own docs do not recommend it for general-purpose web applications and state that accessibility is unavailable on the web — [R] [Slint docs: web](https://docs.slint.dev/latest/docs/slint/guide/platforms/web/)
- Every precedent found for a Rust core in the browser loads it asynchronously — [R] [Notion blog](https://www.notion.com/blog/how-we-sped-up-notion-in-the-browser-with-wasm-sqlite), [S] [matrix-sdk-crypto-wasm README](https://cdn.jsdelivr.net/npm/@matrix-org/matrix-sdk-crypto-wasm@18.0.0/README.md), [R] [1Password interview](https://syntax.fm/show/776/how-1password-uses-wasm-and-rust-for-local-first-dev-with-andrew-burkhart/transcript)

### Inferences
- With the recommended stack, runtime dependencies total roughly 15-30 KB compressed, so a realistic MVP is well under 60 KB; the 150 KB ceiling could be tightened (e.g. 80 KB hard / 60 KB target) to preserve headroom.
- How the owner's "shared Rust client library + native or Slint UI" direction maps onto the web: share the Rust **protocol crate** (types generated to TS) and a language-neutral conformance suite now; build the Rust client core sans-IO for iOS/Android (UniFFI + SwiftUI/Compose) and keep it wasm32-buildable; do not use Slint on the web; decide Slint only for a desktop app, if ever.
- Three cheap spikes remove the main uncertainties before committing: (1) the same "channel list + 100-message list + composer" screen in Svelte 5, Solid 2.0.5 and Preact 11+signals — record brotli size, warm start from IDB, keystroke/switch latency under 4x CPU throttle, **and whether it runs clean under the section-13 CSP with Trusted Types enforced**; (2) bottom-anchored prepend and `content-visibility` behaviour in stable Safari/iOS Safari; (3) the sans-IO Rust core skeleton compiled to WASM — size, instantiate time, boundary cost.
- Keep the web sync/store/protocol layer as framework-agnostic TypeScript modules so the UI framework choice stays reversible and the layer can later be swapped for the WASM core behind the same interface.

### Gaps
- No end-to-end measurement exists yet for any stated budget with any candidate stack; all budget-fit statements are projections from component sizes and microbenchmarks.
- Highest-impact unverified items: Solid 2.0.5 real bundle size; Trusted Types/strict-CSP compatibility of each candidate framework; size and startup of a Rust WASM core; Safari stable scroll anchoring; IndexedDB hydrate time on target devices; AI-agent proficiency per framework; Slint mobile accessibility status.
