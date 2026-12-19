# Spike: Rust client core as WebAssembly in the browser

Date: 2026-12-19 · Status: **provisional** (measured on an Apple M4 laptop
in Playwright's headless browser builds, not on the reference machine or a
mid-range device) · Code and raw data:
[`spikes/wasm-core/`](../../spikes/wasm-core/)

## Question

C-10 puts protocol, sync and cache logic in one shared Rust client library.
Q16 asks whether the web client should use that library as WebAssembly or
implement the same protocol in TypeScript, and lists what was known against
the WebAssembly option: extra bytes, a Content-Security-Policy relaxation
(`'wasm-unsafe-eval'`), binding code that may need `unsafe`, and async,
threading and storage that do not port directly. The prior-art report
estimated a serde-plus-sync core at 50 to 120 KB brotli, with no measurement
behind it. This spike measures those points on a small but complete core.

## Answer

- **Size: about 60 KB brotli more than TypeScript.** The core is 59.8 KB
  brotli as WebAssembly (205 KB raw) plus 2.6 KB of generated JS glue; the
  same core in TypeScript is 2.1 KB. That is inside the report's 50 to 120
  KB estimate, at its low end, and would take 42 % of P-WEB-1 (150 KB) if it
  sat on the first-render path. The wasm-bindgen floor (one exported
  function) is 6.8 KB.
- **Most of the bytes are serde, not chat logic.** About half of the code is
  JSON deserialisation; the derived `Deserialize` for the internally tagged
  `ServerEvent` enum alone is 50 KB raw, a quarter of the module. The core's
  own logic is a few KB.
- **Start-up stays far inside the budgets.** From module import to a first
  view of 2,500 cached messages took 13 to 15 ms cold with WebAssembly
  against 4 to 6 ms with TypeScript on this machine, and 40 ms against 12 ms
  in Chromium at 4× CPU throttling. Instantiating the module is only 2 to 6
  ms of that; most of the difference is parsing the first sync frame, which
  is 2 to 4 times slower in WebAssembly. P-WEB-2 allows 500 ms.
- **WebAssembly is slower at every operation measured, but every budget is
  met.** The live path (one new message, then rebuild the 100-message view)
  took 0.09 to 0.13 ms against 0.01 to 0.02 ms in TypeScript, 5 to 16 times
  slower; at 4× throttling, 0.39 ms against 0.05 ms. P-ALL-2 allows one
  frame (16 ms). The cost is at the boundary: handing a 100-message view to
  JavaScript is 13 to 33 times slower than building it in JavaScript,
  because it is serialised to JSON and parsed again.
- **Returning JS objects directly does not help.** serde-wasm-bindgen was as
  fast as JSON plus `JSON.parse` in Chromium and Firefox and slower in
  WebKit, is 3 KB larger, and pulls in seven more crates.
- **`'wasm-unsafe-eval'` is required in all three engines.** Under the S-12
  policy as written the module is refused in Chromium, Firefox and WebKit;
  the TypeScript core runs. WebKit refuses it without firing a
  `securitypolicyviolation` event, so CSP reporting would not show the
  failure there. With `'wasm-unsafe-eval'` added, Trusted Types enforced and
  cross-origin isolation on, 896 page loads produced no violation and no
  error: the generated glue uses no `eval`, `Function` or DOM sinks.
- **`#![forbid(unsafe_code)]` compiles in the binding crate, but proves
  nothing there.** wasm-bindgen 0.2.130's macros expand to 53 `unsafe`
  keywords and 25 `export_name` exports in this crate, and rustc does not
  report the `unsafe_code` lint inside code expanded from another crate's
  macro. A deliberate `unsafe` block in the same crate is refused. The lint
  therefore cannot be the evidence that a crate using such macros is free of
  `unsafe`; S-16's thin binding crate is still the right shape.
- **The sans-IO core ported without change.** The same crate built for
  `wasm32-unknown-unknown`, native macOS and `aarch64-apple-ios`; there was
  no async, thread or storage code to port. Storage itself (IndexedDB) was
  not part of this spike.
- **Two implementations drifted at once.** The first run of the TypeScript
  port disagreed with Rust on 101 of 4,964 conformance steps: JavaScript
  compares strings by UTF-16 code unit and Rust by code point, so a channel
  named with an emoji sorted differently in the sidebar. The conformance
  script caught it; without one it would have shipped.
- **Memory: 3.1 MiB against 1.9 MiB** for 4,500 messages of state in
  Chromium. WebAssembly linear memory includes parsing transients and never
  shrinks.

## Findings that need a decision or follow-up

