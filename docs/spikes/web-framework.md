# Spike: web framework bake-off (Svelte 5, Solid 2, Preact 11)

Date: 2026-12-20 · Status: **provisional** (Playwright's browser builds on
an Apple M4 laptop; a mid-range laptop is only approximated by Chromium's 4x
CPU slowdown) · Code and raw data:
[`spikes/web-framework/`](../../spikes/web-framework/)

## Question

PROCESS §8 item 8 and §9 ask for the web framework to be chosen from Svelte
5, Solid and Preact with signals, by building the same channel screen in
each and measuring bundle size, warm start, channel switch and input
latency, and checking that each runs under the strict Content-Security-
Policy with Trusted Types that S-12 requires. The prior-art report's spike
table adds a warm start from IndexedDB and a CPU-throttled run.

## Answer

- **All three, and no framework at all, meet every client budget with a
  wide margin.** The largest first-render bundle is 18.7 KB brotli against
  P-WEB-1's 150 KB. Warm start to an interactive message list takes 15 to
  27 ms (55 ms with 4x CPU slowdown) against P-WEB-2's 500 ms. A cold load
  on a throttled 4G network with 4x CPU slowdown takes 611 to 695 ms
  against P-WEB-3's 1.5 s. Switching channel takes at most 12 ms at p95,
  even from IndexedDB under 4x slowdown, against P-ALL-1's 100 ms.
  Keystrokes, live messages and an optimistic send all finish within 2.6
  ms at p95 in every profile and reach the screen in the next frame
  (P-ALL-2).
- **Only Preact runs under S-12 as strictly as it can be written.** With
  Trusted Types required and no policy allowed (`trusted-types 'none'`),
  Preact and the plain-DOM baseline render in Chromium, Firefox and WebKit.
  Solid 2 and Svelte 5 build their DOM by cloning templates parsed from HTML
  strings, so both fail there in all three engines. Both work when the
  policy allows one named pass-through policy: Svelte creates
  `svelte-trusted-html` itself when it loads; Solid takes one from the app
  through `setTrustedTypesPolicy`.
- **All three engines now enforce Trusted Types.** The report's "where
  supported" in S-12 applies to every browser tested: Chromium 161,
  Firefox 162 and WebKit 27.2.
- **Size:** Preact 10.6 KB, Solid 16.5 KB, Svelte 18.3 KB of JavaScript
  (brotli), against 3.4 KB for the same screen without a framework. About
  3 KB of each is the shared data layer and harness.
- **Update cost differs, but stays far below a frame.** Preact re-renders
  the 100-row list through its virtual DOM and is the slowest at updates:
  a live message took 0.54 ms (Chromium) to 1.30 ms (Firefox), against 0.23
  to 0.56 ms for Solid and Svelte and 0.09 to 0.26 ms without a framework.
  Start-up and frame times do not separate the frameworks.
- **Solid 2 caught us out on the first attempt.** Solid 2 applies a
  setter's value when the batch flushes, so reading a signal right after
  setting it returns the old value. The first Solid version of the screen
  checked `current() === id` after `setCurrent(id)` and therefore never
  showed the list when switching back to a channel already in memory. The
  same pattern loses one of two live messages that arrive in one batch.
  The other frameworks did not need a workaround.
- **Memory:** 3.4 to 3.6 MiB of JavaScript heap after visiting all 50
  channels, against 2.65 MiB without a framework.

## The decision this feeds (not made here)

ADR 8 (web client framework and local cache). The measurements do not
decide it on speed; they decide it on S-12 and size:

| Option | Strictest S-12 | JS brotli | Slowest key, message or send update (p95, median over profiles, any engine) | Notes |
|---|---|---|---|---|
| Preact 11 + signals | yes | 10.6 KB | 2.3 ms | Virtual DOM; slowest updates, still under a frame |
| Solid 2 | needs a named pass-through policy | 16.5 KB | 1.3 ms | Deferred signal reads are a pitfall (above) |
| Svelte 5 | needs a named pass-through policy | 18.3 KB | 1.3 ms | Compiler; creates its policy itself at load |
| No framework | yes | 3.4 KB | 1.0 ms | Every screen hand-written; does not scale to the full client |

