# AGENTS.md

Orientation for AI coding agents working in this repository.

## What this is

Postmatter is a small, fast, self-hosted team chat: one Rust
server binary, one data directory, and web, iOS and Android clients. Target:
100–200 users. Priorities, in order: **secure, fast, light, simple to operate,
well tested**.

## Read first

1. `STATUS.md` — current phase and next steps. **Start here**; it says what
   exists and what does not.
2. `docs/REQUIREMENTS.md` — what to build. Requirement IDs (`F-MSG-2`,
   `S-16`, `P-SRV-1`, …) are stable; reference them in tests, commits and PRs.
   §1.3 defines the MVP; §7 is security; §5 is performance budgets.
3. `docs/PROCESS.md` — how to build it: milestones, merge gate, definition of
   done, test layers, performance process.
4. `docs/adr/` — accepted design decisions (created in M0). An accepted ADR
   overrides the prior-art report.
5. `reports/Rust team chat prior art.md` — background research and the
   evidence behind the defaults. Advisory, not binding. Many of its claims
   are tagged as unverified; check before relying on one.

`research_notes/` holds the raw notes behind the report. Do not edit them.

## Layout

Current:

```text
STATUS.md  AGENTS.md
justfile         all tasks; CI calls the same recipes (`just check`)
.github/workflows/  thin CI workflows that call ci/ and just
ci/              CI helper scripts (pinned, hash-checked tool install)
docs/            REQUIREMENTS.md, PROCESS.md, THREAT-MODEL.md
docs/adr/        decision records; start from 0000-template.md
docs/spikes/     spike and measurement results
spikes/          throwaway spike code, one standalone project per spike
reports/         prior-art report
research_notes/  raw research notes (read-only)
```

Planned (PROCESS §4; does not exist until M0 creates it):

```text
crates/protocol/     API + event types, source of truth for the spec
crates/client-core/  shared Rust client library
crates/server/       the server binary
crates/loadgen/      load generator and latency probe
crates/conformance/  black-box protocol test suite
web/                 web client
spec/                generated, committed API and event schemas
bench/               perf baselines, reference-dataset generator
```

## Hard rules

These are requirements, not preferences. Do not work around them.

- **No `unsafe`.** Every first-party crate has `#![forbid(unsafe_code)]`
  (S-16). If something seems to need it, stop and raise it.
- **No new exposed surface without an ADR.** No new unauthenticated route, new
  listening port, server-side fetch of user-supplied URLs, or third-party
  origin in the web client (S-17, S-12).
- **No new dependency without justification.** State why, and what it adds to
  the unsafe / non-Rust footprint. Prefer few, audited, pure-Rust crates.
- **Protect secrets.** Files are owner-only (S-15); backups that leave the
  server are encrypted (S-7); web sessions live only in the `HttpOnly` cookie
  (S-10); no passwords exist anywhere (F-AUTH-2); no home-made cryptography
  (S-14).
- **Never loosen a budget, delete or weaken a test, or skip a check to get
  green.** Budgets change only by an explicit edit to REQUIREMENTS §5 with a
  reason, approved by a human.
- **Every change goes through a pull request**: automated tests, LLM review,
  human acknowledgement (PROCESS §3). Never push to `main`, never merge your
  own change, never change CI, branch protection or the threat model without
  calling it out for the human.
- **Spec first.** Architectural change → ADR before code, with its mandatory
  "Security considerations" section. API change → update the spec and
  regenerate types before implementing.

## How to work

- Take one small vertical slice tied to requirement IDs. Keep PRs small.
- Write the failing test first, from the requirement, not from the
  implementation. Add the authorisation test for any new endpoint or event.
- If the slice has a performance budget, add its measurement in the same PR.
- Run `just check` before saying anything is done (once the `justfile`
  exists). It runs the same gates as CI.
- Check the definition of done in PROCESS §3.

## Reporting

- Say plainly what was done, what was verified, and what was not. If a test
  fails or a step was skipped, say so with the output.
- Do not state a performance number that was not measured. All budgets in
  REQUIREMENTS §5 are proposals until M0 measures them.
- If requirements conflict (several known tensions are listed in the report
  and in `STATUS.md`), do not pick silently — surface the conflict.

## Keeping STATUS.md current

Keeping `STATUS.md` up to date is part of every change, not an afterthought.
It is the first thing the next agent or human reads, so a stale status wastes
their work.

- Update it in the same PR whenever the phase, next steps or an open decision
  changes, or a step is finished.
- **Keep it short.** One line per item. It is an index of where things stand,
  not a record of what happened.
- **Trim when things are done.** Remove the finished step from "Next steps"
  and leave at most a one-line entry under "Decided so far" or "Done", with a
  pointer to where the detail lives.
- **Put the detail in `docs/`**, not in `STATUS.md`: decisions in
  `docs/adr/`, spike and measurement results in `docs/spikes/`, per-milestone
  performance reports in `docs/perf/`, anything else in a suitably named file
  under `docs/`. Link to it from the status line.
- A resolved open decision moves out of the "Open decisions" table; its
  reasoning goes in an ADR.
