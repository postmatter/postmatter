# NNNN. Title as a short noun phrase

> Copy to `docs/adr/NNNN-kebab-title.md` (next free number) and fill in.
> Delete every `>` guidance block when done; keep every heading.
>
> **Keep it short: one page at most (PROCESS §8).** Write for a reader who
> knows the project. State facts and decisions; no introductions, no
> restating requirements or spikes (link them), no filler, no hedging. A
> bullet beats a paragraph; one sentence beats three. If a section has
> nothing to say, write "None".

- **Status:** Proposed
- **Date:** YYYY-MM-DD
- **Requirements:** IDs this decides or constrains, e.g. F-MSG-2, P-SRV-1
- **PROCESS §8 item:** number in the M0 decision list, or "none"
- **Supersedes / related:** ADR numbers, or "none"

> Status moves Proposed → Accepted (a human approves the PR) → Superseded
> by NNNN or Deprecated.

## Context

> The problem and the forces on it, in a few bullets:
>
> - the requirements involved, cited by ID, not restated;
> - constraints from accepted ADRs and "Decided so far" in `STATUS.md`;
> - evidence, linked: spikes in `docs/spikes/`, the prior-art report. Mark
>   each number as measured (where: provisional or reference machine) or
>   proposed;
> - any conflict between requirements this has to resolve: name it, do not
>   pick silently.

## Options considered

> At least two real options, including the prior-art default if there is
> one.

| Option | For | Against |
|---|---|---|
| A. … | … | … |
| B. … | … | … |

## Decision

> What we will do, stated so a test or reviewer can check it: the chosen
> option, the decisive reason, and the concrete values (algorithms, limits,
> formats) the implementation must use.

## Consequences

> What becomes easier, harder or ruled out. Cover what applies:
>
> - **Performance:** budgets affected (P-… IDs), measured cost, how gated;
> - **Operations:** data directory, backup, upgrade, migration (O-1 … O-6,
>   O-10);
> - **Protocol:** spec changes, old-client compatibility (O-12);
> - **Dependencies:** each new crate or tool, one-line justification, and
>   what it adds to the `unsafe` / non-Rust footprint (S-16, S-6);
> - **Reversibility:** cost to undo, and what would make us revisit it.

## Security considerations

> Mandatory heading (PROCESS §1, REQUIREMENTS §7). Keep only the points
> this decision touches; if it touches none, replace the list with one line
> saying why. Add new threats to `docs/THREAT-MODEL.md` in the same PR.

- **Attackers:** what an external attacker, a malicious member, a stolen
  device, a stolen backup or disk, or a network observer (including
  harvest now, decrypt later) gains.
- **Exposed surface (S-17):** new routes, ports, unauthenticated endpoints
  or server-side fetches.
- **Authorisation (S-2):** membership checks and how they are tested.
- **Untrusted input (S-3, S-4):** size, depth, time and rate bounds.
- **Data at rest and in transit (S-1, S-7, S-15):** what is stored, what is
  encrypted, what leaks through metadata, logs or backups.
- **Cryptography (S-13, S-14):** algorithms, libraries, post-quantum
  position.
- **`unsafe` and non-Rust code (S-16):** the exception and why no pure-Rust
  option suffices.
- **Residual risk:** what stays open, and who accepted it.

## Verification

> How we know it is implemented and still holds: tests citing requirement
> IDs (T-1) — conformance (T-3), security (S-19), end-to-end (T-4, T-8),
> fuzzing (T-10) — plus performance gates (T-6) and any CI check that
> enforces it.

## Open questions

> Anything left undecided, with an owner, or "None".

## References

> Requirements sections, spikes, the prior-art report, upstream docs.
