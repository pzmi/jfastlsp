# jfastlsp: verification strategy

**Status:** plan, 2026-11-16. Owner: Patryk Żmigrodzki.

This document owns *how jfastlsp is shown to be right*: the test levels, determinism, golden
fixtures, contract suites, the Quint models and their conformance replay, the oracles, fuzzing,
mutation, benchmarks, the agent evaluation, the lanes that run each of them, and what counts as
evidence. [`plan.md`](plan.md) owns behaviour, [`foundation.md`](foundation.md) owns the rules
that enforce structure, and [`tasks.md`](tasks.md) owns order. A citation "ver §6" points here.

---

## 1. Principles

1. **Independent oracles.** Something that checks production must not share production's
   assumptions. The Quint models are written before the code they govern (ADR 0007); `jfl-oracle`
   and `jfl-eval` import no production crate (fnd §2.7); SCIP comes from a different indexer;
   golden fixtures are files, not round trips.
2. **Fail closed.** A missing tool, an empty selection, a trace that does not decode, a fixture
   that does not compile, or a harness that crashed is never a pass. Every check has a negative
   control showing it can fail.
3. **Four verdicts** for evidence-producing runs (conformance generation, Apalache, oracle runs,
   evaluations): `PASS`, `FAIL`, `INCONCLUSIVE` (the run did not reach what it set out to test)
   or `HARNESS_ERROR`. Only `PASS` is success.
4. **Lowest level that can fail.** A test lives at the lowest level that can fail for the reason
   it exists (§2). A rule about position conversion is a unit test, not an LSP transcript.
5. **Races are found, never retried.** nextest runs with zero retries. A failure that passes on a
   rerun is a race: repeat it, read its trace, name the race, then add a test that forces the
   interleaving every time (barriers, scripted fakes, fake clock).
6. **`complete=true` is the property agents rely on most.** It has its own oracle (§7.2), its own
   mutation suite (§7.3) and its own model invariant (plan §7.1).
7. **Performance claims need a benchmark** (§10). No budget is set or loosened from a guess.

---

## 2. Test levels

| Level | Location | May use | Gate stage | A test lives here when |
|:--|:--|:--|:--|:--|
| **Unit** | `#[cfg(test)] mod tests` beside the code | the crate under test | `unit-tests` | it decides a pure rule: position conversion, key derivation, envelope ordering, completeness computation, a transition table |
| **Property** | `proptest!` in `src/` or `tests/properties.rs` | generated inputs, committed regression seeds | `unit-tests` | a law holds for all inputs: encoding round trips, generations increase, `possible` ⊇ every name-and-arity match, framing never allocates past the limit |
| **Golden** | `fixtures/`, `crates/<c>/tests/fixtures/` (§4) | files, the codec | `unit-tests`, `integration-tests` | a byte-level shape is a promise: protocol JSON, `--json` output, LSP transcripts, the Java corpus's summaries |
| **Component** | `crates/jfl-application/tests/` | real application code, testkit fakes, fake clock, paused Tokio time | `integration-tests` | a use case behaves across several steps with no OS resource: pinned generations, reconcile, diagnostics coordinator |
| **Contract** | suites in `jfl-testkit::contracts`, run from each implementation's crate (§5) | the port, a factory | `integration-tests` | a fake and a real adapter of one port must agree |
| **Integration** | `crates/jfl-adapter-*/tests/`, `crates/jfl-composition/tests/` | real files and Git repositories in tempdirs, real Unix sockets, real children through `jfl-process`, the pinned JDK | `integration-tests` | the reason is an OS or library fact: `flock`, socket modes, peer credentials, `git` behaviour, `javac` output |
| **E2E** | `crates/jfl-cli/tests/e2e_*.rs` | the built `jfl`, fixture projects copied to tempdirs, `assert_cmd` | `e2e-tests` | the promise is a process boundary: CLI output, exit codes, spawn on demand, restart |
| **LSP conformance** | `crates/jfl-cli/tests/lsp_*.rs` + `fixtures/lsp/*.jsonl` (a fixture worktree under `fixtures/lsp/worktree/`) | the built `jfl lsp` over stdio, scripted transcripts (`jfl_testkit::lsp_transcript` documents the format, the `{{root}}` placeholders and the normalisation) and live sessions for steps that wait on an answer (a daemon killed mid-session) | `lsp-conformance` | the promise is LSP 3.17 behaviour: framing, lifecycle, encodings, cancellation, errors, every advertised method |
| **Architecture** | `tools/jfl-architecture` + cases and fixtures (fnd §3) | `cargo_metadata`, the source tree, `cargo-deny`, clippy | `architecture`, `deny`, `clippy` | the rule is structural: edges, purity, authority, naming |
| **Conformance** | `formal/` + `crates/jfl-conformance` (§6) | Quint (pinned), `itf`, real code behind drivers | `formal-*`, `conformance-replay` | a model step must equal what production does |
| **Formal verify** | `just formal-verify` (§6.3) | Apalache (pinned) | weekly, by hand | an invariant must hold for every behaviour to a bound |
| **Differential and oracles** | `tools/jfl-oracle` (§7) | the built `jfl`, SCIP indexes, the golden corpus, the real-corpus cases | `integration-tests` (golden corpus), `bench.yml` (real corpus), owner-run (target repository) | an answer must agree with an independent indexer, or completeness must survive an inserted caller |
| **Fuzz** | `fuzz/` (§8) | `cargo-fuzz` on the pinned nightly | nightly | a parser must survive hostile input |
| **Mutation** | `just force-conditions`, `just mutation` (§9) | xtask, `cargo-mutants` | `force-conditions` in the review of a product commit; full weekly | the question is whether the tests can fail |
| **Benchmark** | `crates/*/benches/`, `tools/jfl-bench`, `just bench` (§10) | divan or criterion, hyperfine, the pinned real corpus, recorded machine facts | `bench.yml` on every candidate, before `main` moves; `bench-gate` from M1 | a latency, memory or throughput claim |
| **Agent evaluation** | `tools/jfl-eval` over Harbor (§11) | Claude Code trajectories, the target repository, the Multi-SWE-bench control | owner-run per milestone | the claim is about agents finishing tasks |