What a named policy costs: `trusted-types svelte-trusted-html` (or
`solid-templates`) lets that one policy turn any string into HTML without
checks. Svelte keeps the policy private to its runtime and uses it for its
compiled templates and for `{@html}`; Solid's is created by the app and
handed over. Either way, a Trusted Types bypass then reaches exactly as far
as that library's use of it, and no further. With `trusted-types 'none'` a
stray `innerHTML` anywhere in the client throws instead.

Leaning, for the ADR to confirm or reject: **Preact 11 with signals**,
because it is the only candidate that runs under `trusted-types 'none'`,
which keeps S-12's Trusted Types rule absolute, and it is the smallest. Its
slower updates stay within 2.6 ms at p95 in every engine and profile tested. Svelte 5 is
the fallback if the team prefers a compiler, with
`trusted-types svelte-trusted-html` written into S-12 as an explicit
exception. No edit to REQUIREMENTS §5 is proposed.

## Recommendations

1. **ADR 8:** choose from the table above; whichever is chosen, record the
   exact `trusted-types` directive in the ADR and in the threat model.
2. **S-12:** "Trusted Types where supported" can say "Trusted Types" now:
   all three engines enforce it. If the choice is Svelte or Solid, name the
   allowed policy in S-12.
3. **CI (walking skeleton):** keep this spike's CSP check as a test: load
   the built client under the production policy in all three engines and
   fail on any `securitypolicyviolation` event.
4. **If Solid is chosen:** a lint rule or code-review note against reading a
   signal right after setting it in the same handler.
5. **Rerun** on real Safari (macOS and iOS) and a real mid-range laptop;
   Playwright's WebKit is close to Safari but not the same build.

## Method

- **The screen** (identical markup in every app): a sidebar of 50 channels
  with unread badges, a header, a bounded window of 100 messages (author,
  time, body), and a composer with a character counter and a send button.
  Each app keeps its UI state in its own reactive primitives (Preact
  signals, Solid signals, Svelte runes, plain variables) and calls one
  shared, framework-neutral data layer: IndexedDB as the local cache, an
  in-memory window per visited channel, a cold-start snapshot from the
  server, and a live-message feed.
- **Data:** 50 channels × 100 messages in IndexedDB (5,000 messages, mean
  body about 85 characters). The cold-start snapshot is the channel list
  plus the open channel's 100 messages (12.5 KB of JSON).
- **Builds:** Vite 8.4.4 with identical settings for all apps (ES2022,
  minified, no module-preload polyfill, no inlined assets): svelte 5.62.0
  with @sveltejs/vite-plugin-svelte 7.3.3; solid-js and @solidjs/web 2.0.6
  with @solidjs/vite-plugin 3.0.1; preact 11.3.0 with @preact/signals
  2.12.0, compiled by Vite's own JSX transform. No app has inline script.
  Sizes are every JS and CSS file, compressed with brotli at quality 11.
- **Policies:** `default-src 'none'`, `script-src 'self'`,
  `style-src 'self'`, `connect-src 'self'`, `img-src 'self'`,
  `base-uri 'none'`, `form-action 'self'`, `frame-ancestors 'none'`,
  `require-trusted-types-for 'script'`, plus either `trusted-types 'none'`
  (strict) or `trusted-types svelte-trusted-html solid-templates` (named).
  COOP, COEP, CORP, `nosniff` and `no-referrer` on every response. Timing
  runs used the named policy so that all four apps run under Trusted Types.
- **Harness:** one script imported first by every app drives the page only
  through the DOM (clicks, input events, a live-message event) and watches
  the DOM for the expected result with a MutationObserver. "Update" is from
  the action to the DOM showing the result; "frame" is to the first frame
  after that (requestAnimationFrame, then a task). Start-up is from the
  start of navigation to the first frame showing the full message list.
