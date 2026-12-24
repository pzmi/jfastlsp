# 0045. LSP may send a likely definition; the envelope keeps the difference

Date: 2026-12-23

## Status

Accepted (owner, 2026-12-23). Supersedes [0014](0014-result-envelope-exact-possible-complete.md) in part, for what LSP's definition sends.

## Context

ADR 0014 lets a definition name only what is proved, or all overloads of a proved owner type. LSP has no
field for "not proved", so `jfl lsp` sends an empty list for the rest, though the query often holds one
candidate that the scope rules bind. An agent takes an empty answer as a failure and falls
back to a text search, which offers it the same declaration among many others, unlabelled too.

## Decision

**`jfl lsp` may send a likely, unproved definition where it has none proved.** A proved definition is
always sent alone. **The envelope keeps the difference:** the same hit is `possible` with its reason,
never `exact`, in the protocol, the CLI and hover's status line.

## Consequences

- An agent on LSP can be sent to a wrong declaration without being told so in that answer. The plugin's
  skill says it, and hover on the use says whether the definition is proved.
- What counts as likely, and how many are sent, is PREC-01's card. Candidates that share only the name
  are not likely.
- ADR 0014 otherwise stands: what `exact` and `possible` mean, and the bounded ambiguity of a proved
  owner's overloads.

## Alternatives considered

- **An empty list, as now:** honest, but it does not say why it is empty either, and costs a search.
- **A message beside the answer:** the client need not show it to the agent.
- **Every candidate of the name:** a list of strangers for a common name.