1. **S-12 and C-10 conflict for the web client.** Using the shared core in
   the browser needs `'wasm-unsafe-eval'` in `script-src`, which S-12 as
   written does not allow. Either S-12 is amended (a human decision; the
   directive allows compiling WebAssembly, not JavaScript `eval`) or the web
   client implements the protocol in TypeScript, as C-11 already permits.
2. **WebKit gives no CSP report when it refuses WebAssembly.** If the policy
   is ever tightened by mistake, Safari users would get a broken client and
   the server no report. A start-up check that reports a failed instantiate
   would cover it.
3. **The internally tagged event enum is the largest single cost.**
   `#[serde(tag = "t")]` buffers each event before decoding it, which is
   both the biggest function and probably part of why parsing is slower. A
   different tagging scheme or a hand-written dispatcher was not tried; the
   protocol ADR should look at it if the web uses the core.
4. **The TypeScript core trusts the server's JSON.** The Rust core rejects
   events that do not match the protocol types; the TypeScript one does not
   check. If TypeScript is chosen, validation (generated from the protocol
   crate) belongs in its budget and was not measured here.
5. **4× throttling is a poor stand-in for slow hardware on short
   operations.** Chromium throttles by pausing the thread, so operations
   shorter than its time slice barely slow down (the TypeScript batch and
   view times did not move). Only the start-up and sync figures at 4× are
   meaningful; a real mid-range device is still needed for P-WEB-3 and
   P-ALL-2.
6. **Measured in Playwright WebKit, not Safari.** Stable Safari and iOS
   Safari were not run; enabling `safaridriver` needs the owner's machine
   settings.

## The decision this feeds (not made here)

For the client-architecture ADR (PROCESS §8 item 12) and a human to settle:

| Option | Measured cost | Other costs |
|---|---|---|
| TypeScript sync layer, Rust core kept `wasm32`-buildable in CI | 2.1 KB; fastest everywhere | The logic exists twice; drift is likely (it happened on the first run) and needs the conformance suite as a merge gate; validation of server input to add |
| Rust core as WebAssembly, loaded with the app | +60 KB brotli; about +10 ms to a first view cold on this machine (+28 ms at 4×); live path 0.1 ms | Needs `'wasm-unsafe-eval'` (amend S-12); one implementation; validation comes with serde |
| Rust core as WebAssembly, loaded after first render | Bytes off the first-render path | The first render then needs its own TypeScript reader of the cache, which brings back a second implementation of part of the logic |

No budget rules out either of the first two options. The choice is between
a policy relaxation plus 60 KB, and a second implementation kept honest by a
conformance suite. Leaning, for the ADR to confirm or reject: the
WebAssembly core loaded with the app, if the owner accepts amending S-12 for
`'wasm-unsafe-eval'`, because C-10's reason for a shared library (the
correctness-critical code exists once) held up as soon as a second copy was
written; otherwise the report's TypeScript default with the conformance
suite gating every change. No edit to REQUIREMENTS §5 is proposed.

## Recommendations

1. **Owner:** decide whether S-12 may allow `'wasm-unsafe-eval'`. That
   settles Q16 more than any number here.
