# 0008. Web client framework

- **Status:** Proposed
- **Date:** 2026-12-22
- **Requirements:** S-3, S-6, S-12, S-17, P-WEB-1 … 3, P-ALL-1 … 3, P-SRV-10,
  UI-1 … UI-4, C-1, C-6, C-8, C-9, F-MSG-1, F-NOTIF-2, O-1
- **PROCESS §8 item:** 8, framework half (the local cache gets its own ADR)
- **Supersedes / related:** ADR 0010 (service worker); `script-src` depends on
  ADR 0009

## Context

- All candidates meet the client budgets by far, so speed does not decide
  ([web spike](../spikes/web-framework.md), measured provisional). Solid and
  Svelte need a Trusted Types policy that turns any string into HTML.
- Preact 11 is stable since 2026-09-30 (11.3.0 on 2026-12-05), so it is young.
- Not shown: real Safari or mid-range devices, a full client, maintainability.
- Tension: `trusted-types 'none'` also blocks service workers. v1 needs one, to
  open the client offline (C-6), for notifications in Chrome on Android even
  with a tab open (F-NOTIF-2) and for Web Push (ADR 0010). The MVP does not.

## Options considered

| Option (JavaScript, brotli, measured) | For | Against |
|---|---|---|
| A. Preact 11 + signals (10.6 KB) | Runs under `trusted-types 'none'`; never needs an HTML policy | Slowest updates (≤ 2.6 ms p95); new major version |
| B. Svelte 5, prior-art default (18.3 KB) | Fast updates; low churn | Needs an HTML policy |
| C. Solid 2 (16.5 KB) | Fast updates | Needs an HTML policy; deferred signal reads caused a spike bug |
| D. No framework (3.4 KB) | Strict policy; no dependency | Every screen of v1 hand-written |

## Decision

Option A: for all of v1, no Trusted Types policy exists that can turn a string
into HTML. Sync and cache code
must not import Preact, so the UI stays replaceable.

### Browser policy

For the MVP:

```text
default-src 'none'; script-src 'self'; style-src 'self'; connect-src 'self';
img-src 'self' blob:; manifest-src 'self'; base-uri 'none'; form-action 'none';
frame-ancestors 'none'; require-trusted-types-for 'script'; trusted-types 'none'
```

- **If ADR 0009 picks TypeScript:** exactly this. **If WebAssembly:**
  `script-src 'self' 'wasm-unsafe-eval'` and no other change, with the module on
  the main thread. If the owner allows it only in a worker, the page also needs
  the worker policy below from the start.
- `blob:` is for image previews before upload. No CSP report endpoint (S-17).
- Also: `nosniff`, `Referrer-Policy: no-referrer`, COOP and CORP `same-origin`,
  COEP `require-corp`, Permissions-Policy denying all but ADR 0005's needs.
- **From the milestone that adds the service worker:** `worker-src 'self'` and
  `trusted-types sw-url` replace `trusted-types 'none'`. That policy returns one
  constant script URL and has no `createHTML`, so HTML strings stay blocked.
  What the service worker caches and does is left to the local cache ADR.

### Build, packages, embedding and styling

- Vite with its own JSX transform (no Babel preset); nothing is inlined.
- Direct packages: `preact`, `@preact/signals`, `vite`, `typescript`, and for
  tests `@playwright/test`, `@axe-core/playwright`. CI fails on any other.
- `.npmrc`: `ignore-scripts=true`, `allow-git=none`, `save-exact=true`,
  `min-release-age=7` (days; a PR may exempt a security fix). The lockfile is
  committed; CI pins Node and checks advisories, signatures and licences (S-6).
- The server's `build.rs` turns the built files into `include_bytes!` entries,
  each plain and as brotli. The
  web build writes the brotli files with Node's own zlib. No new crate, no file read at run time; a release
  build without the client fails. Proposed cap: 2 MB of P-SRV-10.
- Hashed files are `immutable`, `index.html` is `no-cache`. A tab missing a file
  after an upgrade reloads once, keeping drafts and unsent messages; if the
  file is still missing it shows an error.
- Client routes live in the URL fragment, so the server has one shell route.
- Styling: plain CSS and CSS Modules (part of Vite), system fonts. `tokens.css`
  holds type scale, spacing (`rem`) and colours as custom properties; CI rejects
  colour literals elsewhere. Themes follow the system, with a user override.

### Untrusted Markdown

- The client core (ADR 0009) parses the F-MSG-1 subset into a typed tree; one
  `switch` maps node types to fixed elements. Tag names, attribute names and
  props objects never come from message data. Raw HTML shows as text.
- Links: `https:`, `http:`, `mailto:` only, with `rel="noopener noreferrer"`.
  Proposed bounds: depth 8, 2,000 nodes; beyond them, plain text. Bounds and
  schemes live in the core, so every client shows the same (C-2), and parsing
  time is linear in the message length (S-3).
- API data is validated at run time before rendering: an object in place of a string
  once became an element in Preact ([CVE-2026-22028](https://github.com/advisories/GHSA-36hm-qxxp-pg3m), fixed).

### Message list

- A bounded window (proposed: 300 rows), without virtualisation or
  `content-visibility` ([scroll spike](../spikes/safari-scroll.md)).
- `overflow-anchor` stays on; Safari has it, contrary to the prior-art report.
  No engine anchors at the very top, so after each update the list corrects
  `scrollTop` by however far the first visible row still moved, except when the
  list is following the newest message.

## Consequences

- **Performance:** P-WEB-1 is gated on the real build; P-ALL-3 is unmeasured.
- **Dependencies:** 3 runtime and 23 development packages on macOS (counted),
  some native. Playwright also downloads browsers outside the lockfile. None reach the server. Menus and pickers are our own components.
- **Reversibility:** medium; only the UI is rewritten. Revisit if Preact 11
  stalls or real devices miss P-ALL-2. Fallback: Svelte 5 with its policy.

## Security considerations

- **Malicious member:** must get past the typed tree, Trusted Types and
  `script-src`. The attachments ADR must stop files running as pages (S-12).
- **Exposed surface (S-17):** the shell and a fixed file table (ADR 0007).
- **Residual risks (acceptance proposed):** a compromised build package can
  alter the client; hashed file names let outsiders recognise its version.

## Verification

- End-to-end in Chromium, Firefox and WebKit: exact headers, no
  `securitypolicyviolation` event, `innerHTML` throws, hostile Markdown is
  inert (S-3, S-12), scroll spike scenarios drift at most 1 px.
- CI rejects HTML sinks and `createPolicy` in source; the parser is fuzzed.
- axe: no WCAG 2.2 AA violation, both themes; keyboard-only runs; 320 px width.
- Two clean builds match (S-6). By hand: VoiceOver, NVDA, Safari, iPhone touch.

## Open questions

- Accept Preact 11 this soon after release? Proposed: yes. Owner: owner.
- Drop "where supported" from S-12's Trusted Types? Proposed: yes, and require
  that no policy can create HTML. Owner: owner.
- Hashed file names reveal the client version, while S-17 hides the server's.
  Accept? Proposed: yes, any public client can be recognised. Owner: owner.

## References

- [Preact releases](https://github.com/preactjs/preact/releases)