- **Runs:** per fresh browser profile, a cold load (empty caches, snapshot
  from the server), seeding IndexedDB, five warm loads (HTTP cache and
  IndexedDB warm), then one full interaction run: 49 switches to channels
  not yet visited, 50 switches in memory, 200 keystrokes, 200 live messages
  into the open channel, 100 into other channels and 50 optimistic sends.
  Six profiles per app and configuration, apps in seeded random order.
  Interaction cells are medians over the six profiles of each profile's
  median and p95. A 4G configuration (Chromium, 4x CPU slowdown,
  9 Mbit/s down, 1.5 Mbit/s up, 150 ms round trip) ran one cold and three
  warm loads per profile. Memory: Chromium with forced garbage collection
  and precise heap figures after the full run, three profiles per app.
- **Environment:** Apple M4, 16 GB, macOS 27.2.1, on AC power; Node 26.13.1,
  Playwright 1.66.1 with Chromium 161.0.8219.4, Firefox 162.0.1 and WebKit
  27.2, headless, local server (no network latency except in the 4G run).

## Results

Size, first render (every JS and CSS file):

| App | JS brotli, KB | CSS brotli, KB | Total brotli, KB | JS gzip, KB | JS raw, KB |
|---|---|---|---|---|---|
| No framework | 3.4 | 0.4 | 3.9 | 3.9 | 8.8 |
| Preact 11 + signals | 10.6 | 0.4 | 11.1 | 11.7 | 29.5 |
| Solid 2 | 16.5 | 0.4 | 16.9 | 18.0 | 44.5 |
| Svelte 5 | 18.3 | 0.4 | 18.7 | 20.2 | 51.0 |

Content-Security-Policy and Trusted Types (the reported directives are what
the browser blocked):

| App | strict, Chromium | strict, Firefox | strict, WebKit | named, all three |
|---|---|---|---|---|
| No framework | renders | renders | renders | renders |
| Preact 11 + signals | renders | renders | renders | renders |
| Solid 2 | blocked (`require-trusted-types-for`, `trusted-types`) | blocked (same) | blocked (same) | renders |
| Svelte 5 | blocked (`trusted-types`) | blocked (same) | blocked (same) | renders |

Svelte fails as it loads, when creating its policy is refused. Solid fails
when it assigns a template string to `innerHTML`, after the app's attempt
to create a policy for it was refused.

Start-up, navigation start to the message list on screen, ms (median):

| App | Chromium cold | Chromium warm | Chromium 4x cold | Chromium 4x warm | Firefox cold | Firefox warm | WebKit cold | WebKit warm |
|---|---|---|---|---|---|---|---|---|
| No framework | 87 | 16 | 131 | 52 | 214 | 20 | 245 | 21 |
| Preact 11 + signals | 82 | 15 | 144 | 55 | 222 | 24 | 246 | 23 |
| Solid 2 | 92 | 21 | 138 | 54 | 231 | 27 | 262 | 25 |
| Svelte 5 | 86 | 15 | 136 | 55 | 230 | 26 | 244 | 24 |

Chromium with 4x CPU slowdown on a throttled 4G network, ms (median):

| App | Cold | Warm |
|---|---|---|
| No framework | 611 | 212 |
| Preact 11 + signals | 638 | 211 |
| Solid 2 | 661 | 214 |
| Svelte 5 | 695 | 210 |

Interaction, update time in ms (median / p95). Every action reached the
screen in the next frame in every configuration (frame p95 17.7 to 32.0 ms,
the same for all four apps within an engine, including the plain-DOM one,
so frame timing reflects the browser, not the framework).

Chromium:

| Action | No framework | Preact | Solid | Svelte |
|---|---|---|---|---|
| Switch, first visit (IndexedDB) | 1.28 / 2.34 | 1.89 / 3.95 | 1.46 / 3.21 | 1.49 / 3.38 |
| Switch, in memory | 0.31 / 0.80 | 0.80 / 1.52 | 0.46 / 0.98 | 0.56 / 1.40 |
| Keystroke | 0.07 / 0.09 | 0.15 / 0.24 | 0.16 / 0.20 | 0.17 / 0.23 |
| Live message, open channel | 0.09 / 0.12 | 0.54 / 0.78 | 0.23 / 0.30 | 0.28 / 0.45 |
| Live message, other channel | 0.05 / 0.08 | 0.35 / 0.42 | 0.12 / 0.19 | 0.16 / 0.23 |
| Optimistic send | 0.15 / 0.25 | 0.62 / 0.88 | 0.30 / 0.41 | 0.33 / 0.43 |

