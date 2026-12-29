# 0046. The standard source layout is evidence of its own kind

Date: 2026-12-25

## Status

Superseded by [0049](0049-a-premise-about-the-build-makes-an-answer-likely-never-exact.md)

## Context

ADR 0014 lets an answer say `exact` "with evidence", which so far was the source and the language's rules. A
test that names a type of its own package in the module's main sources has none of that kind: nothing in the
source says that `X/src/test/java` is compiled against `X/src/main/java`. The build says so, and the project model
that reads it comes with M3 (PROJ-02). The convention is nearly always kept, and tests are where an agent
looks for uses.

The owner referred the question to the advisor, who recommended accepting the layout as evidence.

## Decision

The standard source layout is evidence of its own kind, named wherever it is used.

- **Only the exact pair** `X/src/main/java` and `X/src/test/java` under one `X`, each file in its package's
  directory below them, and the type's qualified name declared once in the whole view, compared by package and
  name and never by path. A copy for another release (`java21`, `main22`), in `testFixtures` or in a
  sample project leaves the use `possible`, and so does a file of another language that may declare the name, and any
  file below `X/src`, Java or not, that has not been read. An unread or unreadable file outside `X/src`, Java or
  not, refuses nothing: the build would have to add its directory to the module. Nor does a Java file that the listing
  could not name, in a directory that may not be read for one; the answer is then not `complete`.
- **Said in the answer:** the hit carries `evidence: standard_source_layout` and its `why`; hover says
  `exact by standard source layout`. `just precision` counts these proofs apart.
- **Only a name's own proof rests on it.** No hierarchy is closed by it, no chain of implementations uses it, and
  a list of uses or implementations whose target is known by it alone is not `complete` and says so (`target known only by
  the standard source layout`). A definition is.

What it takes for granted is one sentence of plan §2.1.

## Consequences

- PREC-04's second commit implements it; `jfl-composition`'s `tests/definitions/layout.rs` has each case and
  `proof_programs.rs` lays random programs out so, against javac.
- An `exact` hit can be wrong where a build does what plan §2.1 lists as unseen: a main file left out of compilation, tests run
  against a published JAR, another type of the name that the build generates, takes from elsewhere or finds in a library first. The evidence says
  which hits those can be.
- A proxy from before protocol 1.6 drops the evidence and reads such a hit as plain `exact`. `complete` is safe there, and hover's
  words are the daemon's, so it shows them.
- PROJ-02 checks each such proof against the build's own source sets, and then replaces the premise.

## Alternatives considered

- **Leave it likely until the project model:** the definition is sent over LSP either way (ADR 0045), but the uses
  in tests stay unproved, and an agent cannot tell them from uses of another class.
- **Take it as `exact` without a word:** nobody could tell later which answers rest on a convention.
- **Any two source sets of a module:** `testFixtures`, `intTest` and the like are named and wired by each build.