2. **Protocol ADR:** keep IDs as decimal strings on the wire (64-bit IDs
   exceed JavaScript's safe integers), and measure the event-enum encoding
   for size before fixing it.
3. **If WebAssembly:** build with `opt-level = "z"`, fat LTO, `panic =
   "abort"`, and skip `wasm-opt` (it cut raw size 7 % and made brotli size
   slightly worse); return views as JSON strings, not through
   serde-wasm-bindgen; track the module's brotli size in CI; add a start-up
   check that reports a failed instantiate.
4. **Either way:** make the conformance script a first-class artefact of
   `crates/conformance`, run against every client implementation; it found
   a real divergence on its first run.
5. **`unsafe` / non-Rust exception ADR:** record that `forbid(unsafe_code)`
   does not see macro-expanded `unsafe`, and count the binding crates'
   expanded `unsafe` (and their dependencies: wasm-bindgen adds 141 `unsafe`
   keywords in four crates) in the CI footprint measure instead.
6. **Rerun** start-up and the live path on a mid-range laptop and phone, and
   in stable Safari and iOS Safari.

## Method

- **The core:** a sans-IO state machine (`crates/core`, 544 lines of Rust)
  over a protocol crate (264 lines) with 19 server event types and 3 client
  frames: the
  initial sync, history pages, message create/edit/delete, reactions,
  channel and membership changes, user and presence updates, typing, read
  markers, send acknowledgement and failure, and a forced resync. It keeps
  channels, users, messages, pending sends and read state; drops duplicate
  events from a resume by cursor (C-5); shows sends as pending at once and
  marks them failed (C-4); and builds the channel view (the newest messages
  with author names, reactions and send state) and the sidebar (unread
  counts). It has no I/O, clock, threads or async runtime. IDs are 64-bit and
  travel as decimal strings, because a JSON number loses precision above
  2^53 in JavaScript. Serialisation is serde with serde_json.
- **The TypeScript core:** the same behaviour in `ts/core.ts` (456 lines,
  types included),
  with messages in a sorted array and a map instead of a B-tree. It does not
  validate incoming events; the Rust core rejects anything that does not
  match the protocol types. Hand-written or schema-generated validation
  would add bytes and time to the TypeScript side; that was not measured.
- **Conformance:** a generated script of 4,964 steps (every event type and
  user action, duplicates from resumes, events for unknown channels, a
  resync, non-ASCII text and names) is replayed through the native Rust core
  and the TypeScript core, and the output of every step must be
  byte-identical.
- **WebAssembly builds:** Rust 1.98.0, `wasm32-unknown-unknown`,
  wasm-bindgen 0.2.130 (`--target web`), fat LTO, one codegen unit, `panic =
  abort`, name and producer sections removed, then binaryen 134 `wasm-opt`
  at the same level as rustc's `opt-level`. Variants: `opt-level` z, s and
  3, each with and without `wasm-opt`; and with the view returned either as
  a JSON string parsed by `JSON.parse` (`json-*`) or as JS objects built by
  serde-wasm-bindgen 0.6.5 (`swb-*`). The input frame always crosses as a
  string, as it arrives from the WebSocket. The TypeScript core is bundled
  and minified with esbuild 0.28.2. Sizes are brotli `-q 11` and gzip `-9`.
- **Browsers:** Chromium 161.0.8219.4, Firefox 162.0.1 and WebKit 27.2
  (Playwright 1.66.1 builds, headless), on macOS 27.2.1, Apple M4, 16 GB, on
  mains power. Chromium also ran with 4× CPU throttling as a rough stand-in
  for a mid-range laptop; that is an approximation, not a measurement of
  one.
- **Page and policy:** served from a local Node server with the S-12 policy
  (`default-src 'none'`, `script-src 'self'`, Trusted Types enforced with
  `require-trusted-types-for 'script'; trusted-types 'none'`, and so on;
  see `bench/server.mjs`), plus `'wasm-unsafe-eval'` for the main runs, and
  cross-origin isolated (COOP and COEP), which also gives the page
  fine-grained timers. Hashed assets are sent as immutable. Responses are
  not compressed, so network transfer and decompression are not in the
  timings.
- **Start-up:** the inputs are fetched first and not timed (in the product
  they would come from IndexedDB or the socket). Then: import the module;
  instantiate the WebAssembly (streaming compile); apply the sync frame of
  2,500 messages in 50 channels with 200 users (800 KB of JSON); build the
  first 100-message view and the sidebar. "Ready" is the sum. Each launch
  uses a fresh browser profile: its first load is cold (empty HTTP and code
  caches) and the next five are warm. 8 launches per browser and core.
- **Steady state:** one load per launch also runs, on the core from the
  start-up: the sync frame applied to 15 fresh cores (first 3 dropped as
  warm-up); the 100-message view built 500 times (first 100 dropped); 2,000
  single live messages, each followed by a rebuild of the 100-message view,
  which is the path every incoming message takes (first 200 dropped); and
  60 frames of 100 messages (first 10 dropped). Operations under a
  millisecond are timed in blocks of 20. Each cell is the median over 8
  launches of each launch's median.
- **Memory:** in Chromium with a forced garbage collection, the JS heap and
  the WebAssembly linear memory before the first core is created and after
  it holds the sync frame plus 2,000 live messages (4,500 messages).
- **Correctness of the comparison:** every full run hashes the final view
  of the busiest channel (8,050 messages) and the sidebar; all variants in
  all browsers must give the same hash.

## Results

#### Size (bytes in thousands; brotli -q 11, gzip -9)

| Build | WASM raw | WASM gzip | WASM brotli | JS glue brotli | Total brotli |
|---|---|---|---|---|---|
| hello-z | 13.0 | 5.9 | 5.1 | 1.8 | 6.8 |
| json-z-nowopt | 204.9 | 71.7 | 59.8 | 2.6 | 62.5 |
| json-z | 190.7 | 72.2 | 60.2 | 2.6 | 62.8 |
| json-s-nowopt | 236.0 | 75.2 | 61.4 | 2.6 | 64.1 |
| json-s | 224.5 | 75.3 | 61.1 | 2.6 | 63.8 |
| json-3-nowopt | 310.6 | 97.0 | 77.5 | 2.6 | 80.2 |
| json-3 | 286.4 | 98.4 | 78.0 | 2.6 | 80.7 |
| swb-z | 197.7 | 75.0 | 62.8 | 3.0 | 65.8 |
| swb-3 | 296.6 | 102.2 | 80.9 | 3.0 | 83.9 |
| ts (minified JS) | | | | 2.1 | 2.1 |

#### Start-up: time to a usable core, ms (median of 8 launches; warm = median of 40 loads)

| Browser | Core | Cold: import | Cold: instantiate | Cold: first sync | Cold: first view | Cold: ready | Cold: ready max | Warm: instantiate | Warm: ready |
|---|---|---|---|---|---|---|---|---|---|
| chromium | ts | 1.4 | 0.0 | 2.0 | 0.1 | 3.8 | 6.3 | 0.0 | 1.8 |
| chromium | json-z | 1.9 | 2.1 | 9.1 | 0.4 | 13.9 | 26.0 | 1.0 | 5.6 |
| chromium | json-3 | 1.6 | 1.9 | 8.4 | 0.5 | 12.6 | 26.2 | 1.0 | 4.8 |
| chromium | swb-z | 1.5 | 1.8 | 8.7 | 0.3 | 13.3 | 19.4 | 1.0 | 6.4 |
| chromium-4x | ts | 2.8 | 0.0 | 7.1 | 0.4 | 11.5 | 14.5 | 0.0 | 6.9 |
| chromium-4x | json-z | 2.7 | 4.1 | 30.0 | 1.6 | 39.9 | 43.0 | 2.7 | 20.9 |
| chromium-4x | json-3 | 2.5 | 5.2 | 27.8 | 2.0 | 37.6 | 41.9 | 2.8 | 17.0 |
| chromium-4x | swb-z | 2.7 | 4.6 | 31.1 | 1.2 | 41.1 | 44.1 | 2.7 | 21.1 |
| firefox | ts | 2.0 | 0.0 | 3.1 | 0.1 | 5.5 | 8.1 | 0.0 | 4.5 |
| firefox | json-z | 2.0 | 5.4 | 7.5 | 0.2 | 15.3 | 17.7 | 3.5 | 12.4 |
| firefox | json-3 | 2.0 | 5.7 | 5.0 | 0.2 | 13.4 | 15.4 | 4.6 | 11.1 |
| firefox | swb-z | 2.0 | 4.0 | 7.8 | 0.3 | 14.5 | 15.3 | 3.2 | 12.7 |
| webkit | ts | 2.2 | 0.0 | 2.6 | 0.2 | 5.6 | 7.6 | 0.0 | 1.5 |
| webkit | json-z | 2.7 | 3.8 | 7.8 | 0.4 | 15.1 | 49.0 | 0.7 | 8.1 |
| webkit | json-3 | 2.4 | 3.6 | 7.6 | 0.4 | 14.9 | 27.6 | 0.7 | 7.4 |
| webkit | swb-z | 3.1 | 7.2 | 10.8 | 1.3 | 23.1 | 38.0 | 0.7 | 8.1 |

#### Steady state, ms per operation (median of per-launch medians; range of those medians)

| Browser | Core | Sync frame, 2,500 messages | Frame of 100 messages | View of 100 messages | One live message + view |
|---|---|---|---|---|---|
| chromium | ts | 0.853 (0.790–0.980) | 0.043 (0.040–0.045) | 0.002 (0.002–0.004) | 0.013 (0.012–0.018) |
| chromium | json-z | 3.37 (3.28–3.63) | 0.150 (0.145–0.170) | 0.041 (0.040–0.046) | 0.098 (0.096–0.108) |
| chromium | json-3 | 2.78 (2.74–2.86) | 0.120 (0.115–0.250) | 0.029 (0.029–0.034) | 0.062 (0.062–0.064) |
| chromium | swb-z | 3.32 (3.22–3.53) | 0.150 (0.145–0.150) | 0.040 (0.038–0.041) | 0.096 (0.093–0.098) |
| chromium-4x | ts | 3.38 (3.26–3.77) | 0.045 (0.040–0.050) | 0.002 (0.002–0.002) | 0.047 (0.044–0.051) |
| chromium-4x | json-z | 13.14 (12.71–13.82) | 0.625 (0.605–0.710) | 0.167 (0.160–0.169) | 0.388 (0.377–0.411) |
| chromium-4x | json-3 | 11.03 (10.30–11.49) | 0.527 (0.460–0.555) | 0.119 (0.113–0.122) | 0.252 (0.243–0.263) |
| chromium-4x | swb-z | 13.00 (12.54–13.79) | 0.625 (0.590–0.765) | 0.169 (0.155–0.181) | 0.389 (0.366–0.397) |
| firefox | ts | 1.37 (1.30–2.40) | 0.080 (0.060–0.080) | 0.002 (0.001–0.002) | 0.015 (0.013–0.017) |
| firefox | json-z | 3.21 (3.10–3.50) | 0.160 (0.160–0.160) | 0.065 (0.064–0.069) | 0.129 (0.125–0.133) |
| firefox | json-3 | 2.63 (2.60–2.76) | 0.140 (0.120–0.280) | 0.054 (0.053–0.055) | 0.099 (0.097–0.103) |
| firefox | swb-z | 3.24 (3.14–3.42) | 0.160 (0.160–0.160) | 0.060 (0.058–0.061) | 0.128 (0.125–0.134) |
| webkit | ts | 0.800 (0.740–0.860) | 0.040 (0.040–0.040) | 0.003 (0.003–0.003) | 0.008 (0.007–0.008) |
| webkit | json-z | 2.57 (2.48–2.66) | 0.130 (0.120–0.140) | 0.038 (0.037–0.040) | 0.094 (0.090–0.096) |
| webkit | json-3 | 2.08 (2.00–2.20) | 0.110 (0.100–0.120) | 0.026 (0.026–0.027) | 0.063 (0.060–0.066) |
| webkit | swb-z | 2.60 (2.50–2.76) | 0.130 (0.120–0.140) | 0.057 (0.055–0.060) | 0.127 (0.121–0.130) |

#### WASM time as a multiple of TypeScript (medians)

| Browser | Operation | json-z | json-3 | swb-z |
|---|---|---|---|---|
| chromium | sync_2500 | 4.0× | 3.3× | 3.9× |
| chromium | batch_100 | 3.5× | 2.8× | 3.5× |
| chromium | view_100 | 23.4× | 16.6× | 23.1× |
| chromium | live_1_plus_view | 7.8× | 5.0× | 7.6× |
| chromium-4x | sync_2500 | 3.9× | 3.3× | 3.9× |
| chromium-4x | batch_100 | 13.9× | 11.7× | 13.9× |
| chromium-4x | view_100 | 88.9× | 63.7× | 90.3× |
| chromium-4x | live_1_plus_view | 8.3× | 5.4× | 8.3× |
| firefox | sync_2500 | 2.3× | 1.9× | 2.4× |
| firefox | batch_100 | 2.0× | 1.7× | 2.0× |
| firefox | view_100 | 32.5× | 27.0× | 30.0× |
| firefox | live_1_plus_view | 8.6× | 6.6× | 8.5× |
| webkit | sync_2500 | 3.2× | 2.6× | 3.2× |
| webkit | batch_100 | 3.2× | 2.8× | 3.2× |
| webkit | view_100 | 12.7× | 8.7× | 19.0× |
| webkit | live_1_plus_view | 11.8× | 7.9× | 15.9× |

#### Memory after the sync frame and 2,000 live messages (Chromium, 4,500 messages held)

| Core | JS heap growth, MiB | WASM linear memory growth, MiB | Total, MiB |
|---|---|---|---|
| ts | 1.90 | 0.00 | 1.90 |
| json-z | 0.07 | 3.06 | 3.13 |
| swb-z | 0.07 | 3.06 | 3.14 |

#### Strict policy without 'wasm-unsafe-eval'

| Browser | Core | Result | Violation event |
|---|---|---|---|
| chromium | ts | runs | none |
| chromium | json-z | blocked: CompileError: WebAssembly.instantiateStreaming(): Compiling or instantiating WebAssembly m | script-src |
| firefox | ts | runs | none |
| firefox | json-z | blocked: __wbg_load@/b/pkg/json-z/web_core.js:360:42 | script-src |
| webkit | ts | runs | none |
| webkit | json-z | blocked: instantiateStreaming@[native code] | none |

#### Checks

- Page loads: 896; errors: 0; CSP/Trusted Types violations: 0
- Distinct final-state digests across all full runs: 1 ['8047f4c2250b4daf']
- crossOriginIsolated values seen: ['True']
- chromium: Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) HeadlessChrome/161.0.8219.4 Safari/537.36
- chromium-4x: Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) HeadlessChrome/161.0.8219.4 Safari/537.36
- firefox: Mozilla/5.0 (Macintosh; Intel Mac OS X 10.15; rv:162.0) Gecko/20100101 Firefox/162.0
- webkit: Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/27.2 Safari/605.1.15
