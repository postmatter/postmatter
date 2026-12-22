# 0009. Web client core

- **Status:** Proposed
- **Date:** 2026-12-22
- **Requirements:** C-3 … C-6, C-10, C-11, S-3, S-12, S-16, P-WEB-1 … P-WEB-3,
  P-ALL-2, P-ALL-4
- **PROCESS §8 item:** 12 (answers Q16)
- **Supersedes / related:** ADR 0002, 0003, 0004, 0008

## Context

- **Conflict:** C-10 wants sync and cache logic to exist once. In a browser
  that needs `'wasm-unsafe-eval'` in the Content-Security-Policy (CSP). S-12
  asks for a "strict" policy without saying whether this is allowed.
- [Spike](../spikes/wasm-core.md) (provisional, laptop): WebAssembly costs
  62.5 KB brotli against 2.1 KB for TypeScript, and 13–15 ms against 4–6 ms
  to a cold first view. Both fit the budgets.
- The TypeScript copy disagreed with Rust on 101 of 4,964 steps in its first
  run, and did not validate input. IndexedDB was not measured.

## Options considered

| Option | For | Against |
|---|---|---|
| A. Rust core as WebAssembly, in the page | One implementation; validates input | CSP relaxation; 60 KB |
| B. TypeScript core (prior-art default) | Exact CSP; smallest; fastest | Correctness-critical code exists twice |
| C. As A, in a worker with its own CSP | Page's `script-src` stays exact | Extra delay, not measured; page needs a Trusted Types policy to start a worker |
| D. As A, loaded after first render | Bytes off the first render | Needs a second cache reader in TypeScript |

## Decision

Option A, **if the owner accepts the CSP change**. It gives little to an
attacker who cannot already run script. A second sync implementation is a
lasting source of bugs, including security bugs in cache deletion.

### CSP question for the owner

May `script-src` become `'self' 'wasm-unsafe-eval'`?

- **It permits** script already running in the page to compile WebAssembly
  from any bytes. Neither CSP nor Trusted Types can limit it to our module.
- **It does not permit** `eval`, `Function`, inline script or other origins. A
  module can call only the functions that script passes to it.
- **An attacker** must run script first, and can then already act as the user.
  They also gain the WebAssembly compiler as a target for a sandbox escape.
- **Yes** (proposed): S-12 is amended to allow exactly this expression.
- **Only in a worker:** option C, once its delay is measured.
- **No:** option B; S-12 is unchanged and C-11 allows it. The TypeScript core
  keeps the boundary below, validates input with generated code, and must pass
  the conformance script to merge.
- Until the answer, no web core code is written; UI work can start.

### Boundary

- `client-core` has no I/O, clock, randomness or async runtime.
- **In:** socket frames, HTTP results, cache rows, user commands, timer events,
  the time, random values. **Out:** effects (send, request, write cache, set
  timer) and the IDs of changed views, which the UI then requests.
- Everything crosses as JSON strings. Only one TypeScript module calls the core.
- **Stays in TypeScript:** UI, socket, `fetch`, IndexedDB, passkeys, files.
- **Storage:** the core decides what to cache. It emits rows, deletions and
  cursor as one effect, which TypeScript applies in one IndexedDB transaction.
  Schema and sharing between tabs belong to the local cache ADR.

### Loading and failure

- The HTML preloads the module. TypeScript then starts the core, reads the
  cache and opens the socket in parallel. Socket frames wait for cached rows.
- The first message list is the core's view of cached rows.
- If the module cannot start, the page shows an error. There is no fallback.
- After a panic, a new instance starts from the cache. A second within 60 s
  clears cached rows but keeps unsent messages; a third shows the error.

### Binding crate and size gate

- `crates/client-core-web` holds only wasm-bindgen exports that convert
  arguments and call `client-core`, which must not depend on wasm-bindgen.
- It keeps `#![forbid(unsafe_code)]`, but the lint does not see macro output:
  53 `unsafe` keywords in the spike. S-16 permits this; ADR 0004 counts it.
- Module plus glue: at most **80 KB** brotli for all of v1 (proposed). It
  counts towards P-WEB-1, although that names only JS and CSS. CI fails on
  growth unless the PR updates the stored size.

## Consequences

- **Performance:** with the framework spike's Preact page (11.1 KB) the total
  is about 74 KB of P-WEB-1's 150 KB (calculated). Memory was 3.1 MiB against
  1.9 MiB, and WebAssembly memory never shrinks (P-ALL-4).
- **Dependencies:** wasm-bindgen, to generate the bindings: 141 `unsafe`
  keywords in four crates. Its command-line tool is pinned to the same version.
- **Reversibility:** moderate; A, B and C share the boundary.

## Security considerations

- **Untrusted input (S-3):** the core rejects malformed frames. A message that
  makes it panic could disable every reader's client, hence the restart rule.
- **Session (S-10):** the core never sees the token. Sign-out reloads the page.
- **Residual risk (acceptance proposed):** the CSP relaxation above.

## Verification

- **Conformance script** in `crates/conformance`, run on native Rust and
  through the real glue in Chromium, Firefox and WebKit, with byte-identical
  output. Expected results for C-3 … C-6 are written by hand.
- **CSP test (S-12):** the built client runs under production headers in all
  three engines without violations; `eval` and `Function` stay blocked.
- **Fuzzing (T-10):** no frame, HTTP result or cache row causes a panic.
  Failure tests cover a blocked module and one, two and three panics.
- **Budgets:** P-WEB-1 … P-WEB-3 and P-ALL-2 in the walking skeleton with
  IndexedDB, then on a mid-range laptop, a phone and stable Safari.

## Open questions

- **Owner:** the CSP question above. Proposed answer: yes.

## References

[Web framework spike](../spikes/web-framework.md),
[CSP Level 3](https://www.w3.org/TR/CSP3/),
[prior-art report](../../reports/Rust%20team%20chat%20prior%20art.md)
