# 0044. Precision from source alone comes before the CLI

Date: 2026-12-23

## Status

Accepted (owner, 2026-12-23); superseded in part by [0047](0047-libraries-and-generated-code-come-before-the-cli.md) (item 2, the order after lane PREC). Supersedes [0042](0042-after-m1-the-cli-incoming-calls-then-the-project-model-and-the-resolver.md) in part, for the order after M1.

## Context

ADR 0042 put the CLI first after M1 and left more `exact` to the resolver of M4, for two reasons: the
resolver rests on the project model, and over LSP an agent cannot see which hits are proved.

Neither holds for all of it. Many uses are bound by what the source itself writes: an import, a type of
the same directory, the written type of a local, a parameter or a field. No classpath is needed to prove
those. And over LSP the difference is seen without a label: a definition is answered where it was
empty, and a common name's list holds fewer uses of other classes among the first it sends. Measured
on the corpus against javac, about 70 % of the uses of the view's own declarations have no
definition today. The CLI would carry the same answers, only better labelled.

## Decision

After M1:

1. **Precision from source alone** (lane PREC, `doc/tasks.md`): what the resolver there is can prove
   without a project model, slice by slice.
2. **Then ADR 0042's order**: the CLI (M2), incoming calls, the project model (M3), the resolver (M4),
   outgoing calls after it.

The memory lane runs beside the first, as it was to run beside the CLI.

**References and like searches on very common names may get slower for it**, inside the 300 ms row of plan
§1.7, with a fixed time allowance for the proofs. If `bench-gate` goes red on that, this is the slowdown
accepted, and nothing wider.

`exact` still needs evidence, and nothing leaves the superset: a use that no rule proves stays `possible`.

## Consequences

- The rest of ADR 0042 stands: the CLI's subcommands and names, the refused outgoing calls, and
  no LSP operation the client's tool cannot call.
- The spike 0042 set beside M3 (SEM-09) is not needed: the lane answers its question by building.
- Cloud sessions, which only the CLI serves, wait longer.
- M4 keeps what needs types that the view does not hold: library supertypes, chains through
  libraries, lambdas' parameters, generics. It starts from these rules.
- E0 can still reopen the order, by the measures on the DEC-06 card.

## Alternatives considered

- **The CLI first, as decided:** it labels answers that are mostly unproved, and leaves LSP, the
  carrier agents have, as it is.
- **The resolver of M4 first:** it needs the project model, so the first gain comes after M3.
- **Both lanes at once:** two lanes is the limit, and the memory lane has the other.
