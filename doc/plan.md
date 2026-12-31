# jfastlsp: product and architecture plan

**Status:** plan v3.2, 2026-11-17 (v3.1 with the owner's FND-checkpoint decisions applied,
BOOT-02; §15), pre-alpha (no code yet). Owner: Patryk Żmigrodzki.
**What:** agent-centric Java code intelligence in Rust. One binary, `jfl`: `jfl lsp` is a stdio
language server, every other subcommand is a JSON CLI. Both talk to one shared daemon that
indexes the Java sources of many Git worktrees of a large Gradle repository at once.
**Consumer:** Claude Code agents, many at once, each in its own Git worktree.

This document owns *what* is built and *how it is structured*. [`foundation.md`](foundation.md)
owns the engineering rules (workspace enforcement, gate, commands, commits, agent contract),
[`verification.md`](verification.md) owns how it is shown to be right (test levels, oracles,
formal models), [`sdlc.md`](sdlc.md) owns how a change reaches `main`, and
[`tasks.md`](tasks.md) owns order and size. Decisions are ADRs in [`adr/`](adr/README.md); an
Accepted ADR overrides this text. A citation "plan §4.3" points here.

---

## 1. Goal, success and limits

### 1.1 Goal

An agent working in any of N concurrent worktrees finishes Java tasks with fewer tool calls,
fewer tokens and fewer broken builds than with grep alone or with a tuned `jdtls`. The marginal
cost of the Nth worktree is small.

**Speed is the product's primary value** (owner, 2026-11-16). An answer an agent waits for is an
answer it replaces with grep; a server that takes minutes to import a Gradle build per worktree is
one an agent never gets to use. Every design choice is judged first by what it costs in latency,
time to first answer and memory at 10 worktrees, measured on real repositories from the first
weeks (§1.7, ADR 0031), not at the end.

### 1.2 Success metrics

Success is measured on agent tasks first and machine economics second.