Rules across levels:

1. **Naming and shape.** `should_<outcome>_when_<condition>` with `// given`, `// when`,
   `// then` in order (fnd §3.3).
2. **No mocks.** Real objects first, testkit fakes second; no mocking framework, no patching of
   production functions. A fake is never looser than production (§5).
3. **Isolation.** Tempdirs per test; a fresh state directory and socket per test; fixture
   projects copied, never used in place; no fixed paths, no network.
4. **nextest.** Profiles `default`, `ci` (no fail-fast, JUnit) and `serial`; `retries = 0` in
   every profile; slow-timeout 30 s, terminated after four periods. Tests that start the daemon
   or a JVM share a test group bounded to the lane's parallelism (FND-02): such a test lives in a
   module named `daemon_or_jvm`, which `.config/nextest.toml` puts in the `daemon-or-jvm` group.
5. **Nothing skips.** A test that cannot find its environment (the pinned JDK, `git`) fails. Tests
   that need the target repository or a Claude Code run live in owner-run harnesses, never in the
   gate.

---

## 3. Determinism

1. **Fake clock.** Time reaches application code only through the `Clock` port. Deadlines, idle
   eviction, backoff and freshness stamps are tested on fake time (`tokio::time::pause` where
   Tokio timers are involved).
2. **Seeded randomness.** Anything randomised (property tests, trace generation, the completeness
   oracle's choice of module) takes an explicit seed, prints it on failure, and reproduces with it. **In the gate the seed is fixed, in one place**
   (`SEED` in tools/xtask/src/catalog.rs, for the property tests and `conformance-replay`), so a landing is red only for what
   it changes. It is changed only deliberately, never to get green. `properties.yml` draws new seeds every night (`just
   properties`, `just conformance all`); a case found there becomes a named test in the commit that mends it (FND-25). A property
   test sets no seed itself, or the night could not change it.
3. **No sleeps** (`ARCH-test-sleep`). Synchronisation is by channels, barriers, scripted fakes and
   fake time.
4. **The poll helper.** `jfl_testkit::poll::wait_until(deadline, reason, condition)` is the only
   sanctioned wait, for real-OS conditions in integration and e2e tests (a daemon's socket
   appeared, a child exited, a watcher event arrived). It is bounded, carries a reason shown on
   timeout, and is never a correctness oracle.
5. **A signal a test waits on promises exactly what its documentation says.** "Ready", "fresh"
   or "published" is read only from a signal documented to mean that (`jfl status --json`
   fields, `jfl sync` returning), never from a log line or a side effect that happens to come
   first.
6. **Property seeds** are persisted under `crates/<c>/proptest-regressions/` and committed; case
   counts come from the gate stage, never from code.
7. **Race tests** are bounded by iteration count, never by time, and include a negative control
   showing the naive implementation really races.

---

## 4. Golden fixtures

A golden fixture is a committed file that production must produce or accept byte for byte (after
documented normalisation of absolute paths and timestamps). Goldens are never rewritten to get
green; a deliberate change rewrites them in a commit that says why, with the `Impact:` line naming
the schema. `fixtures.lock` holds each fixture's SHA-256 (`ARCH-fixtures-lock`, IDX-07).

| Fixture set | Location | Pins |
|:--|:--|:--|
| Protocol messages | `crates/jfl-protocol/tests/fixtures/` | every message, both directions, each protocol version |
| CLI `--json` | `crates/jfl-cli/tests/fixtures/json/` | the envelope and every subcommand's output |
| LSP transcripts | `fixtures/lsp/*.jsonl` | client and server messages in order, per scenario (§2 LSP conformance) |
| Java projects | `fixtures/java/projects/` | small synthetic projects: single module; multi-module Gradle; a main checkout with three nested `.claude/worktrees/*`; Lombok and MapStruct; generated sources present and missing; a multi-release JAR; Java 8, 17 and 21 syntax |
| Java summaries | `fixtures/java/summaries/` | the expected `FileSummary` of each corpus file |
| Resolution cases | `fixtures/java/resolution/` | 200+ cases by construct (static call, field or parameter receiver, chain, `var`, lambda, stream, method reference, overload, inheritance, generics, Lombok member, inner and anonymous classes, static imports) with the expected `exact` target or the expected `possible` reason (EVAL-07) |
| Class files and JARs | `fixtures/jars/` | built from committed Java sources by a test, never committed as opaque binaries, except malformed inputs for refusal tests |
| Real-corpus cases | `fixtures/corpus/` | expectations only, keyed by repository, commit, file and position over the pinned corpus of `doc/bench-corpus.md` (definitions, references by construct, symbols), with `scip-java` as the oracle; the corpus code is fetched, never committed (BENCH-05) |

Every Java fixture compiles with the pinned JDK (`java-fixtures` stage, EVAL-07), except files in
`fixtures/java/broken/` which exist to fail and say so in a header comment. Toy fixtures pin
shapes; **the real corpus pins scale**: every query and index task also runs its correctness
tests against the real-corpus cases (small corpus in the gate, medium and large in `bench.yml`).

---

## 5. Contract suites

For each port of plan §6.4, `jfl-testkit::contracts::<port>` holds one suite, parameterised by a
factory, run against the testkit fake **and** the real adapter from the adapter's crate. Each
suite's own tests run it against a deliberately broken implementation and assert it fails. The
suites verify refusals, ordering, idempotency, cancellation, error mapping and resource cleanup.
The fake must not be looser than production: where the real adapter can fail (a stat racing a
delete, a worker crash), the fake can be told to fail the same way.

| Suite | Implementations | Task |
|:--|:--|:--|
| `source_tree` | fake tree, `jfl-adapter-fs` | IDX-06 |
| `repo_probe` | scripted repository, `jfl-adapter-git` | IDX-05 |
| `syntax_indexer` | canned summaries, `jfl-adapter-java` | IDX-07 |
| `summary_store` | in-memory store, `jfl-adapter-store` | IDX-08 |
| `name_resolver` (bindings, proofs over canned syntax, a spent budget, implicit uses, facts) | resolution by name, `jfl-lang-java` | IDX-17 |
| `process_runner` | scripted runner, `jfl-process` | IDX-04 |
| `endpoint` | in-memory duplex, `jfl-adapter-ipc` | IDX-12 (built in IDX-12b) |
| `library_indexer` | canned API summaries, `jfl-adapter-classfile` | PROJ-03 |
| `project_model` | canned models, `jfl-adapter-gradle` | PROJ-01 |
| `compiler` | scripted compiler, `jfl-adapter-javac` | SEM-04 |

---

## 6. Formal models and conformance

### 6.1 Models and invariants

The models of plan §7, registered in `formal/models.toml` (the `MODELS` registry, FORMAL-01:
one `[models.<name>]` table per model with `file`, `main`, `steps` (Apalache's bound) and
`sim_steps` (the simulation's depth, FORMAL-03), in a pinned line shape that
xtask reads and `crates/jfl-conformance/tests/models.rs` reads again with a TOML parser, which
also keeps `formal.yml`'s matrix equal to it). `formal-typecheck` fails on a `.qnt` under
`formal/` that no entry names; `formal-test` fails on a model without a Quint test. The
toolchain's own model is `formal/smoke.qnt`, a counter (FORMAL-01; FORMAL-02 proves the harness
on it). The product's models:

| Model | Invariants | Model task | Driver task |
|:--|:--|:--|:--|
| `views.qnt` | `NoMixedGeneration`, `GenerationsIncrease`, `AtomicPublish`, `FreshAfterStat`, `CompleteIsHonest`, `NoCrossView`, `SyncIsBarrier` | FORMAL-03 | IDX-09 |
| `looks.qnt` | `RestsOnWhatWas`, `MarksAreGivenOnce`, `WhyItHolds` | PROJ-02 | PROJ-02 |
| `sweep.qnt` | `CompleteIsHonest`, `CompleteIsOfTheSweepsStart`, `WhatIsSweptHolds`, `SweepsAreFew` | IDX-83 | IDX-83, with its code |
| `daemon.qnt` | `AtMostOneOwner`, `ServedOnlyByOwner`, `NoGhostBuffers`, `ShutdownReleases`, `OwnerReachable`, `ReconnectRestores`; liveness `EventuallyServed`, checked by the `Progress` simulation `formal-verify` runs from the `progress` entry (Apalache cannot reach its counterexamples) | FORMAL-04 | IDX-12 |
| `diagnostics.qnt` | `NeverOlderOverNewer`, `PublishedMatchesVersion`, `ClosedPublishesNothing`, `FreshAfterEdit`; liveness `EventuallyUpToDate`, checked by the `Progress` simulation of its `progress` entry | FORMAL-05 | LSP-04 |

Each model has named scenarios (`run`s) for the interleavings that matter (a checkout during a
reconcile; two proxies spawning at once; results arriving in reverse order), a `val
allInvariants`, and a **broken-model control**: an action variant that must violate a named
invariant within the simulation bound, so an invariant that can never fail is caught.
[`formal-models.md`](formal-models.md) states each model's stimuli, the observation its driver
produces, its invariants, scenarios, controls and verification budget (FORMAL-03 onwards). A
scenario's regression trace comes from a scripted step (guarded branches, exactly one enabled per
state), so it does not depend on the seed; its Quint test replays the same steps as named
actions, since `quint test` runs a test that draws a value 10000 times.

### 6.2 Trace replay

The harness is `crates/jfl-conformance` over [`itf`](https://crates.io/crates/itf) 0.4 (FORMAL-02;
ADR 0007, amended): a driver implements its `Driver` trait (`step` dispatches a Quint action by
name with its picks, `observe` returns the real code's canonical observation, a serde type the
model's state decodes into through `itf`). [`quint-connect`](https://github.com/informalsystems/quint-connect)
0.1.2, which the plan named, was weighed and not taken: its `Step` cannot be built outside the
crate, so it cannot replay committed traces; its `quint run` uses Quint's default `rust` backend,
which downloads an evaluator at run time (fnd §8 rule 5); its seed and verbosity are read at
compile time; and its divergence report names no step. Its `Driver` shape is kept. xtask
generates traces (it holds the process grant) and the `jfl-conformance` binary replays them.

1. `formal/traces/regression/` holds committed ITF traces listed in `manifest.toml` (model, main,
   init, step, max steps, seed, invariant; every trace file listed, every registered model with
   one at least); `formal-freshness`
   regenerates each with `quint run --backend typescript --mbt --seed` and compares byte for byte
   outside the top-level `#meta` (Quint's timestamp and source path), naming a stale trace and
   the command that regenerates it.
2. `conformance-replay` generates, per registered model, traces with `quint run --mbt` at the gate's fixed
   seed (`properties.yml`: a new one every night), which it prints with the command that repeats the run (`just conformance <model> <seed>
   <traces> <steps>`; a budget per model, 10 traces of the model's `sim_steps` steps, measured
   and ratcheted), generates them again and fails unless the seed reproduces them, then replays them
   and the committed traces through the same drivers. Generated traces live in a private scratch
   directory outside the repository, kept and named when the stage fails. A trace that is not an
   ITF trace with Quint's `--mbt` metadata, a state the driver cannot decode, an action it has no
   case for or an empty run is `HARNESS_ERROR` (exit 3), never a pass; a model registered before
   its driver is listed as pending with the task that brings the driver, which must have a card
   in `doc/tasks.md` with an unticked `Accept:` box (otherwise `HARNESS_ERROR`), and the replay
   prints a warning naming each pending model (its traces are read, not replayed).
3. A driver decodes each step's action and nondeterministic picks, applies it to the **real** code
   (never a re-implementation of the transition), observes the real state through a canonical
   observation, and compares it with the model's projected state **after every step**, the
   initial state included. The comparison is the harness's, not the driver's: a driver supplies
   only `step` and `observe`, and reaches the replay only as a `Replayer` built from it, whose
   comparison is private to the replay (FORMAL-03), so no driver can skip it; and the
   observation must serialise to exactly the trace's variables (else `HARNESS_ERROR`), so a
   narrow observation cannot make it vacuous. A divergence reports model, seed, trace, step,
   action, expected, actual and a line diff.
4. **Negative controls:** each driver has a test that swaps in a deliberately faulty component
   (plan §7: publish before store, release the lock before removing the socket, publish every
   result) and asserts the replay fails at a named step; `conformance-replay` also runs it over
   the generated traces and the model's committed regression traces and fails unless it
   diverges on one of them (traces that never exercise the driver are a harness error). The
   committed traces are in the union so the requirement does not depend on the seed's batch: a
   control whose fault needs a rare interleaving would otherwise fail a gate by chance (IDX-09). The smoke model's control is a counter that skips 3, which
   fails at step 3.
5. A model change without the matching driver and behaviour change fails the gate.

### 6.3 Apalache verification lane

`just formal-verify [model]` runs Apalache (0.62.4, Quint 0.33.1's own pairing, pinned and
checksum-verified by mise) bounded verification of each model's `allInvariants` for its
registered `steps` (`init` and `step` as the initial and next actions), on Quint's JSON IR (its
stdout into a file, checked whole: to a pipe it is cut at 64 KiB) in a scratch
directory, then a Quint simulation of the same invariant (20000 samples of the model's
`sim_steps` steps on the TypeScript backend, its seed printed). Apalache's time grows steeply with
its bound, so the simulation's depth is the model's own number: the FORMAL-03 review's 13-step
counterexample lay beyond any affordable Apalache bound and within a 30-step simulation. A
model whose registry entry has a `progress` key (FORMAL-04: a liveness property Apalache cannot
check at a useful bound, reduced to an invariant of a dedicated step) then gets a third run: its
liveness simulation, which must hold, and the same run of its liveness control, which must report
a violation or the stage fails. A model with an `inductive` key (PROJ-02: a module of its file) gets four more runs of Apalache, one step
each, of `allInvariants` with whatever else the induction needs (`induced`): it holds where a run starts; from any state within that module's bounds in which it
holds, a step keeps it; and two that Apalache must refuse, that no such step exists and that a broken one keeps it. The invariant then holds for any
number of steps within those bounds. It runs weekly and by hand (`formal.yml`, one job per model), not in
`check`. On a violation the scratch directory is kept and named, and its counterexample
(`violation1.itf.json`) becomes a regression trace.

A model review checks three things beyond a green run: the simulation is deep (its `sim_steps`,
set apart from Apalache's `steps`); witness checks show that the rare states the invariants
guard are reached; and each invariant has a broken control that fails it. A shallow bound and a
weakened invariant hid two real design bugs in the views model.

### 6.4 Property-based state-machine tests

Required beside the models (ADR 0007, amended 2026-11-17). Each component with a conformance
driver (the view registry, IDX-09; the daemon host, lock and socket, IDX-12; the diagnostics
coordinator, LSP-04) also has a
[`proptest-state-machine`](https://crates.io/crates/proptest-state-machine) test: a reference state
machine in Rust generates command sequences, the real component executes them, postconditions and
invariants are checked after every command, and a failure shrinks to a minimal sequence. Other
components whose state outlives a call (the javac worker pool, the summary and library stores, the
frame decoder) get one too, in the task that builds them. The tests run in the ordinary test
stages (no Node or JVM), with case counts set in the test and the gate's fixed seed (§3 rule 2).
They do not replace the model or its driver: the model states the protocol over interleavings of
several actors; the state-machine test states the implementation's own bookkeeping with many more
steps.

---

## 7. Oracles

### 7.1 SCIP differential

`jfl-oracle` reads a SCIP index (produced by `scip-java`, an independent indexer) and the `--json`
answers of the built `jfl`, and reports, per construct: precision of `exact` (agrees with SCIP),
coverage (share of SCIP references `jfl` answers `exact`), and envelope recall (every SCIP
reference is in `exact ∪ possible` whenever `complete=true`; one in generated code is outside the
claim, ADR 0043). On the golden corpus it runs in the
gate (expected answers are committed); on the target repository it is owner-run (SEM-06) and only
aggregates are committed.

### 7.2 Completeness oracle

Generate or take a fixture project, choose a target declaration, insert one extra caller in a
random module (seeded), and assert the caller appears in `exact ∪ possible` or the answer says
`complete=false`. Run for every module of every multi-module fixture (IDX-11, PROJ-02, SEM-03).
A single counterexample is a HIGH defect.

### 7.3 Envelope-honesty mutation suite

Curated mutants of the resolver and the completeness computation (flip a scoping rule, drop an
import, treat an unindexed module as indexed, ignore a deadline): each must make a named test fail
with a wrong `exact` or a wrong `complete=true` caught (SEM-03). The suite runs in
`integration-tests`.

### 7.4 The change fuzzer

`crates/jfl-composition/tests/change_fuzzer/` (IDX-32) makes seeded bursts of one to four changes to a
small Java tree with linked worktrees in it, asks a real daemon for symbols or references at once after
each, and holds every answer to the view's rules read off the disk by an oracle that shares no code with
the product. In a second mode another thread makes, moves and deletes directories while it asks. Two
failures, told apart: `Wrong` (`complete=true` and not the truth, or a file of another worktree) and
`NeverRight` (no complete and right answer within 30 s). What the oracle models and leaves out is
in `oracle.rs`; no change is one ADR 0041 leaves uncovered. Fixed seeds, 60 bursts each, run in
`integration-tests`; `just fuzz-changes` runs more, and shrinks what fails by dropping changes. A seed
fixes the changes, not what they race with in the daemon: a replay may need several runs.

### 7.5 Open documents that a shell changes

The change fuzzer opens no document and speaks the daemon's protocol, so it cannot see what `jfl lsp` does to
a question. `crates/jfl-composition/tests/open_documents.rs` (LSP-15) runs seeded sessions of `jfl lsp` with a client that
behaves as Claude Code: it opens a file when it first asks about it, says its own edits, and never a shell's. The oracle
is the last writer's text. Where that is the disk's, definition, references and hover name what stands at the
position there; where it is the client's and the disk has another, the request is refused. Files of an
older time are moved into place, documents are opened and written before the first question, and the daemon is
killed (LSP-16). Every write gets another modification time. Fixed seeds run in `integration-tests`; `just fuzz-documents` runs more.

### 7.6 Random programs against javac

`crates/jfl-composition/tests/definitions/lent_programs.rs` (IDX-53) asks about uses and implementations that no name shows: a class
that hands an inherited method to another supertype. A seeded generator writes small programs whose clauses name each other's types in every
way Java has, with packages of the JDK's names, member types of every access and static members named as types; javac compiles them, and the reflection of the classes says which methods are lent and which implement which
(`tools/javac-bindings/LentMethods.java`). A `complete` answer that misses one is wrong. The gate reads a recording of
fixed seeds and needs no JDK; `just lent-programs` asks others, and `just lent-programs write` records again.

`crates/jfl-composition/tests/definitions/proof_programs.rs` (PREC-03, PREC-04) asks what is proved. Its programs give one name to types, member
types, fields and variables, in two packages and a library that the view does not have and that has a type of one of the two, one below another and
imported in every way or named within the package; javac's
attribution says what each name is bound to (`tools/javac-bindings/ProofSites.java`). An `exact` definition that is another
declaration, or of a name bound to a variable or outside the view, is wrong. Each import, member and use has a line of its own, and those javac
refuses are left out by line, so the generator need not know what compiles.
A program whose rest javac still refuses is left out whole: of the gate's first 1,000 seeds 171 programs remain, and about one in five of any others. The same programs are asked again with their files
laid out as the main and test sources of two modules, where that layout makes some likely (ADR 0049); these are held to javac as the proofs are. Programs of `proof_receivers.rs` (PREC-05) put members behind
variables, parameters and fields of few names, `new`, casts and `var` too, in scopes that begin after a use, end before it or lie beside it, over types that share the members' names, so a value taken for another has a wrong
declaration and not none; those of `proof_fields.rs` put them behind fields, declared where a type's name means another type than where they are used. Twelve more programs, of
`local_generator.rs` (IDX-73), nest every construct that declares a variable in the others, each variable with the name of a field: every use that
javac binds to a declaration must be among its references. `just proof-programs` asks others
and prints how many it kept.

`crates/jfl-composition/tests/definitions/broken.rs` (PREC-20) breaks one file of a program: a token lost, doubled, put in or
moved, a statement cut, a merge's markers. Whether that is still Java is what javac's parser says
(`tools/javac-bindings/SyntaxErrors.java`), never ours, which takes more. Where it is not, no answer about the other files may be `complete`, nor `exact` where the whole program's
is not. What is likely by the file's layout (PROJ-12) is held to the whole program too: how many such places it does not have is bounded (`MISLED`), for a break may take a member away. `compact.rs` beside it moves the braces of a file with nested types and without a package, and asks the breaks that leave a
compact source file, which no parser of a later Java refuses: there an answer that is `complete` has all that the whole program's has.
`just broken-programs` asks other breaks of both, and `write` records the gate's again.

### 7.7 Sessions as Claude Code has them

The levels above ask one session, or the daemon itself. `crates/jfl-cli/tests/claude_code/mod.rs` (LSP-20) runs the real `jfl lsp`, one
process per session, over one real daemon, with a client that does what Claude Code does; the module says which of it is observed
and which assumed. One test has two sessions and three worktrees with the same class on other lines, a subagent's among them, edited by shells
that tell nobody; every definition, hover, list and symbol is held to the disk of the worktree asked about, and hover's count to the list's length. The other
has five sessions over four worktrees that never stop asking, one of them started when the others are busy: each has every question answered,
and its whole worktree within 100 of its own answers. That is a count, never a time. The third (LSP-21) asks `workspace/symbol` as the first question in
worktrees that nobody asked about: the class, or "ask again", and "nothing" only from a worktree read whole.

---

## 8. Fuzzing

Fuzz targets (REL-03; earlier tasks add property tests on the same parsers): JSON-RPC framing and
LSP message decoding, `jfl-protocol` frame decoding, the tree-sitter summariser on arbitrary bytes
and on mutated corpus files, class-file parsing, JAR (zip) reading, Gradle model output parsing,
`git status -z` and `diff --name-only` parsing. Each target asserts no panic, bounded memory and
bounded time per input. Crashes become regression inputs under the target's corpus and a unit
test.

**Before the fuzz targets, property tests that know the right answer** (REL-03, step 1). A crash is the lesser harm: an
answer rests on what a class file, a JAR and a Gradle model say, so a changed one must be refused or read as it is.

- **Class files and JARs, against the JDK** (`crates/jfl-adapter-classfile/tests/compiled.rs`). `just class-files`
  compiles 133 classes with the pinned `javac` and asks the JDK's reflection what each is; `fuzz` changes them and asks the JDK of
  each that it still loads; `fuzz-jars` does so with small archives, asking what javac's and the JVM's readers find. `jdk-names.yml`
  runs all three every week, with other changes each time; `check` has no JDK. The gate changes class files that the test wrote itself and
  asks that no name is said that the file does not have. No class file and no JAR is committed: `secrets` refuses an archive.
- **The Gradle model** (`crates/jfl-adapter-gradle/tests/model/hostile.rs`): with values changed, it is refused, or written again as it was.
- `just fuzz-properties <crate>` runs a crate's property tests over many more cases.

---

## 9. Mutation testing

**In the diff** (`just force-conditions <range>`, FND-06): whoever reviews a commit of class A (sdlc §2) asks which of the
conditions on its lines no test needs. The tool reads the syntax tree and makes each `true`, then `false`:
the condition of an `if` and a `while`, a match guard, what a `.filter(…)` keeps, each operand of `&&` and `||`,
the right side of `|=` and `&=`, and the whole body of a function that returns `bool`. It works in a checkout of
its own and asks the tests of the crate that holds the condition. It ends with the survivors, and with the command
that puts those, by their numbers, to the other crates that the range changes and that rest on this one, which
takes longer; for a file whose tests are all in another crate that is asked at once (`beyond=1-67`). A path takes
only its files. A run that is not done after 12 minutes names the command that goes on, and fails.
It is no stage of `check` and no CI job: a survivor may only save work, and a list that fails a build is one that
people learn to silence. It tries conditions only, never a statement left out; it does not see inside a macro call;
and what compiles only on another system survives.
**In full** (`cargo-mutants`, REL-05), weekly and by hand over the same crates; survivors are triaged (equivalent,
or a missing test added). FND-06's card has what a trial of it on three commits found and missed. The curated
envelope mutants of §7.3 are separate and gate on every push.

---

## 10. Benchmarks and performance claims

Speed is the product's primary value (plan §1.1), so benchmarking starts with the workspace, not
at the end (ADR 0031, BENCH lane).

1. A latency, memory or throughput claim (in a doc, an ADR, a commit body or a report) names the
   benchmark or measurement, the machine (CPU, RAM, OS, disk), the input (corpus size and
   commit, fixture or target repository, aggregated) and the numbers.
2. **Corpus:** public Gradle Java repositories, small, medium and large, at fixed commits
   (`doc/bench-corpus.md`), fetched by `just bench-corpus` into a cache directory outside the
   repository, never committed.
3. **Harness** (`tools/jfl-bench`, BENCH-02): hyperfine for the CLI end to end, divan or
   criterion for in-process benches; JSON results with machine facts. **Metrics:** cold and warm
   index time, files per second, RSS, the marginal cost of each extra worktree (1, 3, 10), query
   p50 and p95 per operation, freshness lag after an edit, `initialize` against a warm daemon,
   reconcile after a checkout. **Arms:** `rg` as the floor, stock jdtls, kmp-lsp at a
   pinned commit (BENCH-03).
4. **Every product task** runs its suites on the corpus (small at least) and reports the metrics
   it changes in its report and commit body.
5. **Budgets** are plan §1.7's table. History is kept by github-action-benchmark in the
   `gh-pages` branch, one series per runner class. From M1 on, the `bench-gate` job of
   `bench.yml`, on one fixed runner class, fails a candidate when a tracked metric regresses
   by more than 10 % against that class's history: a regression must reproduce in a second run
   (§1), and only a metric whose measured run-to-run spread is well inside 10 % gates: the
   in-process suite's instruction counts and the daemon's memory, with wall time, the median of
   several sessions, reported beside them (BENCH-04; blocking since LSP-06). A local or sandbox `just bench`
   reports and never gates; `check` and `land.sh` do not run `bench-gate` (fnd §9). Each
   milestone gate checks the absolute targets on the recorded reference machine: the owner's Mac, idle
   (the owner, 2026-12-23), once the bench measures a cold cache and memory there (BENCH-08). A budget is
   changed only by the owner, never loosened to make a run pass.
   **The answers' usefulness is held beside it** (PREC-02): `just precision small` and `just precision lombok`, in `bench.yml`'s `precision`
   job, compare the answers with javac's bindings, the second with Lombok's processor on and without it, and fail on a figure worse than its pin. It takes no time
   measure and passes no deadline, so its figures are the same on every machine.
   A test that times something against a fixed bound runs in the `serial` nextest profile, after
   the others.

---

## 11. Agent evaluation

1. **Harness** (ADR 0029): [Harbor](https://github.com/harbor-framework/harbor) runs the tasks
   in Docker with its built-in Claude Code agent, one image per arm with a pre-warmed Gradle
   cache. `tools/jfl-eval` (EVAL-01) converts a task set (task id, starting commit, prompt, test
   command, known-good diff reference) into Harbor tasks, defines the arms, and reads the
   trajectories and transcripts to extract per run: success (the test command after the run),
   tool calls by kind, tokens, edits that broke compilation and whether pushed diagnostics caught
   them, the LSP operation histogram, and the reaction to empty references. A smoke task first
   proves language servers start under `claude -p`; otherwise a thin
   `claude -p --output-format stream-json` runner of our own (about 1 to 2 days) replaces Harbor
   with the same task format. `claude plugin eval` is used only for skill-trigger regressions
   (did the agent call `jfl refs` before changing a signature), once its LSP behaviour is known:
   it compares only "with plugin" against "no plugin", in a temporary HOME with a scaffold of at
   most 120 s and a run of at most 3600 s and 200 turns, and allows no custom-code graders.
   Harbor and Docker are dev-time only, on the owner's machine, never in the gate; a private
   target's images are built owner-side and its tasks stay outside this repository (ADR 0004).
   (ADR 0029 recorded this choice; the owner retired it into this section and plan §9.2 on
   2026-11-24.)
2. **Runs** are owner-run (Claude Code sessions cost money and need the target repository): 3
   runs per task per arm, on the target's tasks and on 10 to 20 Multi-SWE-bench Java (Gradle)
   instances as an external control (EVAL-12), so E0 is not fitted to one repository; being
   public, the control set is committed. The harness produces an aggregated report; if the
   target repository is private, only the report enters this repository (plan §9.1).
3. **Regression use:** a fixed task subset reruns at each milestone gate (IDX-15,
   SEM-07, REL-06), from E0's first run on (EVAL-04, after M1); at LSP-06 the field test stands in for it (the
   owner, 2026-12-23). Results are stored with the `jfl` version and the Claude Code version.

---

## 12. Lanes and budgets

| Lane | Runs | Where |
|:--|:--|:--|
| `check` | every stage of fnd §9 | every candidate, before `main` moves to it (CI jobs), before every commit (local) |
| `bench.yml` | the corpus benchmarks and real-corpus cases; the >10 % gate on one fixed runner class, reporting until LSP-06 | every candidate, by hand |
| `formal.yml` | Apalache and a simulation per model | weekly, by hand |
| `properties.yml` | the property tests and conformance at new seeds (§3 rule 2) | nightly, by hand |
| `fuzz.yml` | each target for a time budget | nightly, by hand |
| `mutation.yml` | `cargo-mutants` | weekly, by hand |
| `security.yml` | advisories, secret scan, workflow lint | weekly, by hand |
| owner-run | the agent evaluation, SCIP differential and diagnostics gate on the target repository, real Claude Code smoke tests | per milestone |

Budgets (suite durations, trace counts, fuzz seconds) start as measured values and ratchet; a
lane that outgrows its budget is split, never silently trimmed.

---

## 13. Evidence and reporting

Every run leaves: the command, tool versions (`mise ls --current`), seeds, verdicts per
stage, and for owner-run lanes the aggregated report with the `jfl` and Claude Code versions. A
task report (fnd §11.4) maps each acceptance item to the test or command that proves it. A claim
without evidence is written as planned or as a limitation.
