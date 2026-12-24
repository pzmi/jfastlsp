# 0047. Libraries and generated code come before the CLI

Date: 2026-12-24

## Status

Accepted (owner, 2026-12-24). Supersedes [0044](0044-precision-from-source-alone-comes-before-the-cli.md) in part, for what follows precision from source alone.

## Context

ADR 0044 put precision from source alone first, then the CLI (M2), and the project model and library APIs (M3)
after it. The next measurement showed what the source rules leave: a type whose supertype is in a library or
the JDK, or whose file Lombok rewrites, ends every proof. With all of lane PREC, about 32 % of the uses of
elasticsearch's own declarations would be proved, and 53 % of fineract's. With the libraries read, or Lombok's members
known, the bounds are 75 % and 77 %. An agent works in such repositories, and an editor with a build model answers there.

## Decision

After M1:

1. **The source rules** of lane PREC, as ADR 0044 says.
2. **Then libraries and generated code** (M3, lane PROJ): the members Lombok adds, the JDK's types, third-party
   JARs with the Gradle model, and generated sources found on disk. The order inside is by measured gain for the
   effort, in `doc/tasks.md`, and may change with the figures.
3. **Then the CLI** (M2), incoming calls, the resolver (M4), and outgoing calls after it.

The milestones keep their names: M3 now comes before M2.

`exact` still needs evidence, and `complete` still covers what ADR 0043 says. What is not known (a release, a
version, a class file) refuses a proof. Gradle stays opt-in, in the background and never on the request path (ADR 0015).

## Consequences

- PROJ-01 and PROJ-03 no longer wait for M2's gate; the CLI waits for M3's.
- The CLI, and with it cloud sessions, wait longer again. Until then the opt-in is a configuration entry only.
- M4's resolver starts with library types and Lombok's members already known. Chains, lambdas' parameters and
  overloads stay its work.
- Without the opt-in, third-party JARs prove nothing.
- E0 can still reopen the order, by the measures on the DEC-06 card.

## Alternatives considered

- **The CLI first, as 0044 had it:** it would carry the same unproved answers in the repositories that extend
  libraries or use Lombok.
- **The JDK and Lombok first, the Gradle model after the CLI:** cheaper, and leaves the largest measured gain for last.
- **JARs from Gradle's cache without the model:** nothing says which version a module sees, so they could prove nothing.
