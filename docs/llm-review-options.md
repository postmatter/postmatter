# LLM review for the merge gate: options

Date: 2026-12-21 · Status: **researched, deferred** — the merge gate starts
without an LLM reviewer; this records what was found so the choice can be
picked up later.

## What PROCESS §3 asks for

An automated reviewer that reads each PR against `REQUIREMENTS.md`, the ADRs
and the threat model, not only the diff: correctness, missing tests for the
requirement IDs touched, new exposed surface, authorisation gaps, unsafe input
handling and performance risks. Findings must be answered; the review re-runs
on every push; the reviewer never approves or merges.

## Finding

No tool checks a PR against project requirements out of the box. The ones
that can do it get there through written review instructions that tell the
reviewer to read the documents and check traceability. Nobody documents doing
this end to end, so whichever is chosen should be piloted on a few PRs first.

## Options

| | Claude Code Review (hosted) | claude-code-action (our CI) | PR-Agent (open source) | CodeRabbit / Copilot review |
|---|---|---|---|---|
| Checks against project docs | Through `REVIEW.md` rules; up to 8 included files, 150 KB in total | Through a prompt or skill; full Claude Code with file tools, can read all of `docs/` | Custom prompt; mostly diff-focused | Rules are mainly style and conventions; no documented docs check |
| Re-runs on each push | Yes (per-repo setting) | Yes (`pull_request` trigger) | Yes | Yes |
| Can approve | Code Review never does; the separate Approvals product can unless every rule is `claude: comments` | Not by default; deny `gh pr review` and give the job read-only PR permissions | Configurable | No |
| Forgejo | No (GitHub only) | Not as packaged; the same prompt can run with `claude -p` in Forgejo Actions | Lists Gitea; Forgejo unconfirmed | No |
| Setup | Claude GitHub App, no workflow; needs a Team or Enterprise plan | Workflow file and an API key secret | Workflow file and model keys | App install |
| Cost | Usage credits per review; no published per-review price | Actions minutes plus API tokens | Own model costs | Per seat |

Unverified: whether Code Review's check run can be made a required check,
whether it reads the PR description, and whether claude-code-action reads
`AGENTS.md` without being told to.

## Security notes for a public repository

- Fork PRs receive no secrets under `pull_request`; claude-code-action skips
  them by default. A skipped run reports success, so as a required check it
  would pass with no review.
- Never use `pull_request_target` with the PR head checked out.
- PR text can steer the reviewer (prompt injection); keep it advisory, with
  narrow tool permissions and no write access beyond posting a comment.
- On PRs, claude-code-action restores `.claude/` and `CLAUDE.md` from the base
  branch, so a PR cannot rewrite its own review rules.
- The official Claude GitHub App asks for broad permissions; a custom app with
  only contents, issues and pull requests is possible for the action.

## Leaning, when this is picked up

claude-code-action with the review rules in one repository file (for example
`docs/REVIEW.md`): requirement-ID traceability, ADR conformance, new surface
or dependencies without an ADR (S-16, S-17), threat-model and `STATUS.md`
updates, and the PROCESS §3 definition of done; one comment per run, never an
approval. It reads all of `docs/` and keeps the Forgejo path open (Q18). Code
Review would read the same file if the hosted product is preferred later.

## Sources

- [Claude Ship overview](https://code.claude.com/docs/en/claude-ship.md)
- [Code Review customisation](https://code.claude.com/docs/en/code-review-customize.md)
- [Code Review costs](https://code.claude.com/docs/en/code-review-costs.md)
- [Approvals GitHub rules](https://code.claude.com/docs/en/approvals-github-rules.md)
- [Claude Code GitHub Actions](https://code.claude.com/docs/en/github-actions.md)
- [claude-code-action security](https://github.com/anthropics/claude-code-action/blob/main/docs/security.md)
- [PR-Agent README](https://raw.githubusercontent.com/The-PR-Agent/pr-agent/main/README.md)
- [Mastra comparison](https://mastra.ai/articles/ai-code-review-tools)
- [Kodus comparison](https://kodus.io/en/ai-code-review-tools/)