Chromium with 4x CPU slowdown:

| Action | No framework | Preact | Solid | Svelte |
|---|---|---|---|---|
| Switch, first visit (IndexedDB) | 4.43 / 7.23 | 6.49 / 11.18 | 5.07 / 9.59 | 5.49 / 9.34 |
| Switch, in memory | 1.19 / 1.74 | 2.78 / 3.94 | 1.85 / 2.78 | 2.32 / 3.16 |
| Keystroke | 0.03 / 0.80 | 0.06 / 0.89 | 0.06 / 0.91 | 0.08 / 0.95 |
| Live message, open channel | 0.05 / 0.88 | 0.85 / 1.46 | 0.12 / 1.08 | 0.45 / 1.11 |
| Live message, other channel | 0.02 / 0.56 | 0.13 / 1.04 | 0.06 / 0.88 | 0.07 / 0.96 |
| Optimistic send | 0.08 / 0.97 | 0.98 / 1.58 | 0.71 / 1.18 | 0.81 / 1.26 |

Firefox:

| Action | No framework | Preact | Solid | Svelte |
|---|---|---|---|---|
| Switch, first visit (IndexedDB) | 2.89 / 3.58 | 3.02 / 5.09 | 3.06 / 3.83 | 2.91 / 4.11 |
| Switch, in memory | 1.82 / 2.30 | 2.85 / 3.51 | 2.24 / 2.99 | 2.56 / 3.43 |
| Keystroke | 0.13 / 0.19 | 0.28 / 0.40 | 0.28 / 0.38 | 0.32 / 0.43 |
| Live message, open channel | 0.22 / 0.31 | 1.30 / 1.70 | 0.52 / 0.77 | 0.56 / 0.74 |
| Live message, other channel | 0.12 / 0.16 | 0.61 / 0.85 | 0.34 / 0.47 | 0.36 / 0.50 |
| Optimistic send | 0.32 / 0.42 | 1.57 / 2.26 | 0.75 / 1.28 | 0.78 / 1.17 |

WebKit:

| Action | No framework | Preact | Solid | Svelte |
|---|---|---|---|---|
| Switch, first visit (IndexedDB) | 5.02 / 5.83 | 5.85 / 7.79 | 5.54 / 7.49 | 5.97 / 8.21 |
| Switch, in memory | 0.88 / 1.92 | 1.29 / 3.07 | 1.03 / 2.21 | 1.25 / 2.52 |
| Keystroke | 0.16 / 0.21 | 0.28 / 0.34 | 0.28 / 0.36 | 0.37 / 0.48 |
| Live message, open channel | 0.26 / 0.33 | 1.09 / 1.28 | 0.48 / 0.59 | 0.56 / 0.69 |
| Live message, other channel | 0.12 / 0.18 | 0.46 / 0.57 | 0.23 / 0.34 | 0.28 / 0.46 |
| Optimistic send | 0.39 / 0.47 | 1.28 / 1.48 | 0.62 / 0.77 | 0.70 / 0.81 |

Memory after the full run (Chromium, forced GC, median of three):

| App | JS heap, MiB | DOM elements |
|---|---|---|
| No framework | 2.65 | 719 |
| Preact 11 + signals | 3.40 | 719 |
| Solid 2 | 3.37 | 719 |
| Svelte 5 | 3.60 | 719 |

## Not covered

- Real Safari on macOS and iOS; a real mid-range laptop and phone.
- A full client: routing, threads, search, emoji, settings. The screen here
  is the hot path only; the size gap between frameworks shrinks relative to
  application code as the client grows.
- Developer experience, ecosystem, testing tools and long-term maintenance;
  this spike measured, it did not survey.
- The Rust client core as WebAssembly (Q16) on top of any of these.
- Scrolling, prepend anchoring and long lists (the Safari scroll spike).
