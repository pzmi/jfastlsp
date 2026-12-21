# 0040. LSP is best effort, the CLI is the complete interface

Date: 2026-12-21

## Status

Accepted (owner, 2026-12-21). Supersedes
[0009](0009-phase-0-first-owner-run-evaluations-and-decision-tasks.md) in part: that
`referencesMode` is decided from E0.

## Context

ADR 0014's envelope says what is proved, what is only possible and whether the answer is
complete. ADR 0034 carries it over plain LSP first, and LSP's `textDocument/references` has room
for none of that: the result is a flat list. Until the resolver proves more, nearly every site of
a common name is only `possible`, so sending the proven ones alone gives near-empty lists that
look whole, and sending every candidate costs an agent tens of thousands of tokens for a list it
cannot weigh. ADR 0009 expected this default to be decided from the agent evaluation (E0), whose
rerun itself needs the M1 carrier the default ships in; it was decided before E0 instead, from
the measured list sizes and prior art.

## Decision

- **The LSP carrier is best effort.** `textDocument/references` sends the superset by default:
  the answer's `exact` locations, never cut, then the `possible` ones nearest the asked position first,
  **cut by default**. The default is the server's, the same for every client; a client can set
  another limit or none.
- **Hover on the declaration is LSP's channel for the rest**: the counts, whether those counts
  are complete, and that the list may be cut.
- **The CLI is the complete, labelled interface**: `exact`, `possible` and `complete` as the
  envelope has them, and whatever its compact output shortens is said.
- The evaluation's rerun confirms this decision instead of preceding it.

The size of the cut is a detail, kept in plan §2.5 with its reasons.

## Consequences

- An agent that needs every candidate over LSP must read hover and then grep; the LSP plugin
  ships a skill that says so. From M2 the CLI gives the labelled answer.
- Honesty is unchanged: the envelope and `complete` are computed as before; only what one carrier
  sends is cut, and the cut is said.
- Pinned by `fixtures/lsp/references-default-mode.jsonl`, `references-default-limit.jsonl` and
  `references-no-limit.jsonl`. The DEC-06 card holds what would reopen the decision.

## Alternatives considered

- `exact` only: the empty list that looks whole, ADR 0014's worst answer.
- The whole superset: complete, but unlabelled and too long to be read for common names.
- A default in the plugin: other clients would keep the uncut list, and two places could differ.
- Waiting for the evaluation: M1 would ship a default nobody had chosen.
