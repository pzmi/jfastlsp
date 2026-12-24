# 0042. After M1: the CLI, incoming calls, then the project model and the resolver

Date: 2026-12-22

## Status

Accepted (owner, 2026-12-22). Superseded by [0044](0044-precision-from-source-alone-comes-before-the-cli.md) in part, for the order after M1: precision from source alone comes before the CLI (2026-12-23).

## Context

ADR 0034 fixed the carriers' order, LSP then the CLI, and left the order of operations to DEC-06,
which expected it from the agent evaluation (E0). E0's rerun needs M1, and the work after M1 needs an
order now. What is known without it: LSP cannot say what is proved or complete (ADR 0040) and does not
run in cloud sessions, so the labelled answer is the largest gap; agents ask who calls a method before
they change it, and incoming calls can be answered from the call sites the index already has; outgoing
calls need the receiver's type, which is the resolver's work; and a client's tool offers only some of
LSP's operations.

## Decision

After M1:

1. **The CLI (M2)**, references, symbol search and status first. References and definition also take a symbol's name,
   since an agent often has a name and no position. Its compact, labelled output is what agents are
   taught; `--json` stays whole.
2. **Incoming calls**, over LSP and the CLI, right after M2 instead of in M5. Outgoing calls follow the
   resolver; until then they are refused with the reason, never answered with an empty list.
3. **The project model (M3), then the resolver (M4)**, in their planned order. Beside M3, a spike asks
   how much more the resolver we have can prove from source alone.

**An LSP operation the client's tool cannot call is not built.**

The memory work that M1 leaves open runs beside the CLI and does not change this order. E0 confirms the
order or reopens it; the measures are on the DEC-06 card, and the details in plan §2.4, §2.5 and §10.

## Consequences

- Call hierarchy ships in two parts, and a client that sees the capability can meet the refusal.
- Incoming calls come before the resolver, so most callers of a common name are `possible` at first.
- Cloud sessions are served before answers become more exact.
- The list of operations not built is checked again at each milestone, since the client's tool changes.

## Alternatives considered

- **Waiting for E0:** the work after M1 would stand still for a run that depends on M1.
- **The resolver's exact answers first:** more `exact`, but it rests on the project model, and over LSP
  the agent still could not see which hits are proved.
- **Call hierarchy whole, in M5:** incoming calls would wait for a resolver they do not need.
- **More of LSP** (rename, type hierarchy and the like): no agent could reach it.
