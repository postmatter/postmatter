# 0003. API style, spec generation and HTTP framework

- **Status:** Proposed
- **Date:** 2026-12-22
- **Requirements:** O-12, S-2 … S-4, S-16, S-17, S-19, T-2, T-3, F-MSG-5, P-SRV-7
- **PROCESS §8 item:** 7 and 10
- **Supersedes / related:** none; ADR 0002 (sync), 0007 (surface), 0009 (web core)

## Context

- S-2 wants an endpoint without an authorisation rule to fail the build. No framework below does
  this, so we need our own layer.
- T-2 calls the spec the source of truth; PROCESS §4 says `crates/protocol`. Both hold if the spec
  is generated and never edited.
- Conflict: PROCESS §7 has the server declare its minimum client level; S-17 hides the server
  version from unauthenticated clients.

## Options considered

| Option | For | Against |
|---|---|---|
| **Framework:** A. axum 0.8.9 | 16 KiB per idle WebSocket with a 4 KiB read buffer (measured, provisional) | No authorisation or spec support; 138 KiB with default buffers |
| B. actix-web 4.24 | Mature, active | Own HTTP stack and runtime layer; WebSocket cost not measured |
| C. dropshot 0.18 | Typed endpoints with a built-in spec | OpenAPI 3.0.3 only; always pulls in rustls; no hook that runs on every request |
| **Spec:** D. utoipa 6.0 | OpenAPI 3.1 and 3.2 | Route annotations repeat the types; 4 crates in the server binary |
| E. aide 0.15 | Reads axum handlers | Tied to schemars 0.9; next version is alpha |
| F. schemars 1.2 plus our own small assembler | One derive for REST and events; native JSON Schema 2020-12 | We maintain the assembler |

## Decision

Options A and F: one endpoint definition gives both the S-2 guarantee and the spec.

### Endpoints and authorisation

- Each endpoint is a type in `crates/protocol` implementing `Endpoint`: method, path, `Access`,
  `Request`, `Response`. `Access` has no default, so leaving it out does not compile (prototyped).
- One server module turns an `Endpoint` and a handler into a route. It checks the rule before
  reading the body, then passes the handler a proof value only it can create. Writes check again
  inside their transaction.
- Rules: `Public`, `Session`, `Visible` (filtered results), `Member`, `Author`, `Admin`, `Owner`.
- Clippy `disallowed-types` bans `axum::Router` outside that module. Each server event maps to its
  audience in a `match` without a wildcard, so a new event without an audience does not compile.

### API style and limits

- JSON over HTTP under `/v1`, with plural nouns. `GET` never changes state; `PATCH` leaves absent
  fields unchanged. IDs are strings; times are integer milliseconds since 1970 UTC.
- The server rejects unknown request fields. Clients ignore unknown fields, events and enum values.
- Errors are RFC 9457 `application/problem+json` with `status`, `title`, a stable `code` and a
  random `request_id`. Framework errors are converted.
- 401 means no session, also for unknown `/v1` paths. Hidden and missing objects give the same 404.
  403 is only for objects the user can see.
- Pages are `{items, has_before, has_after}`. Message lists take `before`, `after` or `around`;
  other lists take an opaque `cursor`. `limit` defaults to 50; over 100 is an error. No offsets.
- Proposed limits: headers 16 KiB within 10 s (through hyper-util, as `axum::serve` 0.8 cannot set
  this); JSON bodies 64 KiB within 10 s, `application/json` only; handlers 30 s; responses closed
  after 60 s without progress. ADR 0002 sets the WebSocket limits.
- Uploads stream a raw body up to the F-FILE-6 limit: 30 s without data, 15 min per 25 MB at most.

### Spec and generated types

- A generator writes two committed OpenAPI **3.1** files; CI fails if they are stale.
  `spec/openapi.json` is the HTTP API, with each rule as `x-access`. `spec/events.json` has one
  labelled entry per WebSocket message type: server messages as responses, client messages as
  requests. Newtypes enforce limits such as text length and write them to the schema.
- Rust clients use `crates/protocol` directly. TypeScript types, if ADR 0009 needs them, come from
  openapi-typescript 7.13.

### Compatibility (O-12)

- A client works with every server released up to **365 days** after it. `/v1` only grows; a removal
  needs `deprecated` and an `x-sunset` date at least 365 days ahead, and client releases stop using
  the part once it is deprecated. Any other break needs `/v2`.
- Clients send an integer level in `Postmatter-Level`, raised by each spec change, and use a feature
  only if the server's level has it. Below the minimum they get `client_too_old`. Only signed-in
  clients see the server's level range, which settles the conflict above.
- CI runs oasdiff 1.46 against `main` with the 365-day rule, and with
  `response-optional-property-removed` raised to an error. oasdiff misses a variant removed from a
  `oneOf`, so the generator rejects `oneOf`. Response enums are open (`anyOf` with `string`).

## Consequences

- **Protocol:** variants inside a response are optional fields plus an open `kind`, not tagged
  unions. TypeScript sees open enums as `string`.
- **Performance, dependencies:** the WebSocket read buffer is always set explicitly, and the walking
  skeleton gates memory per connection (P-SRV-7). axum alone brings 31 crates (measured, stand-in
  tree). schemars, oasdiff and openapi-typescript stay out of the server binary.
- **Reversibility:** the framework is behind one module; paths and errors are fixed by shipped
  clients.

## Security considerations

- **Exposed surface (S-17):** no new routes; the spec is not served. CI checks `Public` endpoints
  against the allow-list of ADR 0007 and lists changed rules in the PR; oasdiff ignores `x-access`.
- **Leaks:** errors hold no internal text; details are logged under `request_id`. `has_before` and
  `has_after` count visible rows only. The owner may cut the 365 days short for a security fix.
- **Residual risk (acceptance proposed):** the build proves that a rule ran, not that it is the
  right one or that the handler filters correctly. Only tests and review catch that.

## Verification

- Compile-fail tests for S-2; limit tests with slow senders and stalled readers (S-3, S-4).
- The authorisation matrix fails for any endpoint or event without a case, and registered routes
  must equal the endpoint list (S-2, S-19).
- A fixed set of breaking and additive spec edits tests the oasdiff settings; 16 edits gave the
  expected result in a prototype (O-12).
- The oldest supported release's conformance suite runs against the new server (O-12, T-3).
  Schemathesis runs against `openapi.json` (T-2).

## Open questions

- Is 365 days right, and does it also cover a new app on an older server, which O-12 leaves out?
  Proposed: yes to both. Owner: owner.
- F-MSG-3 lets admins delete any message; S-8 bars them from private ones they are not in. Proposed:
  only as members. Owner: owner.

## References

- [Memory spike](../spikes/ws-memory.md), [dependency audit](../spikes/dependency-audit.md)
- oasdiff [on OpenAPI 3.1](https://github.com/oasdiff/oasdiff/blob/main/docs/OPENAPI-31.md)
