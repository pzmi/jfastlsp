# 0049. A premise about the build makes an answer likely, never exact

Date: 2026-12-29

## Status

Accepted (owner, 2026-12-29). Supersedes [0046](0046-the-standard-source-layout-is-evidence-of-its-own-kind.md).

## Context

ADR 0014 lets an answer say `exact` only with evidence. ADR 0046 took the standard source layout as evidence, named
in the hit, and the table of the JDK's names (PROJ-04, PROJ-07) was to be the second of its kind. Both rest on what
only the build decides and `jfl` does not ask: which source sets are compiled together, and which JDK a module is
compiled against. Where the build does otherwise, the `exact` is wrong, and the name of its evidence does not make
it right.

The owner, on evidence that `jfl` assumes and cannot check: "If certain can be wrong we shouldn't give wrong
answers". On the layout: "Yes, make them likely until Gradle confirms".

## Decision

**A premise about the build that `jfl` has not checked proves nothing. It makes an answer likely, until the build's
model confirms it.**

- Such a hit is `possible`. Where the resolver binds it given the premise alone, its reason names the premise. A
  definition still sends it (ADR 0045), and hover says `likely`. No hit is `exact` and no answer `complete` because
  of it.
- A list asked at a name that is bound so is of the likely target. Nothing in it is `exact`, it is not `complete`, and
  it says why.
- There is one kind of such evidence with the premise as its value, so that another premise needs no mechanism of
  its own, and the model turns each into a proof at one place.
- Two premises are known: the standard source layout, and that the `java.*` a file is compiled against is the JDK's
  as the table has it.

**An import is an exception to this rule, granted by the owner** ("Yes, use the middle way"). That an import means the view's
type of that name is a premise like the others, and the build could tell otherwise. It still gives `exact` without a model,
where the view declares the full name once and both files are in one build. Two cases are taken out, and are likely:

- a JAR in the local cache holds a class of that full name;
- the file that declares it lies below a `resources` directory.

The reason is what the rule would cost here. If every import were likely, the definitions proved on small would fall from
60 to 27 %, and a repository built with Maven or Bazel, for which there is no model, would never win them back.

What the exception does not do:

- The two refusals name bad cases that are known. That is weaker than a rule of what must hold, as the rest of this
  record asks for: a case that nobody thought of stays `exact`.
- The check of the cached JARs finds nothing on a machine that never downloaded the libraries. A fresh clone or a cloud
  session is one.

The rest, by the same decision:

- The files of one directory are compiled together, and `Object` has the members that `jfl` lists: both stay `exact`.
- The members of `Enum` and `Record` are as the JDK's table: likely until the model confirms them.
- A current model, where there is one, decides all of this, imports too.

**So `exact` promises this:** by Java's rules and the files of this repository, this is the declaration, provided that the
class of that full name which the build compiles against is the repository's own.

**What would end the exception:** once PROJ-08 is there, every import that is proved without a model is compared with the
class path that the model gives, on the four corpora of `just precision`. If one is contradicted inside one build, imports
are likely wherever there is no model.

Decided and not yet built: the two refusals, and `Enum` and `Record` (PREC-26); the border between two builds (PREC-23).
Until then those are `exact` too.

## Consequences

- Fewer `exact` answers, most of all in tests that lie beside their main sources. The place given is the same.
- PREC-21 does it for the layout. PROJ-02 confirms the layout by the model's source sets, and PROJ-07 the JDK's
  names.
- `jfl-composition`'s `tests/definitions/layout.rs` holds each statement above for the layout.
- PROJ-08 makes the comparison that may end the exception for imports.
- An older client reads the new reason as a match by name, with the same words.

## Alternatives considered

- **`exact` with the evidence named** (ADR 0046): an agent acts on `exact` and seldom reads what it rests on.
- **Every import likely without a model:** the rule with no exception. It costs what is said above, in places that are
  nearly always right.
- **No answer at all:** the place is nearly always right, and an empty answer sends the agent to a text search.
