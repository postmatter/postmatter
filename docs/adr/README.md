# Architecture decision records

One file per decision: `NNNN-kebab-title.md`, numbered in order of writing.
Start from [`0000-template.md`](0000-template.md).

- An ADR is written **before** the code that depends on it (PROCESS §1).
- **Short and to the point:** one page at most, bullets over prose, link
  evidence instead of restating it.
- It starts as **Proposed** and becomes **Accepted** when a human approves
  its PR. An accepted ADR overrides the prior-art report.
- Accepted ADRs are not rewritten. A changed decision gets a new ADR that
  supersedes the old one, and the old one's status says so.
- Every ADR has a **Security considerations** section covering the areas
  it touches (one line if none), and new threats go into
  `docs/THREAT-MODEL.md` in the same PR.
- The M0 decision list is PROCESS §8. Resolved open decisions leave the
  table in `STATUS.md` and point here.

## Index

| ADR | Title | Status |
|---|---|---|
| [0001](0001-message-identity.md) | Message identity, ordering and sync cursor | Proposed |
| [0006](0006-cryptography-policy.md) | Cryptography policy | Proposed |