| Order | Metric | Source |
|---|---|---|
| 1 | Task success rate (tests and build green after the agent's change) | E0 (§9.2) |
| 2 | Tool calls and tokens per successful task | E0 |
| 3 | Edits that broke compilation and were caught by pushed diagnostics, not by a later build | E0 |
| 4 | Coverage: share of real call sites resolved `exact`, and the precision of those | E2, SEM-06 |
| 5 | Aggregate RSS, CPU-seconds and time to first useful answer for 1, 3 and 10 worktrees; the budgets of §1.7 | E1, E4, BENCH lane |

### 1.3 Kill criterion

The baseline is **stock jdtls** at a pinned release (ADR 0028, amended 2026-11-17), configured
only through its own launch options: a `-data` workspace per worktree, a heap cap and a warm
Gradle. Nothing of ours wraps it: jdtls is for testing and comparison only and is never included
in what ships, so the multiplexing proxy first built for it (`jfl-jdtls`, EVAL-11) was removed by
FND-12. The bench's jdtls arm starts it directly (`tools/jfl-bench`, BENCH-03), and E4 measures
what a user gets at 1, 3 and 10 worktrees, including that every subagent starts its own jdtls of
2–3 GB ([claude-code#64536](https://github.com/anthropics/claude-code/issues/64536)) and that the
stock `jdtls-lsp` plugin keys `-data` on the worktree's basename
([claude-code#67182](https://github.com/anthropics/claude-code/issues/67182)).

**The kill criterion:** if the measurements show that jfastlsp cannot beat that baseline on
speed (the §1.7 rows, at 10 worktrees) while giving honest envelopes (§2.1), the project stops or
is rescoped. It does not become "ship jdtls": jdtls is for testing and comparison only, never a
shipped fallback product (ADR 0028, amended 2026-11-17). The owner decides at DEC-02, after
the field test (§9.3).

### 1.4 Non-goals (v1)

A Java compiler or build tool; refactoring, rename or code actions; completion; formatting;
Kotlin, Groovy or Scala sources; Maven or Bazel project models (Gradle only, §5.7); a GUI;
remote or multi-user daemons; Windows (ADR 0006); telemetry of any kind (§12).

**LSP operations the client's tool cannot call are not built** (DEC-06, ADR 0042): rename, type hierarchy,
`typeDefinition`, code actions, completion, signature help, pull diagnostics, semantic tokens. Claude Code's
LSP tool has nine operations (2026-12-21): `goToDefinition`, `findReferences`, `hover`,
`documentSymbol`, `workspaceSymbol`, `goToImplementation`, `prepareCallHierarchy`, `incomingCalls`,
`outgoingCalls`. Checked again on 2026-12-22: the tools reference (`code.claude.com/docs/en/tools-reference`,
"LSP tool behavior") describes these by what they do, without the names, and none of the operations above.
Re-checked at each milestone (§13).

Not indexing another JVM language is not a licence to claim completeness despite it (IDX-16):
its files can use a Java declaration, or declare what a Java name binds to, so a view that holds
them answers incomplete for what they can see and could name (§2.1). Whether Kotlin becomes an indexed language
is a DEC-02 question.

Nor is what a build's own settings do to a file. `lombok.config` is read (IDX-68, IDX-64, PROJ-06): one key makes package-private
fields private in files that never name Lombok, one names annotations that Lombok writes, one the field of a logger, one the class of a builder, two how an accessor is named. A field it may change is neither
`exact` nor left out, and a file that cannot be read for certain counts as one that may say anything.

### 1.5 Guardrails

- **No JVM and no build on the request path** (ADR 0015). JVMs run only as background workers
  (`javac`, §3) and the opt-in Gradle model (§5.7).
- **Honest answers.** Every navigation answer says how complete it is (§2.1). `complete=true` is
  never wrong; a wrong `complete=true` is the worst bug this product can have.
- **Untrusted input.** Java sources, class files, JARs, protocol and JSON-RPC frames are parsed
  defensively: bounded, never a panic (§11).
- **Trusted code is opt-in.** Running a project's Gradle build code needs an explicit opt-in per
  repository (§5.7).
- **Public repository** (ADR 0004): no secrets, private code, personal paths or names of private
  projects; fixtures are synthetic; evaluation results from a private target repository enter
  this repository only as aggregates (§9.1).

### 1.6 Platforms

Linux x86-64 and arm64, macOS arm64 (ADR 0006). Windows is out of scope; Unix sockets, `flock`
and process groups are used freely. Every platform-specific path is a `#[cfg]` item, tested on its
native CI runner.

### 1.7 Speed targets and the performance budget

Measured by the BENCH lane (ADR 0031) on the pinned corpus of
[`bench-corpus.md`](bench-corpus.md) (small junit-framework, medium spring-framework and kafka,
large elasticsearch, all public Gradle Java repositories at fixed commits) and on the target
repository (owner-run). The "measured" column is the E1 spike, **measured 2026-11-16 on a 4 vCPU
Xeon 2.3 GHz VM** (15 GB RAM, virtio disk; tree-sitter 0.27.2 with tree-sitter-java-orchard
0.5.25, 4 threads; warm is the median of three runs, cold follows a page-cache drop). Its budgets
leave about 1.5× headroom. Rows marked *v3* come from plan v3's deadlines; rows marked
*proposed* are planner targets that BENCH-03's baseline confirms or corrects. The owner sets
the table again at DEC-02, from the reference machine; a target is changed only by the owner, never
loosened to make a run pass.

| Metric (corpus) | Budget | Measured 2026-11-16 | Arm to beat |
|:--|:--|:--|:--|
| Full syntax index, cold, 4 cores (large: elasticsearch, 33.9k files, 334 MB) | ≤ 13 s | 8.7 s cold, 7.2 s warm (about 48 MB/s) | kmp-lsp; jdtls import |
| Full syntax index, cold, 4 cores (medium: spring-framework, 9.3k files) | ≤ 2.5 s | 1.42 s cold, 1.04 s warm (kafka 1.76 s / 1.59 s) | kmp-lsp; jdtls import |
| Parse and declaration extract per file | p95 ≤ 5 ms, max ≤ 200 ms | p95 ≤ 3.4 ms everywhere; max 138 ms (kafka's 1.6 MB test file) | — |
| Unchanged-file check: warm re-hash of the large repository | ≤ 0.2 s | about 0.1 s (blake3 with the walk) | — |
| Peak RSS of the syntax tier (large) | ≤ 250 MB | 153 MB with 1.2 M declarations and imports | stock jdtls (2–3 GB per worktree) |
| Marginal extra worktree at a nearby commit (medium) | < 50 MB RSS and < 2 s (*proposed*) | spring-framework, 150 commits apart: blob-id diff 20–30 ms, re-hash 0.05–0.08 s warm, about 270 of 9.3k files to re-parse | stock jdtls (one JVM and import per worktree) |
| `initialize` against a warm daemon | < 200 ms (*v3*) | — | — |
| `jfl def` / `jfl hover`, CLI end to end, warm (medium) | p50 < 20 ms, p95 < 50 ms (*proposed*); internal deadline 300 ms (*v3*) | — | stock jdtls |
| `jfl refs`, warm, a widely used method (medium) | p50 < 100 ms, p95 < 300 ms (*proposed*); deadline 2 s (*v3*) | `rg` floor: 0.04 s warm on spring-framework, 0.18 s on elasticsearch | `rg` floor; stock jdtls |
| `jfl sym` prefix query, warm (large) | p95 < 50 ms (*proposed*) | — | stock jdtls |
| Time to first useful answer on a fresh worktree (medium) | < 2 s (*proposed*; syntax answers that say how complete they are) | — | stock jdtls |
| Warm reopen of an indexed worktree (large) | < 1 s (*proposed*) | walk and hash alone: 0.1 s warm, about 1.5 s cold | — |
| Freshness lag: a disk edit seen by the next request | the request's own stat (§4.3); p95 < 100 ms to a published generation (*proposed*) | — | — |
| Branch switch or rebase between two pinned commits (medium; lombok: fineract) | < 2 s to a published generation that answers (*proposed*) | proxies only (BENCH-03): blob-id diff 20–30 ms, re-hash 0.05–0.08 s, about 270 files to re-parse for 150 commits | stock jdtls (re-import) |
| Change to a widely used type: files re-resolved (fan-out) and time (medium; lombok) | fan-out reported per case; p95 < 1 s until the dependants answer again (*proposed*) | — (needs IDX and SEM) | stock jdtls |
| References postings update after an edit (medium) | p95 < 50 ms per edited file (*proposed*) | — (needs IDX-11) | — |
| Single-file semantic diagnostics (E3) | p95 < 3 s (*v3*, §9.3) | — | ECJ arm |

The incremental rows (freshness lag, branch switch and rebase, a widely used type's fan-out,
postings update, warm reopen) are BENCH-03's incremental suite: before IDX exists it measures the
syntax-tier proxies (re-hash, `git diff`, re-parse of the changed set) and says so; the full
metrics turn on as IDX and SEM land, and the results feed DEC-02.

For scale: a full syntax index costs about 40 times a warm `rg` scan on elasticsearch and about
25 times on spring-framework, so the index pays for itself only when it is built once and shared
across worktrees and agents (§5.1), and kept fresh by re-hashing, not re-parsing.

From M1 the operation rows are measured through `jfl lsp` (the first carrier, ADR 0034): LSP
requests over the proxy, end to end; the `jfl` CLI rows apply from M2, with the same budgets.

**From M1 on the table is a blocking gate**: a tracked metric that regresses by more than 10 %
against the history of the same runner class fails the `bench-gate` job of `bench.yml` (medians
of several runs, reproduced once; instruction counts where the suite allows), and each milestone
gate checks the budgets on the recorded reference machine (ver §10). A local or sandbox run
reports and never gates (fnd §9).

**How that is met (BENCH-04, LSP-06, 2026-12-22):** `bench-gate` fails the push. What it
judges is not the rows themselves but eleven metrics steady enough for 10 %: the
instructions of eight in-process operations (`index`, `walk`, `open`, `name_tables`, `definition`,
`hover`, `references`, `symbols`) and three of the daemon's memory on medium (`rss_base_peak`,
`rss_base`, `rss_per_worktree/10`). Every latency and index-time row is measured on each push where
a suite has it and reported only: over unchanged code, wall times fail the 10 % rule in half of the
comparisons, even as medians (`doc/bench/README.md`, "What gates"). A regression is accepted only by the
owner (there, "When `bench-gate` is red"). The rows are held at each milestone gate, on the
reference machine: a sandbox's or the runner's number for a row is evidence, not the verdict.

**Speed is not the only thing held (PREC-02, 2026-12-24):** a fast answer that proves less is a regression too.
`bench.yml`'s `precision` jobs hold the share of definitions and references proved and answered, of wrong ones, and
of `complete` answers, all against javac on small, to pinned figures; only the owner accepts a worse one, but
for a small fall in `complete` that prevents a wrong one (`doc/bench/README.md`, "When `precision` is red").

**The reference machine is the owner's Mac, run idle** (the owner, 2026-12-23), and `just bench-rows` (BENCH-08) measures
the rows there, with `purge` for the two cold ones; it has not run on a Mac yet. The budgets came from a cloud VM
and may be loose there, so DEC-02 sets them again from it. **The cold rows do not hold M1:** a waiver is asked for only if they are over
on that machine.

**One row is waived for M1 (the owner, 2026-12-22):** the peak RSS of the syntax tier on large, measured
at about 499 MiB for one view (IDX-29). M1 may pass with it over. The budget stays 250 MB and the row stays "over"; it
is due as a fast follow-up, by the memory lane that starts right after M1, in parallel with lane PREC (§10.2).

---

## 2. The agent contract

### 2.1 The result envelope

Every navigation query returns one envelope (ADR 0014):

```jsonc
{
  "query": { "op": "refs", "uri": "file:///repo/.claude/worktrees/a/src/Billing.java", "line": 41, "col": 17 },
  "view": { "worktree": "file:///repo/.claude/worktrees/a", "head": "3f2c…", "generation": 118 },
  "target": { "symbol": "com.acme.Billing#charge(Money)", "status": "exact" },
  "exact":    [ { "uri": "...", "range": [41, 17, 41, 23] } ],
  "possible": [ { "uri": "...", "range": [ … ], "why": "receiver type unknown (var in lambda)" } ],
  "complete": false,
  "incomplete_because": ["module :payments not indexed", "deadline"],
  "not_covered": ["generated code is not searched (12 files use annotation processors): none found does not mean unused"],
  "freshness": { "synced_at": "…", "pending_events": 0 }
}
```

- **`exact`**: bound to the target with evidence (the resolver or the compiler).
  **A premise about the build that is not checked proves nothing** (ADR 0049, PREC-21): what the rules bind given such a
  premise is `possible` with the reason `the build has not confirmed it (<premise>)`, likely as a definition, and nothing is `complete` because of
  it. One is that classes are as they are written, where a tool of the build may change them (below). One is that another build of the worktree
  is compiled together with this one (PREC-23), wherever a name leads by a qualified name (an import, a full name, a supertype) from a file of one build into
  a file of another: a sample is mostly compiled against a published version of the library beside it, and `includeBuild` is not read. The nearest directory
  with a `settings.gradle` or `settings.gradle.kts`, a link too, is a build, as is its `buildSrc`.
  **Four say that a name means the file here and no other class of its name** (PREC-26), wherever one leads by a qualified name into another source root:
  that the build does not take the class of that name which a cached JAR has (`~/.gradle/caches/modules-2`, `~/.m2/repository`; §5.8): a published version of the repository's
  own library, or a copy; that no JAR has it which was refused, or, until the first look at the caches has ended, any (the reason then says to ask again); that Gradle's own API does not bring it,
  for a class in one of the packages that this API is known to have; and that a file below a `resources` directory is compiled at all, wherever it is used from but its own directory (a package's own directories below `src/<set>/java` are none, PREC-31).
  One is that `Enum` and `Record` have the members that `jfl` lists, for what a name in an `enum` or a `record` means that a later JDK may add to them; a field or a member type that the type
  declares itself hides it (JLS 8.3, 8.5) and is proved. The last is the standard source layout: a module's tests (`X/src/test/java`) are compiled against its main sources
  (`X/src/main/java`). It fails where a main file is excluded from compilation; where tests run against a published JAR of the module; where the test
  compilation generates a type of the same name, or takes one from a source directory outside the view; and where a library's class of that name
  comes before main's output. A current project model confirms it, and then such a hit is `exact`, never `complete`, under the three premises of §5.7,
  which the owner accepted on 2026-12-30 (PROJ-02).
  **Known limits**, each of which can make an `exact` or a `complete` wrong and is not noticed:
  - the view's files are what is compiled. An import means the view's type of that name, an exception to the rule above that the owner granted (ADR 0049): `exact` says that by Java's rules and
    this repository's files this is the declaration, provided that the class of that full name which the build compiles against is the repository's own. What speaks against it in reach is asked (above, PREC-26). It is not seen where the library
    was never downloaded to this machine, so a fresh clone has the exception with no check; where a build fetched the JAR after the last look at the caches; where the JAR is outside the two caches; and where a JAR
    of the caches names another in its manifest's `Class-Path:`, which is not followed. One into another build of the worktree is refused, but for four builds that are
    not told from what is around them: one that has only a `pom.xml`, which does not say whether a parent builds it with the rest; one whose `settings.gradle` Git ignores; one with a `settings.gradle.dcl`; and an included build with no settings file
    of its own (PREC-28). The files of one directory are compiled together;
  - **the build names the files of a source root together to the compiler, and leaves none out for a JAR's copy:** a class that is compiled wins over one on the class path, so an import inside one source root
    does not ask the JARs. javac 21 does so, and Gradle 8.14.3 and 9.9.1 with a full and an incremental compilation (2026-12-30); Maven by its documentation, not run. A file that is only found by `-sourcepath` loses to a newer JAR
    unless `-Xprefer:source` is given;
  - Gradle's own API brings the packages that it does in 8.14.3 and 9.9.1 (`jfl-application`'s `gradle_api`): a library that another version bundles is not known;
  - `Object` has the members that `jfl` lists;
  - a tool other than Lombok that changes written classes and gives no sign in the view (below): a plugin that Java code, a version catalog,
    a machine's settings or a convention plugin from elsewhere turns on; one that shows only in an import of a Java file that is not read (Manifold, in a file in another encoding); a processor that reaches into javac and is not known; a tool that
    rewrites class files which other code is compiled against;
  - a preprocessor that switches code on and off in comments: the file as written is not what is compiled;
  - Lombok's features are known as of 1.18.38, and a `lombok.config` above a directory that is reached by a link is not seen;
  - sources are read as UTF-8: one that is valid so and is compiled in another encoding may differ in names that are not ASCII.
- **`possible`**: a **sound superset** of the remaining candidates: syntax-aware matches by
  simple name and arity in every file that can see the declaring module, excluding comments and
  strings, each with the reason it could not be proved. A method reference (`Foo::bar`) matches
  by name whatever the arity.
- **`complete`**: `true` only when every module that can see the target's module is indexed and
  fresh at the pinned generation (§4.5). Then `exact ∪ possible` contains every reference in the view's
  files. Before
  the project model exists (M3), "module" means the whole worktree's source set, and `complete`
  requires every source file under it indexed and fresh.
  **A file with a syntax error** takes `complete` from every answer of the view, and what it may have lost or moved proves nothing
  (PREC-20): its types are as open as those outside the view. An error is what the parser reports, and what stands where
  Java has no place for it, which the grammar lets pass.
  `status` names the first five such files, those first that no diagnostic names, with the line that one of them goes wrong at (PREC-25).
  Such a file is read by its layout, by how its lines are indented (PROJ-12), and what rests on that is likely, with the premise `layout of a file with a syntax error` and the reason `syntax_error`: never `exact`.
  A compact source file (JEP 512) is no error; as a misplaced brace makes one too,
  it is known which methods it declares and not which type has which: they are `possible` implementations of every method of their
  name and parameter count, and no answer about what is below one of them is `complete`,
  nor one about what implements a method while a type stands in a body of such a file.
  **A tool that changes classes while they are compiled** (PREC-22; Lombok is known apart) makes a class more than its file shows: nothing
  is proved by such a class, by what is below it, or in its file, and what its text gives is likely, with the premise `classes as written`. A list
  of a view that has one is not `complete`, but for the references of what is used under its written name alone where AspectJ is the tool: a type, a field, an enum constant,
  an annotation's element, a `static` or `private` method, and a method or constructor of a `final` class, an enum or a record that is not itself changed. A plugin of javac may put a use anywhere. The signs: for the whole view, a plugin of javac in a build file (`-Xplugin:` with any name but Error Prone's,
  or one that is not written out), a plugin's service file, or an import from Manifold; for a project, AspectJ's compiler in its build file or one above
  it, or an `.aj` file of its own, once a file of the view adds a member or a supertype to a class (`declare parents`, `void Account.close() {}`,
  `@DeclareParents`, `@DeclareMixin`; a `.java` file with a syntax error, or one that is not read, counts as one that does, for such an aspect may be in it).
  An aspect with advice alone is no sign. A build file is read for its ASCII words, whatever its encoding, and one that has none is not known. What such
  a class is called stays proved: a tool does not rename it.
  **Code a build generates is outside it** (ADR 0043). When a file of the view uses an annotation
  processor jfl knows (`processors::PROCESSOR_PACKAGES`) whose code goes beyond that file, references and
  implementations say so beside the answer, in `not_covered`, left out when there is nothing to say. `complete`
  stays `false` for a target that such code may use while no file shows it: one whose file uses a processor, a
  member of a type that such a file names or of its supertypes, a method called through one of those, one that
  Lombok calls with neither name nor type written, a type such code may extend. What is not shown to be
  harmless counts. The rules, and what they leave as a premise, are IDX-52's card (`doc/tasks.md`).
  **Other JVM languages are sources too** (IDX-16): the listing classifies files by name through
  one allowlist (`jfl_application::source_tree::OTHER_JVM_EXTENSIONS`: Kotlin, Groovy, Scala,
  Clojure, Xtend, JSP and tag files, AspectJ, BeanShell, GSP, jte; each with its reason) and
  unions them with the tracked ones (`git ls-files`) as `.java` files are. They are entries of the
  generation, stat'ed, pinned, settled and rescanned like Java's, and read as text, never parsed:
  their names are held in memory only, so a restarted daemon reads them again before any
  `complete` (IDX-34). **A file that names the target of a references query gives `possible`
  hits**, one at each place, with the reason `named in a file of another language (Kotlin)`: the
  name itself, in code, a string or a comment, or another form its language reaches it by (`url`
  for `getURL`). They rank after every Java candidate. References withdraw `complete` with `N
  files in other languages not indexed` for the files that can see the target and may use it where
  no such name is: an operator, a constructor beside Groovy, any target beside AspectJ, any member
  where the file holds a word that has the language's own compiler generate code over another
  class's members (Groovy's `@ListenerList`, Scala's `export`); for a method, any file that names
  its type or a type below it that inherits it **in a class's header** (below), since a class there
  may lend the method to another supertype and never write it (`class K : Base(), Runnable`; IDX-55), except that Kotlin and Groovy lend no
  class's method that is not `public`; for a method, any Groovy file that may put an interface on an object at run
  time (`x as Runnable`, `asType`, `withTraits`, `ProxyGenerator`), which then calls the object's methods, and
  any file of the view, Java's too, that has Groovy's library do so (`ProxyGenerator`, `Traits.getAsType`, `DefaultGroovyMethods.asType`; IDX-66), in
  both cases of a Groovy file by a word outside its comments (IDX-62); a file that gives the target
  another name (an import with `as` or `=>`, a `typealias`) or calls a constructor by `super`,
  whose places are listed and are not all; and a file that cannot be read as names (not UTF-8, too
  large, unreadable, or with a character, an escape or markup not on the allowlist, per language,
  of those that leave a name as it is written). Implementations list no such place and **withdraw
  `complete` for every file that names the type or one found below it in a class's header**: it may declare a subtype,
  whose own subtypes need not name the target; for an interface's method, one that names a type above
  one found, too, whose class may lend the method (IDX-55), its own file name among the names, since a Groovy script's
  class has no other; references of the type give the places. **A class's header** (IDX-54) is told in Kotlin, Groovy and a `.jte` template from
  what is before the name: `class` or a word like it, or anything that is not on a list of what no supertype follows (`(b: Base`, `val b: Base`,
  `return Base`, `import a.Base`). So every doubt counts: a comment that may hide one, an annotation, a quoted name, any escape, a Groovy or `.jte` file with a `\u` in it, a file with a
  `typealias`, with Kotlin's `by` in a class's header or with members generated. In the other languages every place counts. The rule,
  each line with the case that breaks a narrower one, is IDX-34's card (`doc/tasks.md`). Workspace
  symbols withdraw it when the view holds any; definitions and hover when any can see the
  request's file and the binding is not proved exact, and even a proved one when an AspectJ file
  can see it (inter-type declarations and `declare parents` add members and supertypes to Java
  classes). Gradle build scripts (`*.gradle`, `*.gradle.kts`) and the sources under a build's
  `buildSrc` (at the root, or beside a settings file) count only for a file in build logic: under
  a `buildSrc`, or below a directory other than the root that holds a settings file. A script
  below a `src` directory is a source instead, and counts for every target: Gradle compiles a
  precompiled script plugin with its project's classes. **A known limitation until the project
  model (M3):** that rule is by directory, and build logic can compile sources from elsewhere
  (`buildSrc` with `srcDir("../src/main/java")`, an included build whose source directories lie
  outside it, `buildscript { classpath files(...) }` naming a project's output), an included build
  without its own settings file (Gradle 8 refuses one) is not recognised, a script can load a
  project's class by its name at run time, and a precompiled script plugin can lie in a source
  directory that is below no `src`; a build script's use of such a declaration is then not
  counted. **What `complete` does not promise about these languages** (IDX-34's premises): a name
  computed at run time (Groovy's `obj."$name"()`, Clojure's `bean`, reflection); an interface put on an object by
  `java.lang.reflect.Proxy`, by a script engine (`getInterface`), by code made from strings (a template's text too, also in a file named `.groovy`, where the `${…}` of what reads as a comment is run; IDX-62), or inside a compiled library; a forwarder that
  names no method (Kotlin's `by`); a Groovy script's base class that only the compiler's configuration names, in a view that holds the source of `groovy.lang.Script` itself; code that an annotation, macro or compiler plugin of another
  library generates (Grails' in a Groovy file, a Scala macro annotation, an Xtend active
  annotation of one's own), or that such a library runs by reflection; a file behind a symbolic
  link, which is not read (as Java's); a lambda that implements an interface, unnamed in Java too (Kotlin names it: `Shape { 1.0 }`);
  a file that the compiler version which builds it refuses, which has no classes; a later version's syntax that puts something new before a supertype (checked with the parsers of Kotlin 2.0.21, 2.3.21 and 2.5.0, Groovy 2.5.23, 3.0.24, 4.0.28, 5.0.0, 5.1.3 and 6.0.2, and javac 21; `.jte` files run with jte 3.2.1);
  names in tag library descriptors, XML, and files a page includes under another extension; a
  language outside the allowlist. **Nor of Java itself:** a use by reflection (`Class.forName`, `getMethod`) or by a name in a configuration file is no
  reference; nor is what AspectJ's woven code calls by itself (the factory that `@DeclareMixin` marks, and the constructor and methods of a `defaultImpl` class); and which annotation processors generate code, and that none is told of a type by its own configuration, is as IDX-52's card has it.
- **`incomplete_because`**: a non-empty list whenever `complete` is `false`. An answer with no
  hits and no completeness statement is never returned.
- **`view`** names the worktree, its `HEAD` and the generation the answer was computed at.

The envelope is a `jfl-domain` type; its JSON form is a `jfl-protocol` golden (§6.6).

### 2.2 Per operation

| Operation | Precision rule | What fills the gap |
|---|---|---|
| definition | `exact` when proved | **Bounded ambiguity**: when the owner type is proved but the overload is not, all overloads of that name in that type. Never a candidate that shares only the name. LSP may send a likely one where none is proved (ADR 0045, §2.5) |
| references | `exact` plus the `possible` superset | Recall matters most: agents use references for impact analysis before changing a signature |
| hover | Signature, Javadoc, declaring type and module, and a status line: `exact`, `ambiguous (3 overloads)`, `likely, not proved: <why>` or `unresolved: <reason>`; for a declaration also the reference summary, `12 proved, 3 possible, complete`, or how many places in other files it did not check (LSP-23), or `incomplete` with its own reasons, those that pass marked `for now` (§2.5) | Replaces a file read and gives the LSP carrier its only completeness channel |
| documentSymbol / workspaceSymbol | Declarations from the syntax index; candidates are fine because this is search | n/a |
| implementation | Proved subtype edges in `exact`; same-name types that extend an unresolved supertype in `possible` | n/a |
| call hierarchy | As references, from call sites; virtual-dispatch targets listed and marked | n/a |
| diagnostics (push) | Syntax always. Semantic only from `javac` with a known classpath (§3), never from the resolver | With no classpath: no semantic diagnostics, and hover and `status` say why |

### 2.3 Positions and encodings

- `jfl-domain` stores byte offsets into the file's UTF-8 bytes plus a line index. Conversions to
  and from (line, UTF-16 code unit), (line, UTF-8 byte) and (line, Unicode scalar) are pure
  functions in `jfl-domain`, property-tested for round trips, surrogate pairs, the three line
  terminators of LSP 3.17 (and JLS §3.4: `\n`, `\r\n` and a lone `\r`) and a final line without a
  newline.
- The LSP carrier negotiates `positionEncoding` (LSP 3.17): `utf-16` unless the client offers
  `utf-8`. The CLI takes and prints `file:line:col` with 1-based lines and 1-based UTF-8 byte
  columns, matching `rg --column`; `--json` ranges are 0-based (line, UTF-16 column) like LSP, and
  the JSON says so in a `position_encoding` field.
- A position past the end of a line or file is a refusal with a typed error, never a clamp that
  silently answers for another symbol. LSP 3.17 alone asks for one: over LSP a column past its line's
  end is that end, on the text the answer is from, so in the daemon and never by `jfl lsp` on its copy
  of the document. A line past the end is refused there too (`PositionOutOfRange`, -32012).

### 2.4 The CLI carrier

The second carrier (M2, ADR 0034): `jfl` in the plugin's `bin/`, so the Bash tool calls it bare,
with the full envelope:

```
jfl def   <file>:<line>:<col>|<name> [--json]
jfl refs  <file>:<line>:<col>|<name> [--json] [--exact-only]
jfl hover <file>:<line>:<col> [--json]
jfl sym   <query> [--kind class|method|field] [--json]
jfl impls <file>:<line>:<col> [--json]
jfl calls <file>:<line>:<col> [--incoming|--outgoing] [--json]
jfl diag  <file> [--json]        # waits for the javac worker, with a deadline
jfl status [--json]              # coverage, environment, pending events, why incomplete
jfl sync  [<path>]               # freshness barrier; not taught to agents
jfl daemon [--state-dir <dir>]   # the daemon itself (normally spawned on demand)
jfl lsp                          # the stdio language server (§2.5)
```

- **Built in this order** (DEC-06, ADR 0042): `refs`, `sym`, `status`; then `def`, `hover`, `impls`; `sync`
  last (all IDX-13). `calls --incoming` comes right after M2 (IDX-35), `calls --outgoing` after SEM-03 (REL-01);
  until then it is an error that says why, never an empty list.
- **`refs` and `def` also take a name**: `Type#member`, or a `sym` query that matches one symbol. An
  ambiguous name lists the candidates and exits `1`.
- Output is compact by default, and the compact form is what the skill teaches: grouped by
  file, one line per hit, `exact` first. An oversized
  answer shrinks in steps, to counts per file and then to a total, and always says which step it
  is and what it left out. It ends with one line that holds the counts, `complete` and, when it is not,
  why. `--json` prints the full envelope and is never cut (DEC-06, IDX-13).
  The JSON shape is versioned (`schema_version`) and
  golden-tested; fields are only ever added (§6.6).
- Exit codes: `0` answered (whatever `complete` says), `1` no such symbol, or a name that
  is ambiguous, `2` usage error, `3` the daemon could not be reached or started, `4` deadline
  passed with no answer.
- **`jfl status`** is built (the first slice of IDX-13): it asks the running daemon for every open view and starts none, so it exits
  `3` where none runs; `4` after 10 s without an answer; a daemon of another major is left running, and its refusal is printed with `3`. `--json` is
  the daemon's result byte for byte. The text is for a person: worktrees with the files read and what is known to keep an answer from being complete (never that one would be: only a question looks for the changes that nothing told of), the cached JARs that
  make imports likely, each build's Gradle model with what stands in the way, and the command that makes one. Nothing that does not print is written. The answer goes to stdout, why there is none to stderr.
- A plugin skill tells the agent when to prefer `jfl refs` over grep: before changing a
  public signature, before deleting a member, and whenever completeness matters (IDX-14).

### 2.5 The LSP carrier

The first carrier (M1, ADR 0034), lossy and best effort (ADR 0040: the CLI is the complete,
labelled interface); it maps the envelope onto plain LSP 3.17:

- `textDocument/references` returns `exact` first, then `possible`, ordered so a truncated read
  still sees the proven ones. `initializationOptions.referencesMode` (`exact` | `superset`)
  defaults to `superset` (DEC-06, the owner, 2026-12-21). `possible` comes nearest the asked
  position first (the asked file, its package, the files importing the declaring type, the rest;
  ranked by the daemon) and is **cut to the 50 nearest by default**; `exact` is never cut.
  **What only the build has to confirm** (`build_unconfirmed`, ADR 0049) comes right after `exact`, however far it is, and the default neither cuts nor counts it (PREC-21);
  a limit that a client names is of all `possible` ones, these first, and `referencesMode: exact` leaves them out.
  `initializationOptions.referencesLimit` sets another limit (a positive integer) or none (`0`);
  absent or invalid is the default. Both defaults are the server's
  (`translate::DEFAULT_REFERENCES_MODE`, `DEFAULT_REFERENCES_LIMIT`), so every client gets them.
  Why 50: on small's common names it costs about 3k tokens of LSP JSON at p95 where the whole
  superset costs about 33k, and rare names are never cut (`doc/bench/README.md`). The cut is
  said with `window/showMessage` and in hover's counts (LSP-07).
- `textDocument/hover` carries the status line, the only completeness channel LSP has; on a
  declaration it also gives the reference counts, whether those counts are complete, and that
  the references list may be cut. It checks the candidates in the declaration's own file alone and says of the others that they are not
  checked, never that they are unproved (LSP-23). After a list of the same generation it says that list's numbers, for the list cannot mark
  what is proved; not of a field with generated accessors, nor where a model of the build is current. Incomplete counts say why (LSP-11), since the status line's reasons
  are the definition's: `incomplete: 154 files in other languages not indexed` lasts,
  `incomplete for now: deadline` is worth asking again. Up to three reasons of each sort are
  spelled out, the rest counted; the status line's, when all of one sort, are `as above`. On a view that
  is not watched, or cannot hold a cookie, unseen changes last: no later answer can settle them. A reason may name
  no module, path or class that hover does not show already: before M3 every view is one module.
- **A list known to be short is an error, not a list** (LSP-09; a short list that looks whole is worse).
  The LSP result has no place for what it misses, so `jfl lsp` asks for the whole list and the
  daemon refuses while a hit may be missing. While the worktree is being indexed, references wait
  for the files that write the target's name, which are found by a scan and indexed first, and
  implementations for every file; the session asks again until its 8 s are nearly up, then answers
  `ServerCancelled` (-32802) with how many files are left and "ask again". A file that changed while the
  list was made is waited for the same way. Where asking again would not help it says so at once and to
  search the text (`RequestFailed`, -32803): the file asked about cannot be indexed (not UTF-8), the type
  whose implementations are asked is not declared in the indexed sources and none is found by its name, none is found in Java
  and a Kotlin or Groovy file is seen to extend the type or one below it (LSP-22), or, with every file indexed, the
  hits' files could not be read within the 2 s deadline. Proofs that ran out of time refuse nothing: their
  hits are `possible`. A list waits without holding up the session's other requests, each of which waits for
  one list at most, also on a settled view; when the client leaves, the lists that wait are given up. A daemon
  of an older build (before protocol 1.4), which every upgrade meets, cannot say whether a list is whole: one it does
  not call complete is refused with `RequestFailed`, saying to end that daemon. The CLI keeps the partial, labelled envelope.
- **What a list still leaves unsaid:** `possible` hits cut by `referencesLimit` are told only by
  `window/showMessage` and hover, the first saying also when time or the proofs' allowance (§2.7) ran out before some of them were checked, so that
  proved uses may be among those cut; more than 20,000 candidates are capped, which hover says; a
  binding that is not proved yet, because the view is partly indexed or time ran out, makes a hit
  `possible` that a later list has as `exact`; a use in a file that cannot be indexed (not UTF-8, too large)
  is missing, which the CLI's reasons and `window/showMessage` say, and hover shows only as a view that stays partly
  indexed; an
  import spelled with Unicode escapes may be missing, and a local class so spelled, which `window/showMessage` says; implementations of a type declared outside the
  indexed sources are found by its name, not through another such type. Reasons true of nearly every answer (other languages, implicit uses,
  generated sources) are hover's alone. Hover does not have them for implementations: it counts references, and a Kotlin class below a
  Java subtype never writes the target's name, so the counts are rightly `complete` where a list of implementations is not. A list that is sent may
  lack such a subtype, or a generated one, and a search with hits another declaration: LSP cannot say so, the plugin's skill does, and
  the CLI's envelope carries `complete` and its reasons (LSP-22). A list shorter than hover's counts is not whole (the
  plugin's skill says so). A list of implementations cut at the same 20,000 is said by `window/showMessage`, since hover does not count them.
- **A symbol search and an outline are not sent as `[]` for want of looking** (LSP-21): an agent reads that as "there is none". They use
  the list's two errors, with the same waiting:
  - *While files are not read yet,* a search is sent once it found the very name asked for, with a `window/showMessage` that files are left. An
    agent that has a hit goes on with it; an error would send it to a text search for what is already found, on a large
    repository for as long as the first indexing takes. The price: another declaration of the same name may be missing, and the client
    probably does not show the message. To make that rare, the files called by the name are read before every other, and a search waits for them.
    Without the very name the search waits, also when names like it were found, and ends in `ServerCancelled`, which then has up to five of
    them with their files.
  - *An empty query,* which Claude Code is reported to have sent for `workspaceSymbol` in some versions (not recorded here), asks for no name:
    it gets the first 100 of what is read, cold or whole, and the message says that it is cut. It waits only while nothing at all is read.
  - *With every file read,* a search that found something is sent, and the cap of 100 is said by `window/showMessage`. An empty one is
    `RequestFailed` when a file that is not searched, or not in full, may write the name: one of another language, that does not parse, or
    that cannot be indexed. No such file, and `[]` is the answer: a repository that has such files hears of them only when they matter. A
    query over 256 bytes is `RequestFailed`.
  - *An outline* of a file that is not read yet waits; of one that cannot be indexed it is `RequestFailed`. A file with no declarations has `[]`.
  - *A daemon before protocol 1.5* cannot refuse: a search without the very name, or an empty outline, that it does not call complete is
    refused as its lists are.
- **What a client sees** of every reason, for every method, is one table that is run as a test:
  `crates/jfl-composition/src/daemon/lsp/losses.rs` (LSP-19).
- `textDocument/definition` returns one location, or the bounded overload set; where nothing is proved it
  returns the likely one (ADR 0045): what the scope rules bind, one declaration or a type's overloads, five at most, and never
  a candidate that only shares the name; otherwise an empty list. Behind a value whose type is proved and whose member is not, it is the members of that type, its own and
  what it inherits, that take the number of arguments (PREC-13). For `new T(…)` that is
  the constructor its argument count leaves, or `T`. The name in a static import means every static member of it that the file
  may use (JLS 7.5.3), so of more than five the first five are returned, and hover says of how many (PREC-27). Where a type that is not read may have the method (one above, one
  that a static import names, or an anonymous class around the call), a call that none of them can take, by the number of its
  arguments or by a literal, is sent none (PREC-18). Where a JAR of the local cache has the type and the name, the view's candidates are
  not sent either; where every such type is read and none has the name, they are (PROJ-11, §5.8). LSP cannot
  mark it as unproved: hover's status line on the same use does.
- `textDocument/documentSymbol`, `textDocument/implementation`, and `workspace/symbol`, which searches one worktree: that
  of the document the client last opened, changed or asked about, else the root's (LSP-17). The request carries
  a query and no document. Claude Code's tool takes a file for every operation, `workspaceSymbol` too, but the
  file reaches the server only when it was not open yet (read from the client's strings, 2.1.357, not observed). **A
  limit of the carrier:** agents of one session that ask in turn from different worktrees can get each other's
  symbols; each hit's path shows whose they are (the plugin's skill says so).
- The call hierarchy in two parts (DEC-06, ADR 0042): `prepareCallHierarchy` and `incomingCalls` right after M2
  (IDX-35), `outgoingCalls` after SEM-03 (REL-01). LSP has one capability for all three, so between the
  two `outgoingCalls` answers an error that says why, never an empty list.
- Nothing the client's LSP tool cannot call (§1.4).
- `textDocument/publishDiagnostics` carries `version` (§3.2).
- Base protocol: `Content-Length` framing with a maximum frame size (default 16 MiB, refused
  before allocation), UTF-8 JSON, `$/cancelRequest` honoured (`RequestCancelled`), `$/progress`
  only when the client offers a token, `initialize` answered in under 200 ms against a warm
  daemon and never blocked on indexing, `shutdown` then `exit` (exit code 0; 1 without
  `shutdown`), unknown requests `MethodNotFound`, unknown notifications ignored.
- Document sync: `didOpen`/`didChange`/`didClose` maintain overlays (§4.4); disk wins over an
  overlay once the file is no longer the one its text was said over.

### 2.6 Plugins and distribution

- Claude Code's `.lsp.json` is strict: an unknown key fails validation and the plugin does not
  load. `claude plugin validate` does not read `.lsp.json`, so a test holds it to the documented
  keys, and `requestTimeout` sets the minimum Claude Code version, v2.1.288 (`doc/plugins.md`).
  Only documented keys are used:

```json
{
  "jfl": {
    "command": "jfl",
    "args": ["lsp"],
    "extensionToLanguage": { ".java": "java" },
    "startupTimeout": 5000,
    "requestTimeout": 10000,
    "diagnostics": true
  }
}
```

- Two plugin variants (claude.ai and Cowork refuse a plugin with a top-level `bin/`): an
  **LSP-only plugin** (M1, LSP-05), with a short skill on reading its answers
  (DEC-06); a **CLI plugin** with `bin/jfl`, the skill and the LSP entry,
  for the terminal and IDE (M2, IDX-14). For
  cloud sessions (where Claude Code starts no plugin language server) the binary is installed by
  the environment's setup script and only the skill ships (IDX-14, LSP-05).
- `AGENTS.md` (IDX-14) is the guide for agents that *use* `jfl`; `CLAUDE.md` is for agents that
  build it.
- Releases ship archives for the three targets of §1.6 with checksums, an SBOM and provenance
  (REL-06).

### 2.7 Deadlines and partial answers

Internal deadlines sit well below the client's `requestTimeout`: 300 ms for definition and hover,
2 s for references and symbols. References read every candidate's text before they prove any, so what the deadline
cuts first is precision, not hits. Their proofs also have an allowance (`QueryConfig::proofs_allowance`, PREC-03; ADR 0044):
the candidates' files are parsed nearest first, and none is begun once 4 MiB are parsed, each file counted as 4 KiB more. It is a
measure of work and not of time, so an answer does not depend on the machine's load; a use it does not reach is `possible`,
says "not checked: nearer files used up the allowance for proofs", and leaves `complete` as it is. At the deadline the daemon returns what it has, with
`complete=false` and `incomplete_because: ["deadline"]`, never a hang. The server may start
mid-task on the first `.java` touch, so index loading continues in the background after
`initialize`, and early answers are partial and say so. It also continues while questions keep coming: the
daemon reads one slice of the view asked about last after a question it answered, but skips it once questions wait for a
second, down to one slice every two seconds (IDX-56). Over LSP a references or implementation list does not come early
and partial: it waits, or fails saying so (§2.5, LSP-09).

---

## 3. Semantic diagnostics

### 3.1 javac workers

One long-lived JVM per `EnvironmentKey` (§5.4), shared by every worktree with that environment.
It runs `javac` through the `JavacTask` API with `-proc:none` by default and `-implicit:none`,
compiling the edited file with the worktree's source roots as `-sourcepath` and the module's
classpath. The worker (`java/javac-worker/`) is **our own, small** (ADR 0036): it keeps one javac
context warm across compiles (the technique of
[java-language-server](https://github.com/georgewfraser/java-language-server) and the JDK, read as
reference only, no code copied), falls back to a fresh compiler when reuse fails, is tested on JDK
17, 21 and 25, blanks method bodies in dependency sources (if EVAL-10 shows javac checks them under
`-implicit:none`) and reads class folders from earlier builds. It loads **scip-java's javac
plugin** 0.14.2 (Apache-2.0, run, not bundled), so a compiled file can also yield compiler-exact
occurrences for the resolver (§5.6). It speaks length-prefixed JSON
over stdin and stdout; `jfl-adapter-javac` owns the pool and starts workers through `jfl-process`
(§6.5). How the worker is built and shipped (source-file launch or a prebuilt jar) is decided in
SEM-04's ADR.

### 3.2 Publication and staleness

An edit (a `didChange`, or a disk change seen by the freshness stat) triggers a compile. Results
are published as `publishDiagnostics` tagged with the document version they were computed for.
A result for an older version than the newest published or pending one is dropped; a result is
never published over a newer one. A document's diagnostics also depend on the files its compile
reads, so results are ordered by an input epoch per document, bumped on every change of any of
its inputs (every file javac read, and every name it looked up and did not find: a file created
later is a change) and on every `didOpen` (a client may number a reopened document from 1 again), never
by the LSP version alone; every change makes a compile pending at once, so only a result for the
current inputs is published. Diagnostics of disk content newer than the client's overlay carry no
version; only open documents get diagnostics, and a close publishes an empty set. A document is
checked by the language its name says (the registry, never `didOpen`'s `languageId`); one in no
indexed language is not parsed, and gets one information remark that it was not checked, never
an empty set that reads as clean (IDX-17). The request
path never waits on the JVM: diagnostics are push, not request. `jfl diag` waits for the current
version's result with a deadline. Modelled in `formal/diagnostics.qnt` (§7.3).

### 3.3 Annotation processors

With `-proc:none`, Lombok and MapStruct produce false errors. Processors are detected from the
project model (§5.7). When generated sources exist on disk, their roots join the source path.
Otherwise errors on symbols those processors generate (unknown members of `@Data` and `@Builder`
types and the like) are suppressed and marked in hover. A false compile error is never shown as
authoritative.

### 3.4 Lifecycle and budgets

Workers spawn lazily on the first edit in a known environment, are evicted after an idle period,
are capped in number (LRU), and restart on crash with a backoff. Budgets come from E3 (§9.2):
p50 and p95 single-file latency, worker RSS, and the number of distinct `EnvironmentKey`s 10
real worktrees produce (likely 1 to 3). Whether semantic diagnostics ship in v1 or fall back to
"on save, best effort" is DEC-05. Without a known classpath: syntax diagnostics only, and
`status` says why.

---

## 4. Worktrees, views and freshness

### 4.1 Binding per URI

Each request's file resolves to the innermost enclosing worktree root (the directory holding a
`.git` file or directory, confirmed once with the repository probe and cached per root; the walk
up to it is a `stat` per directory, redone per request so that a worktree or repository created
inside a resolved directory is seen at once). One connection never implies one view: a subagent's
request may name another worktree's file. A **view** is the daemon's state for one worktree root (ADR 0017).
A root is named by its canonical path (links resolved), so a request is bound by its file's
canonical path, and the answer names the root and every file under it as the request spelled the
root: a path through a link at or above the worktree (macOS's `$TMPDIR` under `/var`, a link to
`/private/var`) is answered in the client's own spelling, never refused, and a client's open
document is matched to a request or a hit by its canonical path as well as by its spelling, so
the refusal of a hit in a modified document (§4.4) never depends on spellings (FND-17).

A view is of the directory it was opened on, not of its path (IDX-30): agents delete worktrees and make
others at the same paths all day. The view is closed, and everything it owns freed, once that
directory is no longer a worktree's root at the path: deleted, moved away, replaced, or its `.git`
gone or naming another repository. A request looks at the root before it starts, so a worktree made
again is never answered from the old view; the daemon's tick has every open view's looked at, so one
nobody asks about again is freed within seconds. Nothing waits for that look, and there is one at a
time for all views, so the slowest filesystem among them sets the pace: a view is freed at most two
whole looks after its directory went (24 s measured with 50 views at 100 ms a call), and while one
hangs, keeping one thread, only requests close views. A view in use is closed after the
request, and a root that could not be looked at (permissions, an unmounted or hanging filesystem) keeps
its view. Another filesystem mounted over the root is a lost watch: the view goes on over what is there
now, read again. The view opened next at the path starts at generation 1, so a generation number
compares only within one opening. Views whose worktrees exist are never closed (§5.9).

### 4.2 Nested worktrees

Agent worktrees land inside the main checkout (`.claude/worktrees/<name>/`). When scanning a
worktree, any directory holding a `.git` file (a linked worktree) or a `.git` directory (a nested
repository) is skipped, and so is `.claude/worktrees/` explicitly; otherwise `workspace/symbol`
returns one copy per agent. A request inside a nested worktree binds to that worktree, never to
the parent. When a nested worktree goes, nothing of it joins the parent; when only its `.git` goes, what
is left is the parent's (IDX-30), except below `.claude/worktrees/`, which the parent never lists,
tracked files there included: a request for a file left there is refused, as in no generation.

### 4.3 Freshness per request

Before answering, the daemon stats the request's file plus the worktree's `HEAD` and index
(`$GIT_DIR/HEAD` and `$GIT_DIR/index`; for a linked worktree under the common directory's
`worktrees/<name>/`). A change triggers a targeted reconcile: `git diff --name-only` against the
last-seen tree plus `git status -z`, then re-summarise what changed. Filesystem watcher events are
hints that start the same reconcile early; the stat catches checkout, rebase, reset, stash and
commit without a tree walk. `jfl sync` is the explicit barrier: it returns once every pending
change is in a published generation. A request stats `HEAD` and the index again when it pins, and
a `complete=true` answer also needs its view's watcher trusted and caught up to the request
(ADR 0037, Accepted 2026-11-18: a cookie through the in-order event stream; git's racy-mtime rule in every
stat). **On macOS the cookie says nothing of a file that a program has written into and still holds open**: its event may come
after the cookie's. Until IDX-83 stats every file there, `complete=true` holds on macOS under the premise that no program still
holds open a Java file that it has written into (the owner, 2026-12-31; ADR 0051). A filesystem mounted or unmounted inside a view raises no watcher event; on Linux the
watch reads the process's mount table (`POLLPRI` on `/proc/self/mountinfo`) before it hands out
each hint, and a change bearing on the view's root is a lost watch: re-watch, rescan, and the
mounted filesystem is a gap of the listing (IDX-22).

A request that names no file (`workspace/symbol`) has no file to stat. It lists nothing either: it
rests on the rest of the evidence a complete answer needs (the cookie back, the watch up and the
view certain, `HEAD` and the index unchanged), and asks for a full rescan only when the watch cannot
be relied on or the last listing left gaps that another may not have (LSP-10; one that stays: a name of which
Git's spelling is not known, IDX-46). The Git stat includes the common directory's
`info/exclude`, whose patterns a listing applies, and the repository's configuration: when that moved, Git is
asked again whether those patterns ignore case (`core.ignoreCase`, on by default on macOS) and, for macOS's Git, whether it
composes names before they are compared (`core.precomposeUnicode`, likewise), and another answer is a change of the view (IDX-43,
IDX-46). A listed path is always spelled as the disk has it.

What `complete=true` covers is every change made through the view's own paths (ADR 0041), on macOS under the premise above.
That the watch hears them is checked, not assumed: each directory a listing admits has to be covered
by the watch, or the watch counts as lost. What decides the view and can change with no event is
stat'ed before every pin: tracked files the listing leaves out, files and ignore files with more than
one name or mounted alone, and the `.git` that makes a directory a
nested root or would (one per nested root, and one per directory above a tracked file left out). A `lombok.config`
in such a directory is stat'ed too, there or not, and those above the root are read again (IDX-68). A
path with a symbolic link at any component below the root is not in the view, however it was found:
it counts as a file that is not there, until a real one is (IDX-39). A pin stats at most 4,096 of
these, at 1 to 2 µs each (about 10 µs for a deep path where a sandbox refuses `openat2`). Past that no answer is complete, the reason
says of what there is too much, and each pin takes the next 4,096 in turn, so the view is whole again
once they are gone; a request that names no file rescans. FAT and exFAT keep no `ctime`, so a view on
them is never complete. The limits are listed once, in `doc/formal-models.md` ("Not modelled yet").

**What the build's model rests on** is more than the view's sources, and most of it no listing reads, so the watch tells of every
change below the root but in `.git` and the agents' worktrees (PROJ-02). The view then counts it for the build unless it is known to
be of a file that no look reads: a source or a resource below a source root, that is neither a JAR, a `module-info.java`, a
`.gitignore` nor a build file, and in no included build. A directory counts anywhere. Such changes are told as one hint however many
they are, and make neither a listing nor a new generation. What the watch does not cover (tool state and build output directories,
the agents' worktrees, a JAR on a class path that Git does not list for this worktree, a file with a second name, the model's own
file, the user's Gradle settings) an answer stats itself, and only one that would rest on it. A project, an included build or a
listed file that is a nested repository's or behind a link makes no model current; a JAR on a class path may lie there.

### 4.4 Shell edits and overlays

Agents edit through tools that write to disk, so disk wins over any stale buffer. An open-buffer
overlay (from `didOpen`/`didChange`) applies only while the file's mtime is the one seen when the
client said that text; any other mtime, an older one too (`mv`, `cp -p`, a clock set back), is a later
disk write and replaces it. `jfl lsp` looks when the client's message reaches it and sends the mtime with the
text (LSP-16), also to a daemon that gets it later: at its start, or after a restart. Overlays belong to the connection that
opened them and die with it (§5.2).

### 4.5 Generations and the coherence contract

A view's index advances in **generations**. A reconcile builds generation N+1 beside N and
publishes it atomically once every summary it names is stored; until then requests keep reading
N. A request **pins** one generation at its start and computes its whole answer from it: no
answer mixes two generations. Generations of a view increase strictly. "Latest disk state" is
best effort unless `sync` ran, except that a change the request's own freshness stat observed is
always in the pinned generation (§4.3). Modelled in `formal/views.qnt` (§7.1).

### 4.6 Repository identity

A repository is identified by its Git common directory (`git rev-parse --git-common-dir`,
canonicalised); its worktrees share it. Caches are keyed by content (§5.4), not by path, so
worktrees at different commits share every unchanged file's summary: on disk through the store, and
in memory, where a summary is held once per key while any view holds it (IDX-29).

---

## 5. Runtime architecture

### 5.1 Processes

```
Claude (LSP tool) ──stdio──▶ jfl lsp  ─┐
Claude (Bash)     ─────────▶ jfl refs ─┴─unix socket─▶ jfl daemon
                                                     ├─ view registry (per worktree root)
                                                     ├─ syntax index (tree-sitter, per file)
                                                     ├─ resolver (choice from E2)
                                                     ├─ JAR/JDK API index (shared, by checksum)
                                                     ├─ project model (Gradle, by our init script, cached; §5.7)
                                                     └─ javac workers (per EnvironmentKey) ──▶ javac-worker JVMs
```

The daemon is where the expensive shared things live (JAR and JDK indexes, the Gradle model,
`javac` workers), and it lets several agents share one copy. `jfl lsp` and the CLI subcommands
are thin proxies: they own no index (ADR 0016). This topology is essential, not an optimisation:
Claude Code starts one language-server process per subagent
([claude-code#64536](https://github.com/anthropics/claude-code/issues/64536)), so anything that
owns an index per process pays for it once per agent. Biome's `lsp-proxy` and Plumb's shared
daemon are the closest published shapes (§16).

### 5.2 Daemon lifecycle and the single owner

- **One daemon per state directory** (default: one per user; `--state-dir` overrides). It holds
  an exclusive lock on `<state-dir>/daemon.lock` for its whole life; a second daemon on the same
  state directory exits with a clear error.
- **Spawn on demand.** A proxy that finds no daemon takes a short spawn lock, starts
  `jfl daemon` detached (its own session) through `jfl-process`, and waits for readiness with a
  bounded budget through sccache's notify-socket handshake; two proxies racing start one daemon.
  The lock is std `File::try_lock`; a pid file is never trusted (ADR 0021). A proxy that finds
  the spawn lock held waits for it within its call's deadline, at most its spawn budget at a time
  (a running holder's longest hold), connecting again in between; a holder that never lets go (a
  suspended `jfl`) ends the call at its deadline with an error naming the lock (IDX-12b).
- **Reconnect.** A proxy that loses its daemon (crash, upgrade, idle exit) reconnects, spawning
  if needed, and re-sends its open documents; a request in flight is answered with an error the
  client can retry, never silently dropped.
- **No ghost buffers.** Overlays and per-connection state are keyed by connection; a closed or
  dead connection's state is dropped, and a restarted daemon starts with none.
- **Shutdown.** SIGTERM or an idle period with no connection: take the proxies' spawn lock
  (waiting while a proxy spawns, at most 15 s or until a second SIGTERM, then going on without
  it: a held spawn lock delays the exit, never prevents it), stop accepting, cancel running queries, stop workers, remove
  the socket, release the lock and then the spawn lock, exit 0; a connection's end comes after
  the release. A proxy refused meanwhile waits for the spawn lock instead of spawning a daemon
  that could only fail the lock still held (FND-18: it used to spawn one, and again at once, for
  as long as the shutdown lasted, an upgrade's stop of the old daemon included).
- Modelled in `formal/daemon.qnt` (§7.2).

### 5.3 IPC and socket security

- A Unix domain socket in the state directory; never TCP. **The `0700` state directory is the
  access control.** It is created with `DirBuilderExt::mode(0o700)`; if it already exists, its
  owner must be the daemon's uid and its mode exactly `0700`, or the daemon refuses to start and
  names the path. The socket is bound and the lock file created inside it, then both are set to
  `0600`. That chmod comes after the bind (std and Tokio's `UnixListener::bind` take no mode, and
  `umask` is process-wide and racy in a threaded daemon), but the window is harmless because no
  other user can traverse the directory; macOS ignores socket-file permissions on `connect`
  anyway. Each connection's peer uid (`SO_PEERCRED` on Linux, `getpeereid` on macOS) must equal
  the daemon's: the backstop if the directory check is ever wrong. A connection whose peer's
  credentials cannot be read is closed unserved and the next one accepted, never a reason to stop
  accepting: on macOS that is every peer gone before its accept (the proxy's second check
  connects and closes), since XNU reads the peer's pid from the live peer (FND-16).
- Socket paths are limited to about 104 bytes on macOS and 108 on Linux, and a state directory
  under a long `$XDG_STATE_HOME` or a sandbox's long `$TMPDIR` can exceed that. **Proposed
  (FND-08, for IDX-12), the policy the since-removed `jfl-jdtls` built and ADR 0028's amendment
  records:** the
  socket is `<state>/sock` when that path fits; otherwise it moves to a short private directory,
  `/tmp/jfl-<euid>/<key>.sock` (a fixed short base, not `$TMPDIR`), keyed on a digest of the
  canonical state directory so two state directories never share a socket. That directory is
  held to the state directory's rules: created `0700`, and an existing one refused unless it is a
  real directory (not a symlink) of mode `0700` owned by the daemon's uid; the peer-uid check
  applies as above. A path that does not fit even there is refused with the limit named, never
  truncated. The lock stays in the state directory.
- Frames are JSON-RPC 2.0 with the LSP base protocol's `Content-Length` framing, so the CLI, the
  LSP proxy and the daemon share one frame decoder (`jfl-protocol`'s, which checks the length
  before allocating), one message type (`lsp_server::Message`) and one trace format (ADR 0021);
  the adapters feed bytes to that decoder rather than use `lsp-server`'s own reader. **Result
  payloads take the typed path (orchestrator, IDX-03 review):** a response's `result` is
  serialized from `jfl-protocol`'s typed struct straight to the frame body and decoded from it
  (`codec::decode_response`); requests, notifications and errors may travel as
  `lsp_server::Message`, but no adapter round-trips a large result through `serde_json::Value`.
  `lsp_server::Response::result` is a `Value`, so carrying a result in it costs that round trip:
  measured by `just bench-protocol` (IDX-03), a 10,000-location `jfl/references` response takes
  about 9 ms to encode and decode typed and about 20 ms through a `Value`. A frame over the
  limit is skipped, not fatal: the decoder reports it and the carrier answers with an error and
  goes on. `jfl-protocol` defines the methods, payloads and limits; the declared length
  is checked against the maximum size before allocation; a version handshake opens every
  connection (§6.6). The daemon side is Tokio; the CLI client is std only, so it starts fast.

### 5.4 Cache keys

| Key | Derived from | Shares |
|---|---|---|
| `SyntaxKey` | file bytes digest, grammar version, summariser version (the card that last raised it, FND-21) | a file's syntax summary across every worktree and commit |
| `EnvironmentKey` | the ordered classpath and module path (each entry by content digest), JDK identity (vendor, version, `release` file digest), `--release`, semantic compiler flags, annotation-processor path and options | `javac` workers, library indexes, semantic results |
| `SemanticKey` | the file's `SyntaxKey`, the `EnvironmentKey`, and the digest of every declaration summary its resolution read | a file's resolution results, only within one `EnvironmentKey` |

A declaration summary's digest covers its **API** only: its identity, kind, modifiers, signature
(the header as written, annotations and their arguments included, since Lombok and other
processors change members), parameter types, supertypes, permitted subtypes and annotation names;
every enclosing type's header (its type parameters and bounds); its file's package and imports
(sorted); and for a type, its direct members' signatures. It never covers a byte range, Javadoc,
a field initializer or a body. A method-body edit therefore invalidates no dependent, while a new
overload, an added `@Getter`, a changed bound or a changed import does. The key is sound only
under these conditions, which bind the resolver (SEM-01) that records the reads:

1. **Every scope consulted is a read.** The resolver records each scope it consults to bind a
   name *and to prove the binding unique*, not only up to the first hit: the file's own types,
   the same-package listing, each single-type and on-demand import, the enclosing and inherited
   members, and the declarations it rejected for access. A scope is read as the **digest of its
   name set**: for a package, the sorted simple names of its top-level types across the visible
   modules; for an on-demand import of a type, the sorted names of its member types. A **miss**
   (a name found in no scope) is recorded the same way, as the digests of every scope it was
   looked up in, so a type added later to any of them changes the key. A candidate rejected for
   access is read by its API digest, so a change of its modifiers changes the key.
2. **A member's read includes its owner's**: reading `Box#get()` also reads `Box`, whose header
   holds the type parameters `get`'s types are resolved through (the member digest also carries
   it).
3. **Results name declarations by `SymbolId`, never by range**: ranges are not in the API
   digest, so a result is placed in its file at query time from the current summary.
4. **`SemanticKey` keys name-binding results only.** It never keys `javac` diagnostics, constant
   values (field initializers are outside the API) or Javadoc for hover; those read the current
   summary or the compiler.

`jfl-domain`'s `keys` and `summary` modules (IDX-02) implement the digest; SEM-01 tests the
conditions.

### 5.5 Storage tier

Infrastructure follows measurements. E1 (§9.2) measures a cold full-worktree parse and summarise
of the target repository; DEC-03 picks the tier:

| E1 result | Storage design |
|---|---|
| under ~3 s | per-view in-memory index, rebuilt on view open from a flat on-disk summary cache keyed by `SyntaxKey`; no snapshots or GC beyond an LRU size cap |
| ~3 to 30 s | add a shared baseline manifest per commit plus per-view deltas |
| over 30 s | full generational store with tombstones and reachability GC |

**E1 outcome (spike, measured 2026-11-16, [`bench-corpus.md`](bench-corpus.md)):** small and
medium repositories rebuild in memory at start (spring-framework 1.4 s cold on 4 cores, ≤ 2 s
everywhere at that size), so the first row fits them. A large repository does not (elasticsearch
8.7 s cold): above about 10–15k files or 50 MB of Java, per-file summaries are persisted, keyed by
blake3 with Git blob ids as a free pre-filter, so a restart costs a walk and a re-hash (0.1 s
warm, about 1.5 s cold) plus re-parsing only changed files. That is the "persisted per-file
summary" store of the first two rows, not the third. Re-hashing is the source of truth: blob ids
describe the index, not a dirty working tree. DEC-03 records the tier; EVAL-05 re-runs E1 on CI
hardware and the target.

DEC-03 (owner, 2026-11-18) took this default: the first row for small and medium repositories and
persisted per-file summaries for large ones. Whatever the tier, the store uses the
same crates (ADR 0025): `blake3` content keys, `postcard` summary blobs in a content-addressed
directory of our own, `fst` for name sets built once and kept (the reference-name postings and
`workspace/symbol`'s names are per-generation tables, below) and, from the second row, `rusqlite` (WAL) for
manifests and postings. The store is a cache: deleting the state directory loses time, never
correctness (§5.10).

**Memory on the large tier (orchestrator decision, IDX-02 review, 2026-11-17).** A summary as
`jfl-domain` lays it out measures about 10 KB (`just bench-domain-envelope`) for spring-framework's mean file (25 declarations,
about 240 identifier uses), most of it reference sites; held whole in memory that projects to
about 311 MiB for elasticsearch's 33,850 files (9.6 KB per file; 325 MiB at the 10.1 KB
measured once declarations kept `permits` and annotations apart), past §1.7's 250 MB syntax-tier budget, which is
**unchanged**. So on the large tier reference sites stay in the persisted summaries on disk, and
memory holds a name → file postings index (about 60 distinct names per file); a `refs` query
loads only the files its name's postings list. Uses bound to locals and parameters are dropped at
extraction (IDX-07's `locals.scm`): no cross-file target is ever a local, so this is sound and
cuts the sites further. Only what is in a local's scope for certain is dropped (IDX-73): a field's use left out would be in no answer, and
the answer would say that it is complete. EVAL-05 measures the RSS. **Not built yet** (found by IDX-29): IDX-08 has the
store's side of it, but the view service holds whole summaries for every view, whatever its size, and
the large tier's RSS is over the budget (IDX-29's card says what each step towards it saves; IDX-38
builds this one if the steps before it are not enough).

**A view's name tables are flat, and worktrees share them (IDX-37).** What the files of a view declare, by name, is a base that
the views of nearly the same files share, and a layer of the view's other files made again for each generation. A file of the
base answers for a view only where the view has the same path with the same key; any other is hidden. A view more than a
sixteenth of its files away from every base gets one of its own. Which base a table is over changes no answer (a property
test), so the models of §7 do not know of it.

**The postings are a sorted table, not `fst` (IDX-08, 2026-11-18).** The reference-name postings
are rebuilt at every view open, so their build counts against the warm reopen. They are one sorted
name arena with flat offset and file arrays, looked up by binary search. In a one-off measurement
on spring-framework (4 vCPU VM, 44.4k names), an `fst` map of the names built in about 50 ms more
(postings 101–126 ms against 50–54 ms) for lookups no faster (about 200 ns either way).
DEC-03's tier takes no `rusqlite`: it has no manifest, and the postings fit in memory.

**`workspace/symbol` scans a name table, not `fst` (IDX-10, 2026-11-19).** The declaration names
are a per-generation table built on the first query after a publish (72 ms on spring-framework)
and scanned in order: 4.5 ms for a prefix query's scan, about 12 ms p95 with the default 100
symbols' files read (`just bench-queries`). An `fst` set of the same names built in 91–122 ms for
prefix lookups of 0.13 ms, and the camel-hump search IDX-10 asks for is a scan either way.
`fst` stays the choice where a set is built once and kept: immutable segments, such as a
library JAR's names (PROJ-03).

**The storage crates** (ADR 0025 recorded them; retired into this section and §16 on
2026-11-24). Every tier draws on the same four crates, which belong to `jfl-adapter-store` and
are wrapped to it by `deny.toml` as each arrives (`blake3` also to `jfl-bench`, which hashes the
corpus on its own; `jfl-domain` takes no digest crate):

- **`blake3`** for every content key, with the grammar, schema and crate versions hashed in
  (§5.4).
- **`postcard`** for per-file summary blobs (a stable wire specification since 1.0), in a
  content-addressed blob directory of our own: `objects/ab/cdef…`, each entry written to a
  temporary file and renamed over its name, an LRU size cap; cacache's layout, not the crate.
- **`fst`** for name sets built once and kept, not for the per-generation tables above (IDX-08,
  IDX-10).
- **`rusqlite`** (`bundled`, WAL) for manifests and postings, one database per state directory,
  only once a tier needs more than the blob directory; DEC-03's tier does not.

Every format carries a version and is discarded and rebuilt on a mismatch, never migrated (fnd
§6). `bincode` is unmaintained (RUSTSEC-2025-0141); the runner-up and the other rejected options
are in §16.3.

### 5.6 Resolver

Name and type resolution for `exact` answers. Candidates (E2, §9.2): a tree-sitter resolver of
our own, the `ktcore` resolver, the `kmp-lsp` resolver at a pinned commit, and a
**javac-attributed** arm (scip-java's plugin in the warm worker of §3.1, ADR 0036), compared on
200+ golden cases, on the real-corpus golden cases (BENCH-05) and on the target repository
against a SCIP index, by precision, **coverage by construct** (static call, call on a field or
parameter, chain, `var`, lambda, stream, method reference, Lombok member), latency and cost.
Stack Graphs is dropped: [github/stack-graphs](https://github.com/github/stack-graphs) was
archived in September 2025. The likely outcome is a hybrid: javac for `exact` where the classpath
is known and the file compiled, the tree-sitter index for `possible` and for files with no known
classpath. DEC-04 records that choice, and keeps the question of the SCIP baseline. Where a
resolver of our own lives is decided (the owner, 2026-12-21, option (a) of the IDX-17 card): one
crate per language, with the adapter role and no grants, behind the `NameResolver` port that
`jfl-application` owns (§6.4). Java's is `jfl-lang-java`, which depends on `jfl-domain` and
`jfl-application` only and is wired by composition beside the indexer. Its JLS rules stay apart
from the tree-sitter grammar (`jfl-adapter-java`), so nothing of the resolver builds C. The rules
read the scope facts of a parse that the query hands them (`SiteSyntax`), so they never call the
indexer. That parse is of the part of the file that holds the names asked for, chosen from its summary (PREC-14). Those facts live in `jfl-application`'s `scope_facts` (IDX-24), where both adapters see
them: a language-tagged `SiteSyntax` whose payload is the language's own (Java's frames and site
forms), which the queries carry unopened; what a query needs of a site or of a file's imports it
asks the resolver (`in_type_header`, `imports_naming`, `imports_type`). A javac-attributed arm, if DEC-04 takes one, answers through the same port. This
replaces the pure crate `jfl-resolve` that this section named before: the resolver awaits
nothing, but it reads `jfl-application`'s name tables and port vocabulary, which a pure crate may
not name (§6.3). Expected weak spots: inferred receivers and generated members, which fall to
`possible` with their reason.

### 5.7 Project model (Gradle)

**An init script of ours** (ADR 0048), run by the project's own Gradle, reads every Java compile task and writes the model to
`jfl`'s state directory: the class path in order, source and generated roots, `--release` or source level and JDK, processor path,
and those compiler arguments that a rule reads. `jfl-adapter-gradle` reads it as untrusted input, and a request only uses what is there (ADR 0015).

- **First the user runs it** (PROJ-01, S1), or an agent that the plugin's skill tells to when hover or `status` says that the model is not
  current: hover names the command where a use waits for the build alone and a model could confirm it (PROJ-02). `jfl` starts no Gradle.
- **Then `jfl` runs it too** (S2), in the background through `jfl-process`. This is opt-in per repository, because **it runs the
  build's own code**: Gradle executes the repository's build scripts and plugins, with the user's rights. `jfl` never runs Gradle
  until the user allows the repository (an entry in the user's own `jfl` configuration naming the repository's common directory,
  never a file of the repository; from M2 also a flag on `jfl sync --project-model`), and the opt-in's documentation says in those words what it allows.

**Current or not.** The model is kept by a **fingerprint** of the build files, the build logic and what its code names (the list
is PROJ-01's), and shared across worktrees with the same one. A model that is not known to be current, or that has a changing version
(`1.+`, a snapshot) where it is asked, says so and proves nothing. **A task claims something only when every entry of its class path is of
a kind that is known and compared**; anything else is a reason to claim nothing.

**What it takes for granted.** A proof on it is named as evidence of its own kind, and three premises stay that nothing checks (accepted by
the owner, 2026-12-30, for `exact` and never for `complete`). Where one does not hold, an `exact` may be wrong unseen:

1. **The build behaves on this machine as when the command was run:** the same environment, the same files outside the repository,
   and the same files that it finds by a name put together while it runs. A file whose name stands in the build's code is compared, in a source root and
   where Git ignores it too, and a path that is written out there also when nothing was there before.
2. **No class of the same name is where `jfl` cannot look:** code that is not generated yet is one such place. A file that is on disk in a
   source directory of the test's own task is not: such a one is read, or the answer is likely. **Not looked for yet** (PROJ-02): a source that Git
   does not list in a directory of another source set or module on the test's class path, in Java where the file has not the class's name, in Groovy or Kotlin
   whatever its name. Its class counts once it is compiled; until then the answer is `exact` with it there. `javac` takes main's class all the same, whose output comes first.
3. **The build does not change what the tests are compiled against while it runs.**

**What it proves first** (PROJ-02): that a module's tests are compiled against its main sources, where the standard layout only makes
it likely (§2.1). Each pair of source sets is asked by itself, and it is a yes only where a current model says all of this: one task
compiles the test and one the main file, each with a claim; what the main task makes is the first entry of the
test's class path; in every source directory of the test's task the view has files, none of which may declare the type unseen; and no source
there that Git does not list, generated ones with them, may declare a type of its simple name. A look walks those directories in the
background, and the answer stats each directory and each such file again, whether or not the watch covers it; of each file there that Git listed
at the look, the view of the answer has to have a whole summary. No processor may write a class for the test's task: it has none, or Lombok's or Error Prone's alone, known by the library
that the model names, in any version. **Accepted with it:** a JAR of further checks for Error Prone names neither a processor nor a plugin and counts as harmless,
though its code runs in the compiler and could write files as any code of the build could; that is premise 3. No compile task of the build may have an open version, since a build can choose by it what the tests are given; `status` and
hover then name the first such task and library, as they do what comes before main's classes. The name must mean nothing else where the premises fail, for then a wrong answer would not even
be a compile error: no on-demand import of the test, `java.lang` included, may offer it, and no other class of the name may be in a
directory that a compile task of the build reads or writes, whether or not Git ignores it, nor in a JAR: of the caches (§5.8), of the
test's own class path wherever it lies, or Gradle's own API. One that was not read counts as having it, and each JAR of that class path must
still be the file that was read when the answer is there. A class path with nothing of the project on it is a no: then the name is not likely that type's either. Anything else is
unknown and stays likely. Such an answer names the model as its evidence, and is never `complete`; a list has the same places with and without it
(`project_model::layout`). What the model rests on is current for the answer at hand by §4.3.

Without the model: no proof through a third-party JAR (§5.8), the whole worktree as one module, and `status` says so.

### 5.8 Library and JDK index

Class files from JARs and from the JDK are summarised into API summaries (types, members,
signatures, generics, annotations) by `jfl-adapter-classfile`, shared by content checksum across
every view, multi-release aware. JARs are read with `rawzip` and `miniz_oxide`, and a class file's names and supertypes by
our own reader (PROJ-11); signatures and annotations with `cafebabe` (0BSD, forbid-unsafe; pinned to the
commit with its hostile-input fix until released; PROJ-03 weighs it anew); the generic-signature parser and
multi-release selection are our own. The JDK's own API comes from the runtime image
`$JAVA_HOME/lib/modules` through `ristretto_jimage` 0.35.0 (pinned exactly; it needs Rust 1.99.1,
FND-10), and older `--release` APIs from `$JAVA_HOME/lib/ct.sym`, which stubs only earlier
releases; Temurin 24 and later ship no `jmods/` (ADR 0023, amended). Class files and JARs are
untrusted input (§11).

**What a library type may prove** (ADR 0047): a proof that meets a supertype outside the view goes on when what the
type holds is known.

- **The JDK:** from a table of names shipped with `jfl` (PROJ-04), for the types of `java.*` that a committed rule file lets through,
  and only where a single-type import names the type. **Only with a current project model** which shows that the `java.*` of the
  file's compile task is the JDK's and within the table's releases (PROJ-07); without one the hit stays likely. A type's member
  names and supertypes are the **union** over the releases of the table, and a name that any of them has refuses the proof. The
  table is evidence of its own: the hit says so, and no answer is `complete` because of it.
- **A third-party JAR:** only on the classpath the project model gives for the file's source set (PROJ-08). A JAR found in
  Gradle's cache without a model decides which likely answer is withheld (PROJ-11), and never gives `exact` or `complete`.

**The cached JARs' names** (PROJ-11; and those of the JARs that a current model names, PROJ-02). Beside the views and part of no generation, the daemon keeps a table: for the library types that a view's types have above them, the names and supertypes in
any cached version; and for the packages that the views declare, the types that a JAR has there, by its directory alone (PREC-26). The choice of likely definitions reads it (§2.5), and so does a name that leads
into another source root: it is likely where a JAR has the class (§2.1). A background job fills it once a view is wholly read, and again when its `HEAD` or a build script changed; one that fetches a new version alone
starts none. An AAR, the archive of an Android library, is asked as its `classes.jar` and the other JARs inside it are, each unpacked in memory under a cap; one that cannot be unpacked is a JAR that was refused (PREC-30). It looks in `caches/modules-2/files-2.1` under `GRADLE_USER_HOME` (else `~/.gradle`) and in `~/.m2/repository`, writes nothing there and follows no link below them. `status` counts what was read and what was not,
and names the first five of each kind that makes imports likely, by path and with the reason: JARs that could not be read, JARs with a class that a view declares, and links and directories passed over (PREC-29). A file that Java refuses as well is said to be safe
to delete. Each name is written in printable characters alone and cut at 512 bytes, since whoever writes a cache chooses it, and no path goes into a log.
What a run keeps, reads and walks is counted against caps, of one JAR and in all; a request makes one look in the finished table. A JAR over its share is unread, and the types that it may have are not known whole;
one whose packages are not known may have any type, and then no type is known whole. What is not known falls back to PREC-18's rule, and for the classes of the views to a likely answer:
a JAR of which nothing is known may have any.

The detail (ADR 0023 recorded it; retired into this section and §16 on 2026-11-24):

- **`cafebabe`** is `#![forbid(unsafe_code)]`, about 5k lines, zero-copy over `&[u8]`, read-only,
  and parses Record, PermittedSubclasses, Module and the raw Signature attribute. Its git pin is
  a per-crate exception to the crates.io-only source rules (`deny.toml` `[sources]` and the source
  check), marked temporary; DEP-01 switches to the first crates.io release with the 2026-11-13
  hostile-input fix as soon as one exists, and the orchestrator checks pinned git dependencies
  for a release at every ⛳ checkpoint.
- **Our own generic-signature parser** (JVMS §4.7.9.1, about 300 lines, fuzzed) and **our own
  multi-release selection** (about 50 lines: `Multi-Release: true`, then the highest
  `META-INF/versions/N/` entry not above the environment's `--release`); no crate does either.
- **`rawzip`** (MIT, no dependency, forbid-unsafe) reads the directories of JARs and `ct.sym` at positions, into a buffer
  of ours, so the caps are ours and come before each allocation; **`miniz_oxide`** (forbid-unsafe) decompresses into a slice of
  fixed length. They take the place of `zip`, which has no limit on entries and brings an encoder (PROJ-11, 2026-12-29). They read (and a `jmods/*.jmod`
  after its 4-byte `JM` header, where a JDK still ships one).
- **`ristretto_jimage`** is the only pure-Rust reader of `lib/modules`; if it stalls or its MSRV
  races ahead of ours, our own reader (about 500 lines) replaces it.
- The runner-up to cafebabe is `ristretto_classfile` (the image reader's project: full fidelity,
  but about 62k lines and monthly API churn) if cafebabe's fidelity or maintenance falls short.
  kmp-lsp's JAR indexer and ktlsp's `jar.rs` (MIT) are read for layout, never linked. The class
  file and zip fuzz targets (ver §8) cover our parser and cafebabe on hostile input.

### 5.9 Resource limits

Every queue and cache is bounded: frame size, connections, in-flight requests per connection,
files per reconcile batch, summary cache size (LRU), library index size, javac workers (count and
idle eviction), Gradle runs (one at a time per fingerprint). A limit reached is a counted refusal
or backpressure with a reason in `status`, never an unbounded buffer. Exact numbers are set from
measurements (REL-02).

**Open views have no cap and no idle close** (IDX-30). Their number is that of the worktrees that
exist and were asked about, each about 21 MiB on medium and 98 on large (IDX-29), and the daemon ends
after its own idle period. Closing one that still exists would free that much at the price of the next
request's reopening, which answers partly indexed until it is settled. REL-02 may add a cap from
measurements of real use.

**Open files, macOS (DEP-07, IDX-21):** `notify` 9 gives a process at most
`floor(soft RLIMIT_NOFILE / 12)` FSEvents stream roots, one per view, shared by every view of
every repository the one daemon serves: 21 at macOS's usual soft limit of 256. The daemon raises
its soft limit at start to `min(hard, OPEN_MAX = 10240)` (halved on `EINVAL`, a
`kern.maxfilesperproc` below it), about 853 roots (computed; IDX-21's test opened 24 on `macos-15`); a refusal is logged
(`nofile_limit_not_raised`) and the daemon goes on at the old limit. A view past the budget still
opens unwatched and answers `complete=false` (`NotWatched`), never wrongly complete. Children
inherit the raised limit (`daemon/limits.rs` says why).

### 5.10 No event sourcing

The index is a rebuildable cache, not business history (ADR 0008). There is no journal, no event
store and no projections. Domain events are plain values passed in memory; persisted state
(summary cache, library index, project-model cache) is versioned by format and discarded, not
migrated, when its version changes.

---

## 6. Workspace and dependency law

### 6.1 Crate map

| Crate | Role | Holds |
|---|---|---|
| `jfl-domain` | pure | paths and URIs, positions and encodings (§2.3), symbols, file summaries, cache keys (§5.4), the envelope and the completeness computation (§2.1), generation and staleness policies |
| `jfl-protocol` | pure | the daemon wire protocol and the `--json` schema: versioned messages, handshake, frame limits (§6.6) |
| `jfl-application` | application | use cases and queries (def, refs, hover, sym, impls, calls, status, sync), the view registry and generations (§4), the diagnostics coordinator (§3.2), the port traits (§6.4), the language registry (which language a file is, by name; IDX-17) |
| `jfl-process` | support | the only child-process runner: argv only, cleared environment plus an allowlist, deadline, own process group, bounded output (§6.5) |
| `jfl-adapter-fs` | adapter | `SourceTree`: scanning with nested-worktree exclusion (`ignore`), looking for a name (`memchr`), reading, stat, watcher hints (`notify`), the mount table (Linux, IDX-22) |
| `jfl-adapter-git` | adapter | `RepoProbe`: worktree roots, common directory, `HEAD` and index stat, changed files (the `git` CLI, ADR 0024) |
| `jfl-adapter-java` | adapter | `SyntaxIndexer` for Java: tree-sitter Java parsing (ADR 0022) into file summaries and syntax diagnostics |
| `jfl-adapter-classfile` | adapter | `LibraryIndexer`: class files, JARs, `ct.sym` and `jmods` into API summaries (ADR 0023) |
| `jfl-adapter-store` | adapter | `SummaryStore`, `LibraryStore`, `ProjectModelCache`: the on-disk caches at the DEC-03 tier (ADR 0025) |
| `jfl-adapter-ipc` | adapter | the Unix socket endpoint (server and client), the state-directory lock, peer checks, framing (ADR 0021) |
| `jfl-adapter-lsp` | adapter | LSP 3.17 ↔ `jfl-protocol` translation for the `jfl lsp` proxy (`lsp-server`, `gen-lsp-types`, ADR 0020) |
| `jfl-adapter-javac` | adapter | `Compiler`: the `javac` worker pool per `EnvironmentKey` (§3), workers from `java/javac-worker/` |
| `jfl-adapter-gradle` | adapter | `ProjectModelSource`: the Gradle model (§5.7) that our init script writes; later runs it, opt-in |
| `jfl-lang-java` | adapter, no grants | `NameResolver` for Java: the JLS scope rules, the syntax-tree prover and Java's lexical rules (§5.6; IDX-17), apart from the grammar |
| `jfl-composition` | root | wiring for the daemon and the proxies, runtime and task supervision, the daemon launcher |
| `jfl-cli` | root | the `jfl` binary: argument parsing, output formatting, exit codes; delegates to composition |
| `jfl-testkit` | test only | fakes for every port, the contract suites, fixture builders, the `poll` helper |
| `jfl-conformance` | test only | the Quint ITF replay harness and the drivers (§7) |
| `jfl-architecture` (`tools/jfl-architecture`) | test only | the architecture test over `cargo_metadata`, the source scan and the CI lockstep (ADR 0030); its checks move into `cargo xtask architecture` (ADR 0035, lane XT) |
| `jfl-bench` (`tools/jfl-bench`) | tool only, independent | the benchmark harness over the pinned corpus and the comparison arms (ADR 0031) |
| `jfl-oracle` (`tools/jfl-oracle`) | tool only, independent | SCIP reader, differential and completeness oracles (ver §7); imports no production crate |
| `jfl-eval` (`tools/jfl-eval`) | tool only, independent | the agent-evaluation harness and phase 0 measurements (§9) |
| `xtask` (`tools/xtask`) | tool only, independent | the gate's composition: the stage catalog, its order, each stage's command and the preflight (fnd §9, ADR 0035, XT-01); lane XT moves the rest of the command surface in |
| `jfl-fuzz` (`fuzz/`) | fuzz only | fuzz targets on the pinned nightly, its own workspace (REL-03) |

A resolver for another language is one more `jfl-lang-*` crate in the same role (§5.6). Two pieces
that run on a JVM are part of the repository but not of the Cargo workspace: `java/javac-worker/` (§3.1, our own)
and the Gradle init script (§5.7). What `jfl` starts of them it starts only through `jfl-process`, by their adapter, so the authority table (§6.5) is unchanged. Pure crates are
`#![no_std]` + `alloc` (fnd §2.3).

### 6.2 Why this cut

The cut starts from one crate per technology behind a port, with these changes, each for a
reason:

1. **`jfl-process` (support role).** Three adapters spawn children (git, javac, Gradle). Rather
   than give each process authority, one small crate owns `std::process` and enforces argv-only,
   a cleared environment, deadlines and process groups once; the adapters use its API. It depends
   on no workspace crate, so it creates no path between adapters.
2. **`jfl-adapter-classfile` split from `jfl-adapter-java`.** Class files and JARs are a
   different format, a different fuzz surface and a shared-by-checksum lifecycle; Java source
   parsing (tree-sitter, C code) stays alone in `jfl-adapter-java`.
3. **`jfl-adapter-lsp` depends only on `jfl-protocol` and `jfl-domain`.** The LSP translation
   runs in the proxy and never touches the engine, so the daemon is carrier-neutral and the CLI
   and LSP carriers cannot drift apart in what they compute (ADR 0034).
4. **Tool crates are independent oracles.** `jfl-oracle` and `jfl-eval` judge the product from
   outside (its binary and its JSON), so they import no production crate.
5. **The resolver is one crate per language, beside its indexer** (§5.6, decided 2026-12-21): an
   adapter with no grants behind `jfl-application`'s `NameResolver` port, apart from the grammar's
   C build. Its rules read the application's name tables, so it cannot be a pure crate.

### 6.3 Dependency law

Arrows point from dependent to dependency; this table is the complete list of legal normal edges
between workspace crates (`[dependencies.normal]` in `architecture.toml`, ADR 0010).

| Crate | May depend on |
|---|---|
| `jfl-domain` | — |
| `jfl-protocol` | `jfl-domain` |
| `jfl-application` | `jfl-domain` |
| `jfl-process` | — |
| `jfl-adapter-fs`, `jfl-adapter-java`, `jfl-adapter-classfile`, `jfl-adapter-store` | `jfl-domain`, `jfl-application` |
| `jfl-adapter-git`, `jfl-adapter-javac`, `jfl-adapter-gradle` | `jfl-domain`, `jfl-application`, `jfl-process` |
| `jfl-lang-java` | `jfl-domain`, `jfl-application` |
| `jfl-adapter-ipc` | `jfl-domain`, `jfl-protocol`, `jfl-application` |
| `jfl-adapter-lsp` | `jfl-domain`, `jfl-protocol` |
| `jfl-composition` | every production crate except `jfl-cli` |
| `jfl-cli` | `jfl-composition` |
| `jfl-testkit` | `jfl-domain`, `jfl-protocol`, `jfl-application` |
| `jfl-conformance` | `jfl-testkit`, the pure and application crates, `jfl-adapter-ipc`, `jfl-composition` |
| `jfl-architecture` | — (reads `cargo metadata`; no workspace crate) |
| `jfl-oracle`, `jfl-eval`, `jfl-bench`, `xtask` | — (no workspace crate) |

Rules: acyclic; explicit `members`; adapters never name a sibling adapter, composition or the CLI;
production crates never reach a test-only or tool-only crate; a dev edge targets a test-only crate
or a crate already in the dependent's normal list; edges are evaluated for each target of §1.6.
Enforced by the architecture test and `cargo-deny` bans (`just check-only architecture deny`;
fnd §2, §3).

### 6.4 Ports

Owned by `jfl-application`, native `async fn` traits used through generics, except a port
that awaits nothing, which is synchronous and used as `dyn` (`NameResolver`); each has a testkit
fake and a contract suite run against the fake and the real adapter (ver §5).

| Port | Real adapter | What the contract pins |
|---|---|---|
| `SourceTree` | `jfl-adapter-fs` | listing honours exclusions (nested worktrees, `.claude/worktrees/`), stat reflects writes, reads are bounded |
| `RepoProbe` | `jfl-adapter-git` | innermost root, common directory, `HEAD`/index change detection, changed files after checkout, stash and reset |
| `SyntaxIndexer` (one per language; the view service reaches the set as `SyntaxIndexers`, wired in composition's `languages`, IDX-17) | `jfl-adapter-java` | the golden corpus's summaries, each tagged with the indexer's language, syntax errors located, no panic on any input |
| `NameResolver` (one per language; the queries reach the set as `NameResolvers`, held by the query cache and wired in composition's `languages`; synchronous and used as `dyn`, since it awaits nothing; IDX-17) | `jfl-lang-java` | a binding or a proof (over canned syntax) names only declarations of the site's name; what it binds or proves, a references scan for that target keeps; a proof is deterministic; a spent budget claims nothing a full one does not; an unseen target may be used implicitly; facts depend on the summary alone; the cap on an unknown receiver's candidates; determinism; identifiers found by their text; for the implementations query (LSP-03), a use the summary records as a supertype (and a local class's, in a literal text) read in that type's clause or as unsure, a file's plain declared names including every type its summary holds and a local class in a method body, a block a literal text opens seen, a creation with a class body never read as one without, and the same parameters proved only for one parameter list; no site placed in a type's header by syntax that shows none, and a type imported by its qualified name or something inside it read in that import (and nothing but imports read) and its importer ranked as such (IDX-24). Whether the rules are the language's own is its own tests' (Java: the javac differential) |
| `SummaryStore` | `jfl-adapter-store` | get after put by key, LRU cap honoured, a torn write never returns a corrupt summary |
| `LibraryFiles` | `jfl-adapter-fs` | the JARs of classes below a cache's root, each stat'ed; no link below the root followed, by a listing or an open, the root itself may be one; reads at positions; a cap reached is said (PROJ-11) |
| `LibraryIndexer`, `LibraryStore` | `jfl-adapter-classfile`, `jfl-adapter-store` | the packages of a JAR and the names of their types, all of them or a refusal; a type's supertypes and members, every version together; a type that could not be read said to be unread; malformed input refused, caps kept (PROJ-11, PROJ-03) |
| `ProjectModelSource` | `jfl-adapter-gradle` | the fixture builds' models, fingerprint stability, refusal without opt-in |
| `Compiler` | `jfl-adapter-javac` | diagnostics of the fixture files, cancellation, crash and restart, version tags |
| `Clock` | composition (system clock) | monotonic deadlines |
| `BlockingPool` | composition (Tokio's bounded blocking pool) | a job runs off the runtime to its end; a dropped future discards the result (IDX-06: an fs adapter holds no `spawn` grant, so fnd §4.4 rule 3's pool is injected; testkit's `InlinePool` runs jobs in place) |

Inbound: the daemon's request handler (in `jfl-adapter-ipc`) calls application queries; the
proxies (`jfl lsp`, CLI) speak `jfl-protocol` through the IPC client.

### 6.5 Authority

| Authority | Granted to | Everything else |
|---|---|---|
| Child processes | `jfl-process` (and through it the git, javac and Gradle adapters, and `jfl-composition`'s daemon launcher) | names no `std::process` (`ARCH-process-authority`) |
| Sockets | `jfl-adapter-ipc` (Unix domain only) | names no `std::net` or `std::os::unix::net`; no TCP anywhere |
| Filesystem | `jfl-adapter-fs`, `-git`, `-store`, `-ipc`, `-classfile`, `-javac`, `-gradle`, `jfl-composition` | pure and application crates name no `std::fs` |
| Clock and environment | `jfl-composition` (provides `Clock`, reads configuration), `jfl-process` (deadlines, the child's allowlisted environment), `jfl-cli` (environment only, for defaults) | adapters take time from the `Clock` port; pure and application crates name none |
| Process resource limits | `jfl-composition`'s daemon start (`daemon/limits.rs`) and the crate's tests that set their own process's limit, by review (the `rlimit` grant: rustix's `setrlimit`): the soft `RLIMIT_NOFILE` raised on macOS (§5.9, IDX-21) | names no `setrlimit`; `prlimit` (another process's limits) is denied everywhere; children inherit the daemon's limits through `jfl-process` unchanged |
| Sleeping | no production crate (waits are deadlines on the `Clock` port or channels, or `poll(2)` bounded by the time left); a deadline on an event or a periodic tick only in `jfl-composition`'s `daemon/timer.rs` (the `timer` grant, ADR 0039) | `jfl-testkit`'s `poll` is the only sleep in the workspace; no polling loop anywhere |
| Randomness | none in v0.x | pure crates name none; a future need is a port |

**Tool and test crates** are never reached from production (§6.3) and hold the authority their
job needs, each listed in `architecture.toml`'s `[grants]` (fnd §2.4): `jfl-testkit` (processes
and files for fixture builders; sleep and clock inside `poll` only), `jfl-conformance` (files,
environment), `jfl-architecture` (processes and files: `cargo metadata`, `git`, the scripts it
tests), `jfl-bench` and `jfl-eval` (processes, files, clock, environment), `jfl-oracle`
(files), `xtask` (processes, files, environment: it runs the gate's tools and judges its
environment). TCP stays denied everywhere.

Enforced by `#![no_std]` and the `nostd` stage on the pure crates, per-crate clippy
`disallowed-*` lists and `cargo-deny` wrappers, kept in step by the architecture test (fnd §2.3,
§2.4, §3; FND-02, FND-07).

### 6.6 Protocol and compatibility

- `jfl-protocol` messages carry a protocol major and minor version; the handshake refuses a
  different major with a clear error ("restart the daemon"); minors are additive. A proxy and a
  daemon from different releases therefore fail loudly or work, never misread each other.
- The `--json` schema and the protocol change only by adding optional fields or new messages;
  a rename, removal or retyped field is a new major version and an ADR.
- **A minor never adds a member that `complete` covers** (hits, or anything that changes what
  `complete=true` asserts): a reader of an older minor drops unknown members and would pass
  `complete=true` on over a union it no longer holds, which would be wrong for it (ADR 0014).
  Such a change is a new major, unless the daemon withholds `complete` from such a reader:
  `not_covered` (1.7) is sent to an older proxy as a reason, with `complete: false` (IDX-52).
  (IDX-03 review; pinned by `jfl-protocol`'s
  `tests/compat.rs::should_keep_the_members_complete_covers_when_a_minor_is_made`).
- Frozen across majors, so any proxy can refuse and stop any daemon: `jfl/handshake` with its
  `protocol` member, the version-mismatch error (-32010) and its `data`, and `jfl/stop` (params
  `{}`, `null` or omitted; result `{}`).
- An enum a newer minor may extend has an `other` variant, so an older reader survives a new value.
  The request enums `CallDirection` and `SymbolFilter` are closed (only the daemon reads them, and
  it refuses a value it does not know), so a minor first teaches the daemon to read a new value,
  and a proxy writes it only to a daemon whose handshake names that minor or a newer one.
  `position_encoding` is the exception among results: it refuses an unknown name, and is safe
  because it only echoes the encoding the request asked for.
- The words of a reason (`why`, `incomplete_because`) name no language unless the reason is that
  language's own (IDX-27); they are text, so rewording one is no schema change.
- Golden JSON fixtures pin every message and the `--json` output (ver §4).

---

## 7. Formal models

Quint models are required (ADR 0007). Each lives in `formal/`, is registered in the `MODELS`
registry, has named scenarios, invariants, a broken-model negative control (an action variant
that must violate an invariant within the bound), committed regression traces, and a conformance
driver that replays traces against the real Rust code and compares observations after every step
(ver §6). The model lands first (FORMAL lane); the driver lands with the code it drives. Drivers
implement `jfl-conformance`'s `Driver` trait and decode traces with `itf`; the harness around
them (trace reading, replay, the divergence report, the committed-trace manifest) is ours, since
`quint-connect` cannot replay committed traces and downloads an evaluator at run time (ADR 0007,
amended for FORMAL-02). Beside the models, the same components
get property-based state-machine tests on `proptest-state-machine`: a Rust reference machine
drives the real component with random command sequences and shrinks a failure (ver §6.4); the
models state the design, the state-machine tests the implementation, and both are required (ADR
0007, amended 2026-11-17).

### 7.1 `views.qnt`: views, generations and freshness

- **Stimuli:** disk write (racy or not), delete, the mtime tick, `git checkout`/`stash`/`reset`
  (changes `HEAD`, the index and many files), a HEAD-only move (`commit`, `reset --soft`),
  staging (`git add`), watcher event delivered in order or duplicated, an overflow, a watch lost
  and re-established, reconcile step, publish, request start (stat, cookie), a second cookie,
  pin (re-stat of `HEAD` and the index), read, finish, `sync`; a linked worktree deleted or moved
  away and made again at its path, its view closed and opened (IDX-30).
- **Invariants:** `NoMixedGeneration` (every value a request reads belongs to its pinned
  generation); `GenerationsIncrease`; `AtomicPublish` (a published generation's summaries are all
  stored); `FreshAfterStat` (a change the request's stat observed is in the generation it
  answers from); `CompleteIsHonest` (`complete=true` only for the request's own view at its
  pinned generation, since generation numbers count per view; the pinned index a snapshot, equal
  to one state the view's files had between the request's sync point, its stat and cookie, and
  its pin; `HEAD` and the index equal to the disk's at the pin);
  `NoCrossView` (a request is answered only from its own worktree's view, and no view indexes a
  nested worktree's files); `SyncIsBarrier` (a finished `sync` has published what the disk held
  when it started); `NoStaleView` (a request is answered from the view opened on the directory that
  was at the worktree's root when it started, which stays open until it is done). How `complete=true`
  is earned (a watched, certain view, the request's cookie
  back through the in-order event stream, a second cookie when a summary was read after the
  first, nothing unpublished, the pin's re-stat, the racy-mtime rule) is ADR 0037 (Accepted, owner, 2026-11-18); [`formal-models.md`](formal-models.md) holds the model's
  decisions, IDX-09's obligations, the driver's observation and the budget.
- **Driver:** `jfl-application`'s view registry over the testkit's scripted source tree, repo
  probe and store (IDX-09). **Negative control:** publishing before the last summary is stored.

**`looks.qnt`** (PROJ-02) is a small model beside it, over the same view registry: when an answer may rest on what a background
look found of the build. **Stimuli:** a build file or a source written, its event delivered or dropped, a watch lost, a mount, a worktree
replaced, a look's start, read and end, a request's start and pin. **Invariant:** `RestsOnWhatWas`. **Negative control:** a look that
takes its mark when it ends. [`formal-models.md`](formal-models.md) says why it is apart.

**`sweep.qnt`** (IDX-83) is another, for a system that tells of a write only when the file is closed, as macOS does. **Stimuli:** a file
written with its event at once or held back, closed, the tick, the reading of a change, a request's cookies, its sweep of stats file by
file, cut short or ended, and its pin. **Invariant:** `CompleteIsHonest`. **Control:** a pin without the sweep. Its driver comes with the
code (ADR 0051).

### 7.2 `daemon.qnt`: daemon lifecycle

- **Stimuli:** a state directory clean or with a stale socket from a crash; proxy connect
  (queued, refused), the spawn lock, the second check under it, spawn (racing), the notify
  handshake and its bounded wait; daemon lock acquire/fail, unlink of a stale socket, bind,
  accept (with the reconnecting proxy's documents and request re-sent), answer, reading a closed
  connection's EOF, crash, idle exit (racing a connection in the backlog), SIGTERM, the
  shutdown's unlink and release; `didOpen`/`didClose`, a request, a client quitting.
- **Invariants:** `AtMostOneOwner` (at most one daemon holds the lock); `ServedOnlyByOwner`
  (every accepted connection is the serving owner's); `NoGhostBuffers` (every overlay belongs to
  a live connection of the current daemon); `ShutdownReleases` (after stop, no socket and no
  lock remain); `OwnerReachable` (a serving owner's socket is the file at the path: the negative
  control below breaks only this); `ReconnectRestores` (a reconnected proxy's documents and
  unanswered request are on its connection); `SpawnWaitsForShutdown` (a daemon shutting down holds
  the spawn lock, so no proxy spawns a daemon that would fail its lock; FND-18). **Liveness** (under fairness, once faults stop):
  a proxy that keeps retrying is eventually served (`EventuallyServed`). Apalache cannot check
  it at a bound that reaches its counterexamples, so `formal-verify` (weekly in `formal.yml`)
  runs a simulation of what it reduces to (no deadlock and no livelock once faults stop), from
  the model's `progress` entry in `formal/models.toml`, and fails unless the liveness control
  (bind without unlinking a stale socket) violates it. [`formal-models.md`](formal-models.md) holds the
  start and shutdown orders the model fixes, IDX-12's obligations, the driver's observation and
  the budget.
- **Driver:** `jfl-composition`'s daemon host in-process, with real Unix sockets and lock files in
  a tempdir; a crash is an abort of the host that closes its descriptors without the shutdown
  (IDX-12). **Negative control:** a lock released before the socket is removed.

### 7.3 `diagnostics.qnt`: diagnostics staleness

- **Stimuli:** document open (a new session, version 1), change (version + 1), Claude Code's
  Edit (a disk write and the same text as the next version), an agent's disk write and the
  server seeing it later, close; for a document `a` that reads `b`, every change of `b`, and a
  file `c` that `a` reads only while it exists, created and deleted;
  compile start, compile result (in any order), worker crash (its running jobs lost, replies it
  wrote still read), restart and timeout.
- **Invariants:** `NeverOlderOverNewer` (within an open session, the published version and input
  epoch per document never decrease and are never older than one already published);
  `PublishedMatchesVersion` (published diagnostics were computed for the version they carry:
  exactly the text the client sent as it); `ClosedPublishesNothing`; `FreshAfterEdit`
  (diagnostics published after a change of the inputs were computed for the current inputs:
  §3.2's "pending" rule, what a client reading after its edit relies on). **Liveness** (once
  edits and faults stop): an open document's diagnostics become those of its current inputs
  (`EventuallyUpToDate`), checked by the `Progress` simulation `formal-verify` runs, with a
  crash that forgets its lost compiles as the control. [`formal-models.md`](formal-models.md)
  holds the design the model fixes, LSP-04's obligations, the driver's observation and the
  budget.
- **Driver:** `jfl-application`'s diagnostics coordinator with the testkit's scripted compiler,
  which completes jobs in the order the trace says (LSP-04). **Negative control:** publishing
  every result as it arrives.

### 7.4 What is not modelled

Parsing, resolution and the completeness computation are pure functions, covered by unit,
property and oracle tests (ver §7), not by Quint. The javac worker pool's eviction and the Gradle
model's caching are covered by component tests unless a defect shows they need a model.

---

## 8. Verification summary

[`verification.md`](verification.md) owns this; in short: unit, property, golden (protocol JSON,
`--json` output, LSP transcripts, the Java corpus), component, contract, **LSP conformance**
(scripted JSON-RPC transcripts against the built `jfl lsp`), integration, e2e, architecture,
Quint conformance, **differential** (SCIP oracle on the golden corpus and, owner-run, on the
target repository), the **completeness oracle** (an inserted caller appears in `exact ∪
possible` or `complete=false`), the **envelope-honesty mutation suite**, fuzzing, mutation
testing, benchmarks, and the **agent evaluation** per milestone. The **golden Java
fixture corpus** (`fixtures/java/`) holds small projects (single module, multi-module Gradle,
nested worktrees, Lombok, generated sources, multi-release JARs) and per-construct resolution
cases with expected answers. Toy fixtures are not enough for a speed product: correctness tests
also run against the **pinned real corpus** (`doc/bench-corpus.md`), whose golden cases are
expectations keyed by repository, commit, file and position with `scip-java` as the oracle, taken
from the Apache-2.0 repositories only; the corpus code is fetched, never committed (BENCH-05,
ADR 0031).

---

## 9. Phase 0: measure before building

### 9.1 Target repository

The experiments need one real, large Gradle Java repository with a history of agent-sized tasks.
The owner chooses it (DEC-01). If it is private, nothing from it (code, paths, class names, task
text) enters this repository: harnesses and runbooks are committed, the runs happen on the
owner's machine, and only aggregated numbers come back (ADR 0004, ADR 0009).

### 9.2 Experiments

| Id | Experiment | Output | Decision it drives |
|---|---|---|---|
| **E0** | **Agent eval** on [Harbor](https://github.com/harbor-framework/harbor) (ADR 0029). 15 to 20 real tasks from the target repository's history (bug fixes, signature changes, cross-module features, a rename) plus 10 to 20 Gradle instances from [Multi-SWE-bench](https://github.com/multi-swe-bench/multi-swe-bench)'s Java set as an external control. Arms: grep only; the stock `jdtls-lsp` plugin (the jdtls baseline, §1.3); `kmp-lsp` at a pinned commit. 3 runs per task per arm | success, tool calls, tokens, broken-build edits, a histogram of the LSP operations Claude actually calls, its reaction to empty references, diagnostics wait time, whether the server starts on the first `.java` touch | kill criterion (§1.3); operation priority (DEC-06); confirms the `referencesMode` default (ADR 0040). **After M1** (the owner, 2026-12-23): its task set, arms and control set are not built |
| **E1** | Absolute parse + summarise time for a full worktree (cold and warm file cache), RSS of the in-memory summary index, and the parse-error rate of both Java grammars (ADR 0022), on the bench corpus and the target. **Spike done 2026-11-16** (§1.7, §5.5); EVAL-05 re-runs it in the harness | seconds, files per second, MB, error rate | storage tier (DEC-03) |
| **E2** | **Resolver bake-off** (§5.6) on 200+ golden cases, the real-corpus cases and the target repository against a SCIP index from `scip-java` | precision, coverage by construct, latency, cost | resolver (DEC-04) |
| **E3** | `javac` worker spike, our own worker with one warm javac context (ADR 0036): single-file compile latency with `-sourcepath`, per module; ECJ batch (`-proceedOnError`) as a comparison arm; whether javac checks dependency bodies under `-implicit:none`; the scip-java plugin's attribution cost and its output on files with errors | p50, p95, RSS, false errors, `EnvironmentKey` count across 10 worktrees | diagnostics in v1 (DEC-05) |
| **E4** | stock jdtls at 1, 3 and 10 worktrees, on the bench corpus and the target | RSS, time to first useful answer, import count | kill criterion |

**Already answered** (2026-11-16): subagents do **not** share the parent's language server;
Claude Code starts one per process subtree with no plugin setting to change it
([claude-code#64536](https://github.com/anthropics/claude-code/issues/64536), closed by the stale
bot without a maintainer reply). E0 re-checks it on the current Claude Code release, but the design
assumes one LSP process per subagent. **Still unverified**, settled by E0: how long Claude Code
waits for diagnostics after an edit; whether the server starts on the first `.java` touch or at
session start; whether `claude -p` (and so Harbor and `claude plugin eval`) starts plugin language
servers at all; whether `${CLAUDE_PROJECT_DIR}` is substituted inside `.lsp.json` arguments.

### 9.3 Go/no-go

**DEC-02 is a one-page memo after the field test** (the owner, 2026-12-23), not a gate that waits for E0 to E4.
It judges the kill criterion (§1.3) on three things: **speed beside stock jdtls**, on the owner's Mac; **honest
answers**: no wrong `complete`, no path of another worktree; and **whether agents went back to `rg`**, which would
ask for a rescope, not a stop. **It says what it cannot show:** task success with any statistical weight, which is
E0's, and anything about E2 and E3. It also sets the §1.7 budgets again (there).

What this section asked of E2 and E3 stays with their own decisions, before the milestone each decides: a path to
≥ 70 % `exact` coverage of call sites with ≥ 99.5 % precision, the rest covered soundly by `possible` (DEC-04, before
M4's resolver); a single-file p95 under 3 s, or diagnostics fall back (DEC-05, which does not by itself stop the
project).

---

## 10. Milestones

Each milestone from M2 on ends with an E0-style eval on a subset of tasks (owner-run), so progress is
measured in agent terms. E0 has never run: its first run comes after M1 (EVAL-04), and at M1 the field test
stands in for it, with three to five real tasks done with and without `jfl`: a direction, not a statistic (the
owner, 2026-12-23). Each milestone also ends with the §1.7 budget checked on the bench corpus: from M1 on, a
tracked metric that regresses by more than 10 % fails the gate (ADR 0031).

### 10.1 M1: LSP vertical slice (syntax + envelope, through `jfl lsp`)

The LSP carrier comes first (ADR 0034). Daemon with spawn on demand, Unix socket, per-URI views,
nested-worktree exclusion, freshness stat; tree-sitter syntax index at DEC-03's tier; the queries
(symbols, definition, references with the `possible` superset and `complete`, hover with the
status line) carried by `jfl lsp`: `initialize` < 200 ms warm; definition, references
(`referencesMode`), hover, documentSymbol, workspaceSymbol, implementation; UTF-16 positions;
cancellation; internal deadlines; syntax diagnostics; the LSP plugin. Tasks IDX-01..IDX-12 and
LSP-01..LSP-06.
**Gate (LSP-06):** the envelope on 50 golden cases (through the protocol and the LSP mapping);
`complete=true` never wrong in a mutation test that adds a caller in each module; 10 concurrent
worktrees without cross-view results; freshness under shell edits; the LSP conformance suite
green; `claude plugin validate --strict` passes; a real Claude Code smoke test with shell edits
across 3 worktrees; outranks `jdtls-lsp` for `.java` when both are installed, or documents that
they cannot coexist; the §1.7 rows M1 touches (index time, RSS, definition, hover, references and
symbol latency through `jfl lsp`, `initialize`, marginal worktree, freshness lag) within budget on
the corpus, except the large tier's memory, which the owner waived for M1 (§1.7), and the >10 %
regression gate blocking from here on; the field test (§9.3). The rows are judged on the reference
machine, and the cold ones do not hold M1 (§1.7).

### 10.2 M2: JSON CLI carrier

`jfl` subcommands `sym`, `def`, `refs`, `hover`, `impls`, `status`, `sync` with `--json` (the full
envelope) and the exit codes of §2.4; the CLI plugin with `bin/`, the skill and the LSP entry;
`AGENTS.md`; the cloud-session setup. Tasks IDX-13..IDX-15 (the ids are kept from plan v3.1); the
subcommands' order is §2.4's.
**Gate (IDX-15):** works in a cloud session through the setup script; `--json` envelopes on the
50 golden cases agree with the LSP carrier's answers; the CLI rows of §1.7 within budget; the share of
answers that are `complete` on small and medium reported.
**Before the CLI: `complete` in a repository with other JVM languages** (IDX-34; the orchestrator,
2026-12-22; landed 2026-12-23), so that the CLI's last line and its goldens are written once.
**Then, still before the CLI: precision from source alone** (ADR 0044; lane PREC, PREC-01..PREC-09): a likely
definition over LSP; then more uses proved without a classpath, by `Type.member` and static imports, types of the
same package, and receivers whose type is written; then uses proved to belong to another class sent last, and
implementations told apart (overrides, PREC-09, wait until after the CLI). Judged against javac on the corpus:
uses proved, definitions answered, and uses of another class among a references list's first 50. No wrong `exact`.
**Beside it, from the day M1 passes: the memory lane** (the owner, 2026-12-22), for the row waived in §1.7:
IDX-37, then IDX-36, then IDX-38.
**Then, still before the CLI: M3**, libraries and generated code (ADR 0047, §10.3). The milestones keep their names: M3 comes before M2.
**Right after the gate: incoming calls** (IDX-35), over LSP and as `jfl calls --incoming` (ADR 0042).

### 10.3 M3: libraries and generated code (before M2)

**It comes after lane PREC and before the CLI** (ADR 0047). In this order, by the measured gain for the effort
(`doc/tasks.md`, lane PROJ, has the figures): the members Lombok adds (PROJ-06, which needs nothing
of lane PREC after PREC-03 and may start beside the rest of it); the table of the
JDK's names (PROJ-04); third-party JARs with the Gradle model (PROJ-11, PROJ-03, PROJ-01, PROJ-08), then the JDK's types on
the same model (PROJ-07) and modules (PROJ-02); generated sources found on disk, as possibly stale
and never a proof (PROJ-09); hover and definition into libraries (PROJ-05).

The Gradle model (§5.7), by an init script of ours that the user runs first (ADR 0048), kept
per build fingerprint and shared; `EnvironmentKey`; the JAR and JDK class-file index shared by
checksum, multi-release aware. Tasks PROJ-01..PROJ-09.
**Gate:** classpath divergence isolates environments; no test-to-main leaks (a main source set
never sees test-only types); malformed-JAR fuzzing clean; hover and definition resolve into
library types; no wrong `exact` against javac on the four corpus sizes, with the JDK, the libraries and Lombok's members in play, and the
shares proved reported before and after; without the opt-in, no Gradle process started by `jfl`; without a model, no proof through a JAR.

### 10.4 M4: resolver and semantic diagnostics

The resolver chosen by DEC-04, classpath-aware, which starts from what lane PREC proves from source alone
(§10.2); `javac` workers (our own warm worker, scip-java plugin) with processor handling; the SCIP baseline import formerly planned as M6, if DEC-04 keeps it
(SEM-08), with `scip-java` as the oracle throughout. Tasks SEM-01..SEM-08.
**Gates:**
- **Precision** ≥ 99.5 % of `exact` answers agree with SCIP on the target repository.
- **Coverage** ≥ the DEC-04 share of call sites resolve `exact`, reported per construct; no
  construct silently drops out.
- **Recall of the envelope:** for every SCIP reference, it is in `exact ∪ possible` when
  `complete=true` (zero misses).
- **Real-corpus cases** (BENCH-05): at least 300, checked by SCIP, hold. Moved here from M1 (the owner,
  2026-12-23), since they check binding that mostly arrives with this resolver.
- **Diagnostics:** zero false errors on a clean checkout of the target repository (Lombok and
  MapStruct included); p95 under E3's budget.

### 10.5 M5: outgoing calls and release preview

Outgoing calls with dispatch marking (REL-01, which may start once SEM-03 has landed; incoming calls
come after M2, §10.2); resource limits, watcher recovery, crash and
restart soak; fuzz and mutation lanes (the benchmark lane runs from FND-01 on); release workflow;
the final agent eval against all baselines. Tasks REL-01..REL-06.
**Gate:** E0 metrics beat both baselines on the full task set at 10 concurrent worktrees.

### 10.6 M6: folded into M4

The SCIP baseline import is a small step once `scip-java` is the oracle and the scip-java plugin
runs in the javac worker, so it is SEM-08 in M4, kept or dropped by DEC-04 (ADR 0009, as amended).

---

## 11. Security and untrusted input

| Threat | Mitigation | Pinned by |
|---|---|---|
| Another local user talks to the daemon | `0700` state dir, `0600` socket and lock, peer uid check | IDX-12 integration tests |
| A crafted Java file, class file, JAR or frame crashes or exhausts the daemon | bounded parsers, no panics, size and depth limits, fuzz targets | IDX-07, PROJ-03, LSP-01, REL-03 |
| Zip bombs and path tricks in JARs | entry count, ratio and size caps; entries never extracted to disk by name | PROJ-03 |
| Running untrusted build code | the Gradle model runs the build's own code with the user's rights, so the user runs it, or allows `jfl` to: opt-in per repository, from the user's configuration and never the repository's; never on the request path | PROJ-01 |
| Command injection through file names | argv only through `jfl-process`, never a shell | IDX-04 |
| Leaking source text | logs carry no source text or file contents; no telemetry | fnd §5 review |
| Symlinks escaping a worktree | the scanner follows no link; every read and stat of a view's file refuses one at any component below the root, in the call that opens it (`openat2` with `RESOLVE_NO_SYMLINKS`, `O_NOFOLLOW_ANY` on macOS), whatever named the path. A `.gitignore` that is a link has no rules, as in Git, and is not opened. Exceptions, read from outside the view: Git's own files, `info/exclude` among them; the client's own open document; and `lombok.config` in each directory above the root, that one name alone, at most 64 KiB, never through a link at the file itself, and none of its text shown (IDX-68); and what the Gradle model rests on (PROJ-01): the build's files that Git lists are opened by their path, so that only a link at the file itself is refused, and the JARs and the user's own Gradle settings lie outside the view, links followed as Gradle follows them. The settings are three names and at most 64 scripts below Gradle's home; of all of these only digests, sizes, times, hashes of words and paths are kept, and no text is shown | IDX-06, IDX-39, IDX-41, IDX-68, PROJ-01 |

---

## 12. Observability

`tracing` with fixed `snake_case` event names, data in fields; a healthy daemon logs (almost)
nothing at INFO (fnd §5). `jfl status --json` is the operator and agent view: views, generations,
pending events, coverage (indexed and unindexed modules), environments, workers, limits reached,
and the reasons answers are incomplete. Nothing is ever sent off the machine: no telemetry, no
update check, no crash upload.

---

## 13. Risks

| Risk | Mitigation |
|---|---|
| `possible` lists are long and cost tokens | group by file, cap with counts, `--exact-only`; measure tokens in E0 |
| Agents ignore the skill and keep grepping | E0 measures it; tune the skill text; hover status nudges through LSP |
| `javac` false errors from processors erode trust | `-proc:none` + generated-source roots + suppression; zero-false-error gate |
| `javac` workers eat memory with many environments | cap workers, LRU-evict, share by `EnvironmentKey` |
| Subagents start their own LSP proxies (confirmed: claude-code#64536) | proxies are thin and the daemon is shared: the cost is per process, not per index |
| The server starts mid-task and the first answers are slow | fast `initialize`, partial answers with `complete=false`, a SessionStart hook can warm the daemon |
| `jdtls` is good enough | kill criterion §1.3 against stock jdtls; if jfastlsp cannot beat it on speed with honest envelopes, stop or rescope (never ship jdtls) |
| JetBrains ships a headless, agent-licensed IntelliJ LSP ([IDEA-393669](https://youtrack.jetbrains.com/projects/IDEA/issues/IDEA-393669)) | it would be one more comparison arm beside stock jdtls (ADR 0028, amended); recheck at each milestone |
| `kmp-lsp` (MIT, active) converges on the same niche | it is an E0 arm and a bench arm; forking its resolver or JAR cache is the mitigation |
| A reused upstream stalls (tree-sitter-java-orchard has a small team; `itf`, `gen-lsp-types` and `ristretto_jimage` are 0.x) | pin exact versions or commits, name a runner-up in each ADR (§16); for the grammar, the switch-back boundary and both-grammar corpus tests of ADR 0022 (amended) |
| A speed regression lands unnoticed | the BENCH lane from FND-01 on; the >10 % gate from M1 (§1.7) |
| Facts about Claude Code drift (operations, `bin/` policy, cloud LSP, `.lsp.json` keys, one server per subagent) | re-check at each milestone gate; smoke test on the current release |
| tree-sitter grammar gaps on new Java syntax | the grammar version is part of `SyntaxKey`; parse errors are diagnostics, never crashes; corpus cases per Java release |
| The target repository is private | harnesses public, runs owner-side, aggregates only (§9.1) |

---

## 14. Open decisions

Each open choice is a task that records an ADR; nothing here is decided by an implementer.

| Decision | Task | Input |
|---|---|---|
| Target Java repository | DEC-01 (owner) | the criteria sheet of DEC-01 |
| Go/no-go and the kill criterion | DEC-02 ⛳ (owner), a one-page memo (§9.3) | the field test, stock jdtls beside it |
| Storage tier | DEC-03 (owner): **decided 2026-11-18**, the §5.5 default | E1 |
| Resolver | DEC-04 | E2 |
| Semantic diagnostics in v1 | DEC-05 | E3 |
| What `complete` covers | the M1 checkpoint (owner): **decided 2026-12-23**, changes through the view's own paths (ADR 0041) and the view's files, not generated code (ADR 0043) | `doc/eval/m1.md` |
| `referencesMode` default | DEC-06 (owner): **decided 2026-12-21**, `superset` with `possible` cut by default (ADR 0040) | the list sizes of LSP-03 and LSP-07; E0 (EVAL-04) confirms it |
| Operation priority | DEC-06 (owner): **decided 2026-12-22**, the build order after M1 (ADR 0042, §10.2); **changed 2026-12-23**: precision from source alone before the CLI (ADR 0044); **changed 2026-12-24**: then libraries and generated code (M3), then the CLI (ADR 0047) | what the index can answer today and what the client's tool can call; E0 (EVAL-04) confirms it |
| M1 with the large tier's memory row over | BOOT-08 (owner): **waived 2026-12-22**, a fast follow-up right after M1 (§1.7) | IDX-29's measurements |
| Confirm the Proposed defaults (ADRs 0005–0010, 0013–0031) | DEC-07 (owner): **decided 2026-11-17** (ADRs 0033–0036 and the amendments) | this plan and the survey evidence |
| The §1.7 speed targets | DEC-02 ⛳ (owner) | the owner's Mac, idle (BENCH-08), beside the BENCH-03 baseline |
| Shared skills plugin or repo-local skills | DEC-08 (owner): **decided 2026-11-17**, repo-local for now | the plugin-marketplace option of §16 |
| Keep the SCIP baseline import (SEM-08) | DEC-04 | E2 and M4's coverage gap |
| javac worker build and launch | SEM-04 (ADR) | startup cost |

Settled by the reuse survey and accepted by the owner on 2026-11-17: Git access is the `git` CLI
(ADR 0024); M6 is folded into M4. The Gradle model was to wrap the build server (ADR 0026), until
ADR 0048 (2026-12-29).

---

## 15. Design history

Plan v3 replaced the design half of v2 (2026-11-11). The changes and their reasons:

| v2 | v3 | Reason |
|---|---|---|
| Return nothing unless exact | Every answer says how complete it is: `exact`, `possible`, `complete` | an empty reference list is the worst answer an agent can get |
| LSP the only carrier | a JSON CLI and LSP over one engine | the CLI carries the full envelope and works in cloud sessions |
| typeDefinition among the features | hover, document and workspace symbols, implementation, call hierarchy | the operations Claude Code's LSP tool calls |
| semantic diagnostics later | semantic diagnostics in v1 from `javac` workers, asynchronous | Claude Code pushes diagnostics after every edit; type errors are what agents make |
| go/no-go on syntax-artifact reuse | an agent eval plus a resolver bake-off plus an absolute parse time | tree-sitter parsing is cheap; the real costs are elsewhere |
| precision gate alone | precision and coverage gates | precision on a self-chosen subset can be gamed |
| a view per connection | a view per request URI; nested worktrees excluded | agent worktrees live inside the main checkout |
| snapshots, tombstones, GC from the start | only if E1 says so | infrastructure follows measurements |

Kept from v2: no builds or JVM on the request path; filesystem watching as hints, not truth;
the three-key cache split; differential tests against SCIP; a single daemon owner; Gradle as
opt-in trusted code; the golden corpus and fault injection.

v3.1 (BOOT-01) applied the reuse survey (§16, ADR 0019) and the owner's direction to benchmark
early (§1.7, ADR 0031): the jdtls baseline is multiplexed, the Gradle model and the javac worker
are reused, E0 runs on Harbor, Stack Graphs and M6 are gone, and the foundation is maintained
tools instead of a ported `xtask`.

v3.2 (BOOT-02, 2026-11-17) records the owner's decisions at the FND checkpoint: MIT only (ADR
0033); the LSP carrier first and the CLI second (ADR 0034, M1 and M2 swapped); mayfly's `xtask`
ported piece by piece after all (ADR 0035, lane XT); our own javac worker instead of a fork (ADR
0036); jdtls for testing and comparison only, so the kill criterion is "stop or rescope", never
"ship jdtls" (ADR 0028; FND-12 then removed the proxy built for it); tree-sitter-java-orchard
pinned exactly with a switch-back boundary (ADR 0022); `ristretto_jimage` and Rust 1.99.1 (ADR 0023, FND-10); Quint
models plus `proptest-state-machine` tests (ADR 0007).

---

## 16. Reuse and dependencies

The owner's rule: don't reinvent the wheel. Reuse by default; build only what nothing maintained
does. This section holds the rule and the survey behind it (ADR 0019 recorded them; the owner
retired it into this section on 2026-11-24). A survey on 2026-11-16 read crates.io, the
projects' repositories and their release pages; versions and dates below are from that day and
are re-checked by the task that adds each dependency (a version is never invented). Every task
that adds a subsystem says on its card what reuse it considered (a **`Reuse considered:`**
line), and a hand-built subsystem that has a maintained alternative records why (the commit
message, or an ADR when the context is worth keeping). Licences stay permissive in the binary:
GPL code is never linked, and EPL-2.0 jdtls runs only as a separate process (§16.2). Where an
upstream is a one-maintainer fork or a 0.x crate that breaks on minors, it is pinned exactly and
its risk is listed in §13.

The survey also found that nothing published shares indexes across Git worktrees
([codebase-memory-mcp](https://github.com/DeusData/codebase-memory-mcp/discussions/436) treats
worktrees as separate projects; jdtls shares library indexes only) and that subagents do not
share a language server (§9.2), which makes the shared daemon the part to build.

### 16.1 Build or reuse

| Subsystem | Verdict | ADR |
|:--|:--|:--|
| Shared daemon, thin proxies, per-worktree views, freshness, envelope, storage layout | **build**: nothing published shares indexes across worktrees | 0016, 0017 |
| LSP protocol and types | reuse `lsp-server`, `gen-lsp-types`, `line-index` | 0020 |
| Daemon IPC and single instance | reuse LSP framing, std `File::try_lock`, `rustix`; copy sccache's handshake, Biome's proxy | 0021 |
| Java syntax | reuse `tree-sitter` + `tree-sitter-java-orchard`; own queries | 0022 |
| Class files and the JDK API | reuse `rawzip` + `miniz_oxide`, `cafebabe`, `ristretto_jimage` for `lib/modules`; `ct.sym`; own signature parser | 0023 |
| Git | reuse the `git` CLI; stat-only hot path | 0024 |
| Watching and walking | reuse `notify` 9.0 (without `notify-debouncer-mini`, §16.2), `ignore` 0.4; turborepo's cookie file for `jfl sync` | 0019, 0037 |
| Storage | reuse `rusqlite`, `fst`, `postcard`, `blake3`; own CAS directory | 0025 |
| Gradle model | **build** an init script; microsoft/build-server-for-gradle is the way back | 0048 |
| javac worker | **build** a small worker with one warm javac context; scip-java plugin | 0036 |
| Resolver | E2 decides; javac-attributed arm added, Stack Graphs dropped | DEC-04 |
| SCIP oracle and baseline | reuse `scip-java`, the `scip` crate | 0009 |
| Baseline (testing and comparison only) | **reuse** stock jdtls, started by the bench arm; nothing of ours wraps it | 0028 (amended) |
| Agent evaluation | **wrap** Harbor; Multi-SWE-bench Java control | 0029 |
| Benchmarks | reuse hyperfine, divan or criterion, github-action-benchmark; a pinned real corpus | 0031 |
| Engineering foundation | **port** mayfly's `cargo xtask` piece by piece over today's just, mise and scripts; external tools stay (cargo-deny, gitleaks, zizmor, actionlint, shellcheck, hyperfine, nextest, Quint and the rest) | 0035 (superseding 0030) |

### 16.2 Product crates

| Crate | Version (date) | Licence | Used by | Note |
|:--|:--|:--|:--|:--|
| `lsp-server` | 0.10.0 (2026-07-16) | MIT OR Apache-2.0 | `jfl-adapter-lsp`, `-ipc` | rust-analyzer's; its message types only, none of its I/O (below) |
| `gen-lsp-types` | 0.11.0 (2026-07-28) | MIT | `jfl-adapter-lsp` | LSP 3.18 metamodel; exact pin |
| `line-index` | 0.1.2 | MIT OR Apache-2.0 | `jfl-domain`'s tests and benches | UTF-8 ↔ UTF-16; the property-test oracle |
| `tokio`, `tokio-util` | 1.55, 0.7.20 | MIT | daemon side only | `peer_cred()`, `CancellationToken` |
| `rustix` | 1.1.7 | Apache-2.0 WITH LLVM-exception OR Apache-2.0 OR MIT | `jfl-process`, `jfl-adapter-ipc`, `jfl-adapter-fs`, daemon start | safe `setsid`, uid and mode checks; the group kill, `waitid`, pidfd and `poll(2)` of the child runner; `statfs` and a zero-timeout `poll(2)` of `/proc/self/mountinfo` (IDX-09, IDX-22) |
| `tree-sitter`, `tree-sitter-java-orchard` | 0.27.3 (DEP-05), 0.5.25 (2026-11-15) | MIT | `jfl-adapter-java` | C via `cc` |
| `rawzip`, `miniz_oxide` | 0.5.3, 0.9.1 | MIT; MIT, Zlib or Apache-2.0 | `jfl-adapter-classfile` | JARs and `ct.sym`; `rawzip` with `std`, `miniz_oxide` with no feature, `with-alloc` in tests alone (PROJ-11) |
| `cafebabe` | 0.9.0 (then the fix commit, ADR 0023) | 0BSD | `jfl-adapter-classfile` | signatures and annotations, weighed anew by PROJ-03 |
| `ristretto_jimage` | =0.35.0 | Apache-2.0 OR MIT | `jfl-adapter-classfile` | `lib/modules`; needs Rust 1.99.1 (FND-10) |
| `notify`, `ignore` | 9.0.1 (DEP-07, DEP-09), 0.4.35 | CC0-1.0 (its Linux backend `inotify`: ISC, and its `xxhash-rust`: BSL-1.0, per-crate exceptions), Unlicense OR MIT | `jfl-adapter-fs` | `notify` 9 asked for `notify` 8's event kinds; on macOS it caps a process's FSEvents roots (one per view) at a twelfth of the soft `RLIMIT_NOFILE`; `notify-debouncer-mini` not taken (IDX-06, 2026-11-18): its path-keyed map drops the backend's overflow event, its channel is unbounded and it carries `tempfile`; a bounded, coalescing hint queue in `jfl-application` (`hints.rs`) replaces it |
| `memchr` | 2.8.4 | Unlicense OR MIT | `jfl-adapter-fs`, `jfl-lang-java` | already in the lock file through `ignore`; finds the unread files that write a name (LSP-09), and a value's name in a source text before the file is parsed (PROJ-06). `grep-searcher` and `grep-regex` (`rg`'s own) not taken: they are not in the tree, and a word's bytes in a buffer already read need neither lines nor a pattern |
| `unicode-normalization` | 0.1.26 | (MIT OR Apache-2.0) AND Unicode-3.0 | `jfl-application` | a file's name composed as macOS's Git composes it, where names are compared (IDX-46); its one dependency, `tinyvec`, was in the lock file. `icu_normalizer` not taken: at least four more crates for the same tables |
| `mimalloc` | 0.1.52 (libmimalloc-sys 0.1.49, mimalloc v3) | MIT | `jfl-composition`, Linux only | the global allocator, `override` (tree-sitter's C allocates through it) and `no_thp`, no default features; IDX-19 measured it: a cold full index of medium 0.2–0.3 s faster for about 25 MiB more RSS (`doc/bench/README.md`). Linux only: every measurement was made there, and on macOS `override` would replace the default malloc zone untested; macOS opts in after a `macos.yml` run. It stays the allocator on Linux (the owner, 2026-12-21, on IDX-19's numbers) |
| `rusqlite` (bundled), `fst`, `postcard`, `blake3` | 0.43.0, 0.4.7, 1.2.0, 1.8.9 | MIT, Unlicense OR MIT, MIT OR Apache-2.0, CC0-1.0 OR Apache-2.0 | `jfl-adapter-store` | tier by DEC-03 |
| `scip` | 0.10.0 | Apache-2.0 | `jfl-oracle`, SEM-08 | pins `protobuf` =3.7.2 exactly |
| `clap`, `serde`, `serde_json`, `schemars`, `camino`, `thiserror`, `anyhow` | 4.6, 1, 1, 1.2, 1.2, 2, 1 | MIT OR Apache-2.0 (schemars MIT) | CLI, protocol | `anyhow` only in binaries and tools |
| `tracing`, `tracing-subscriber`, `tracing-appender` | 0.1.44, 0.3.23, 0.2.5 | MIT | composition | the LSP proxy never logs to stdout |
| `insta`, `expect-test`, `assert_cmd`, `trycmd`, `proptest`, `jsonschema` | 1.49, 1.5, 2.2, 1.2, 1.12, 0.61 | Apache-2.0 or MIT | tests only | `insta` JSON redactions for generations and times |
| `proptest-state-machine` | checked by the first task that adds it | MIT OR Apache-2.0 | tests only | state-machine tests beside the Quint models (ADR 0007, ver §6.4) |

`deny.toml` therefore allows MIT, Apache-2.0, Apache-2.0 WITH LLVM-exception, 0BSD, CC0-1.0,
Unlicense, BSD-3-Clause and Unicode-3.0 (Unicode's data tables); anything else needs a recorded reason
(fnd §7.4). jfastlsp itself is MIT only (ADR 0033). Runtime-optional JVM pieces (run, not linked
or bundled): our own javac worker (MIT), scip-java's plugin (Apache-2.0), and jdtls (EPL-2.0, a separate process only, started by `jfl-bench`'s comparison arm, for
testing and comparison).

**The LSP stack** (ADR 0020 recorded it; retired into this section 2026-11-24). `jfl lsp` must
control the order of `didChange` against requests, per-operation deadlines and cancellation, and
needs correct LSP types:

- **`lsp-server`** gives the scheduler shape of rust-analyzer and ruff: a synchronous main loop
  that applies notifications in order and runs requests on a pool against an immutable snapshot.
  Only its message types are used (`Request`, `Notification`, `RequestId`; §5.3): its
  `Message::read` and `write` and its `Connection` transports read without a length limit and
  pass every message's text to `log::debug!`, which bridged into `tracing` would log source
  text (fnd §5), so the root `clippy.toml` denies those calls in every crate and frames go
  through `jfl-protocol`. Cancellation is ours: `$/cancelRequest` sets a token the query engine
  checks; `RequestCancelled` (-32800), and `ContentModified` (-32801) for a stale generation.
- **`gen-lsp-types`** is generated from the official LSP 3.18 metamodel and tells `null` from
  absent (rust-analyzer and ruff moved to it in 2026). Pinned exactly: every spec change is a
  breaking release, so a bump is its own commit. We advertise only the LSP 3.17 features §2.5
  lists.
- **`line-index`** converts UTF-8 offsets to UTF-16 positions. The conversions stay in
  `jfl-domain` (§2.3); `line-index` is not `#![no_std]`, so the domain keeps its own conversion
  and `line-index` is its property-test oracle.
- Both protocol crates live in `jfl-adapter-lsp`, wrapped there by `deny.toml` (which lets the
  IPC adapter use `lsp-server` too, ADR 0021). The in-process tests keep rust-analyzer's slow-tests shape (a server in
  process, a client sending and receiving) on a bounded in-memory byte pipe
  (`jfl_adapter_lsp::memory`) through the same reader and writer as stdio, not
  `Connection::memory()`, whose `Value` results would leave the typed path and whose channels
  are unbounded (LSP-01; `crates/jfl-adapter-lsp/tests/server.rs`); black-box transcripts run
  against the built binary (ver §2).

### 16.3 Rejected, and why

| Option | Why not |
|:--|:--|
| `lsp-types` 0.97, `tower-lsp` 0.20 | stalled (2024) and unmaintained (2023); runner-up `tower-lsp-server` 0.24 (async, on gen-lsp-types, used by Biome and Oxc) when final, after testing notification order under load |
| `async-lsp` | pinned to `lsp-types` 0.95; its design is copied |
| `jsonrpsee`, `tarpc` | heavy, or a second protocol no LSP tool can read |
| `fs2`, `fd-lock`, `fs4`, `daemonize`, `single-instance` | std file locks since Rust 1.89; `fork()` in a threaded process |
| upstream `tree-sitter-java` 0.23.5 | dormant since 2024-12; no Java 25 `import module`; runner-up |
| `java-lang` | too new (1.4k downloads), no incremental reparse |
| `zip` | six dependencies and an encoder for what `rawzip` and `miniz_oxide` do, and no limit on entries (PROJ-11) |
| `ristretto_classfile`, `noak`, `classfile-parser`, `jimage` | heavy (the runner-up to cafebabe); `unsafe`; incomplete; Windows FFI |
| forking java-language-server's compiler core | its `ReusableCompiler.java` is GPL-2.0 with the Classpath Exception; its body erasure serves autocomplete (ADR 0036) |
| `gix`, `git2` | linked-worktree gap; C build |
| `bincode`, `bitcode`, `tantivy`, `salsa` | unmaintained (RUSTSEC-2025-0141); no format stability; overkill for symbol names; experimental persistence and a database per process |
| `redb` | the storage runner-up (pure Rust; MVCC snapshots map onto pinned generations) if SQLite write contention or WAL checkpoints show up |
| `rkyv` | a measured optimisation only, never adopted for its own sake |
| `cacache` | quiet and SHA-based; its layout is copied for our own blob directory (§5.5) |
| Stack Graphs | archived 2025-09 |
| Serena's application | GPL-3.0; ideas only |
| forking kmp-lsp (MIT, Rust) as the product | no worktree handling, Kotlin-first; kept as an E0 arm and a §13 fallback if it converges on this niche |
| our own E0 harness, or `claude plugin eval` as the main one | rebuilds what Harbor has; two arms only, a 120 s scaffold, no custom graders (ver §11) |
| the IntelliJ LSP | proprietary, no headless launcher yet (plan §13) |
| `cargo-make`, `cargo-bylaw` | stale; too young (ADR 0030). mayfly's `xtask`, rejected by ADR 0030, is ported after all (ADR 0035) |

### 16.4 Agent workflow

The `/work`, `/orchestrate` and `/review` skills stay in this repository's `.claude/` for now.
The alternative is one personal marketplace (`pzmi/claude-plugins`) with one `sdlc` plugin
holding the three skills, parameterised by each repository's `CLAUDE.md` and `doc/`, added with
`claude plugin marketplace add … --scope project` and pinned by `ref`/`sha`, with
`claude plugin eval` cases for "never pushes without the gate", "review cites file:line" and
"stops at ⛳". The owner decided at DEC-08 (2026-11-17): the skills stay repo-local for now; the
shared plugin is deferred.
