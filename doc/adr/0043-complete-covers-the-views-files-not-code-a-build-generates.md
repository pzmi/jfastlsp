# 0043. `complete` covers the view's files, not code a build generates

Date: 2026-12-23

## Status

Accepted (owner, 2026-12-23)

## Context

ADR 0014 promises that `exact ∪ possible` holds every reference when `complete=true`, and plan §2.1
asked for no missing generated sources. A checkout rarely holds what its annotation processors write,
and a fresh worktree never does. IDX-11 therefore withheld `complete` from every answer of a view in
which one file imports a package on a list of processors.

That failed both ways. Imports that only declare annotations (`jakarta.persistence`, `javax.inject`)
kept spring-framework and elasticsearch without a single complete answer, and an agent that reads
`incomplete` everywhere passes over the word. A generator that is not on the list was not noticed at all.

## Decision

**`complete` covers the view's files: what Git shows of the worktree.** A file that a build would write, or
that Git ignores, is outside it. Where the view uses a processor jfl knows, every answer that
generated code may touch **says so beside `complete`**, and that alone does not make it incomplete.

**What a processor does inside a view's file is not outside it.** Lombok writes no file: it rewrites the
class it is used in, so `@Cleanup var r = open();` calls `close` from that very file. Such a use is a use in the
view, though the text does not spell it: `complete` covers it, or is withheld for it.

**The trap is "unused, so delete it"**: a member that only generated code calls (an `@Inject`
constructor, a `@Benchmark` method, a setter a mapper calls) has a complete and empty answer. So:

- the statement tells the reader not to conclude it, and the plugin's skill repeats it;
- **a guard** (the orchestrator's choice under this decision): `complete` stays false when the target, a
  type around it or its file carries an annotation of a known processor, since generated code may use
  exactly that member.

Which processors are known, and which targets they reach without annotating them, is IDX-52's card. So are its
premises, one of them that jfl reads no processor's own configuration.

## Consequences

- It replaces the part of ADR 0014 that says `exact ∪ possible` holds *every* reference: it holds every
  reference in the view's files. ADR 0014 otherwise stands, and so do ADR 0037's and 0041's limits.
- An agent that changes callers loses nothing in a file a build writes: it is written again, not edited. A use
  that Lombok makes in a view's file is different: a rename there can break the annotation's own text
  (`@Cleanup("dispose")`), which is one more reason to cover it or withhold.
- A generator jfl does not know is not named beside the answer. A list that is wrong about one now costs
  the targets that carry it, not the view, so it can grow.
- The project model (M3) can name generated roots that are on disk; it does not change what is promised.
- ADR 0009's order (product lanes after DEC-02) no longer describes the work either; that is not this record's
  decision, and DEC-02's own record supersedes it.
- Built by IDX-52. Before it the code withheld more than this record asks.

## Alternatives considered

- **Withhold `complete` whenever generated sources may exist** (option b of `doc/eval/m1.md`). Sound only
  if every generator is noticed, so in practice almost never `complete`.
- **Read the generated sources on disk:** stale until the next build, and absent in a fresh worktree.
- **Wait for the project model:** an unbuilt checkout would still lack them after it.
