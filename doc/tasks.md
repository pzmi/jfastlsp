# jfastlsp: task breakdown

This file cuts the build of [`plan.md`](plan.md) (product and architecture),
[`foundation.md`](foundation.md) (engineering rules) and [`verification.md`](verification.md)
(test levels, oracles, formal models) into small tasks in dependency order. The three documents
own *what*; a citation "plan §5.2", "fnd §3" or "ver §4" points to a section of one of them. This
file owns *order* and *size*. Each task is one focused commit that a fresh agent can finish in one
session after reading only what the card names.

**Live gate:** `just check` (and `just quick` while iterating), with tools from
`mise install --locked`; mise and just come from `scripts/bootstrap-tools.sh` (fnd §8), which the
SessionStart hook runs in cloud sessions. The orchestrator lands commits with `scripts/land.sh`
([`sdlc.md`](sdlc.md) §2), and CI (`ci.yml`, [`required-checks.md`](required-checks.md)) runs
the same stages on every candidate, before `main` moves to it (ADR 0050).

**Review checkpoints (⛳):** after a ⛳ task lands green, the orchestrator runs `/review` plus an
adversarial second review over the range since the previous `checkpoint-*` tag, lands the fixes,
tags `checkpoint-<ID>` locally and reports to the owner with the open owner decisions.
Checkpoints: **FND-05** (gate, dependency law and CI; the owner confirms the Proposed defaults,
DEC-07), **FORMAL-05** (models and harness), **LSP-06** (M1, the LSP carrier, and the blocking
bench gate), **DEC-02** (the go/no-go memo and the speed targets, after the field test), **PROJ-05** (M3, libraries
and generated code, before M2), **IDX-15** (M2, the CLI carrier), **SEM-07** (M4),
**REL-06** (release preview).

## Overview

| ID | Title | Depends on | Model | Size | ⛳ | Parallel with |
|---|---|---|---|---|---|---|
| FND-01 | Workspace, toolchain, crate stubs, mise | — | standard | M |  | DEC-01 |
| FND-02 | `just` gate, nextest, cargo-deny, clippy authority lists, `nostd` stage | FND-01 | deep | M |  | DEC-01, BENCH-01 |
| FND-07 | Architecture test (`jfl-architecture`) and its negative fixtures | FND-02 | deep | M |  | EVAL-01, EVAL-11 |
| FND-03 | ADR tooling, `scripts/land.sh`, DCO check | FND-07 | standard | M |  | EVAL-01, BENCH-02, EVAL-11 |
| FND-04 | Security and supply chain: gitleaks, zizmor, pinact, actionlint, private names | FND-03 | standard | S |  | EVAL-11 |
| FND-05 | CI workflows and required checks | FND-04 | standard | M | ⛳ | EVAL-02, EVAL-06 |
| FND-08 | Checkpoint fixes: close the gate bypasses found at the FND-05 ⛳ | FND-05 | deep | L |  | FND-06, BENCH-03 |
| FND-09 | Close the gate gaps left after FND-08: tool configs, secrets in trees, mise before its check | FND-08 | deep | M |  | FND-06, BENCH-03 |
| FND-06 | Coverage, changed lines, mutation in the diff | FND-05 | standard | M |  | EVAL-03, EVAL-10, BENCH-03 |
| DEC-07 | (owner) Confirm the Proposed defaults | FND-05 | light | S |  | DEC-08 |
| DEC-08 | (owner) Shared skills plugin or repo-local skills | FND-05 | light | S |  | DEC-07 |
| BOOT-05 | Record the owner's decisions of 2026-11-24: retire seven ADRs, IDX-10's speed sign-off | IDX-10 | light | S |  | IDX-12 |
| BOOT-08 | Record the owner's waiver of 2026-12-22: M1 with the large tier's memory row over | IDX-29 | light | S |  | DEC-06 |
| FND-10 | Toolchain 1.99.1 | FND-08 | standard | S |  | XT-01 |
| FND-11 | Remove the private-names hashes and check | FND-04, XT-02 | standard | S |  | EVAL lane |
| FND-12 | Delete the jdtls proxy; keep stock jdtls as a bench arm | FND-11, BENCH-03 | standard | M |  | EVAL lane |
| FND-13 | Make CI green again on main | XT-02 | standard | M |  | FORMAL-05 |
| FND-14 | Keep the queue-full reason when hints fold into a pending rescan | FND-13 | standard | S |  | — |
| FND-15 | Accept a rescan in place of an awaited hint, never a silent miss | FND-14 | standard | M |  | — |
| FND-16 | Two daemon races from CI: a peer gone before its accept, an exit read before it happened | FND-15, IDX-12 | standard | M |  | — |
| FND-17 | A request through a link to its worktree (macOS's `$TMPDIR`) was refused, never answered | FND-16, LSP-02 | standard | M |  | IDX-09e |
| FND-18 | Two test races on main: a spawn doomed by a stopping daemon's lock, a publication read early | FND-17 | standard | M |  | IDX-09e |
| FND-19 | The endpoint contract hangs on macOS | IDX-12b | standard | M |  | — |
| FND-20 | The architecture tests refuse a tree they were not built from (IDX-53's review) | FND-08 | standard | S |  | any |
| FND-21 | A version of what is kept is a card's id, never a number (LSP-22's rebase) | IDX-08 | standard | S |  | any |
| FND-22 | The field-test kit beside a worktree that Git is still adding | EVAL-13 | standard | S |  | any |
| XT-01 | Scaffold `tools/xtask` and port the gate composition | FND-08, FND-09 | deep | M |  | FND-10, EVAL lane |
| XT-02 | Tool pins: `tools/versions.toml`, `cargo xtask doctor`, `install-tools` | XT-01 | standard | M |  | EVAL lane |
| XT-03 | Security and workflow stages into xtask | XT-02 | standard | M |  | EVAL lane |
| XT-04 | Clippy lists, ADR index and DCO into xtask | XT-03 | standard | S |  | EVAL lane |
| XT-05 | `cargo xtask land` replaces `scripts/land.sh` | XT-04 | deep | M |  | EVAL lane |
| XT-06 | The architecture checks move into `cargo xtask architecture` | XT-05 | deep | M |  | EVAL lane |
| XT-07 | Bench and fetch scripts into xtask | XT-06 | standard | S |  | EVAL lane |
| XT-08 | Remove just and mise | XT-07 | standard | M |  | EVAL lane |
| BENCH-01 | Benchmark corpus: pinned real repositories and the fetch script | FND-01 | standard | S |  | FND-02 |
| BENCH-02 | Bench harness: `jfl-bench`, hyperfine, divan, the `rg` floor | BENCH-01, FND-02 | standard | M |  | FND-03 |
| BENCH-03 | Comparison arms and the first baseline | BENCH-02, EVAL-11 | standard | M |  | FND-06 |
| BENCH-04 | Results history and the regression gate on one runner class | BENCH-03, FND-05 | standard | S |  | FORMAL-01 |
| BENCH-05 | Real-corpus golden cases | BENCH-04, EVAL-08 | deep | M |  | EVAL-10 |
| BENCH-06 | Lombok repository in the corpus and as a second evaluation target | BENCH-01 | standard | S |  | BENCH-05 |
| BENCH-07 | Creep fails against values recorded at each ⛳, first at M1's | BENCH-04, LSP-06 | standard | S |  | any |
| BENCH-08 | The rows of plan §1.7 on one machine, a Mac included | BENCH-04, LSP-06 | standard | M |  | any |
| BENCH-09 | `jfl-instructions` counts no walk made between two operations | BENCH-04 | standard | S |  | any |
| BENCH-10 | The field-test kit checks a class below a cached JAR's type | EVAL-13, PROJ-11 | standard | S |  | any |
| FORMAL-01 | Formal toolchain: Quint, Apalache, JDK pins, `MODELS`, formal stages | FND-05 | standard | M |  | EVAL-12, BENCH-04 |
| FORMAL-02 | Conformance harness: ITF drivers, committed-trace replay, negative controls | FORMAL-01 | deep | M |  | EVAL-07, EVAL-05 |
| FORMAL-03 | `views.qnt`: generations, freshness, completeness | FORMAL-02 | deep | M |  | IDX-01, IDX-04 |
| FORMAL-04 | `daemon.qnt`: single owner, spawn, reconnect, no ghost buffers | FORMAL-03 | deep | M |  | IDX-02 |
| FORMAL-05 | `diagnostics.qnt`: staleness | FORMAL-04 | deep | M | ⛳ | IDX-03 |
| DEC-01 | (owner) Choose the target Java repository | — | light | S |  | FND-01, FND-02 |
| EVAL-01 | Evaluation harness: Harbor adapter, arms, transcript metrics | FND-02 | standard | M |  | FND-07, FND-03 |
| EVAL-11 | jdtls behind our multiplexing proxy (`jfl-jdtls`; later removed by FND-12) | FND-02 | deep | M |  | FND-07, FND-03, FND-04 |
| EVAL-02 | E0 task set from the target repository's history | DEC-01, EVAL-01 | standard | M |  | FND-05 |
| EVAL-03 | E0 arms, Harbor images and runbook | EVAL-01, EVAL-11 | standard | M |  | FND-06 |
| EVAL-12 | E0 control set from Multi-SWE-bench Java | EVAL-01 | standard | S |  | FORMAL-01 |
| EVAL-13 | A one-command install and a field-test kit | LSP-05, XT-01 | standard | S |  | any |
| EVAL-04 | (owner) Run E0 and report (after M1) | EVAL-02, EVAL-03, EVAL-12, LSP-06 | standard | M |  | — |
| EVAL-05 | E1 in the harness: parse and summarise the corpus on the bench runner and the target | BENCH-04 | standard | S |  | FORMAL-02 |
| EVAL-06 | E4: stock jdtls at 1, 3 and 10 worktrees | FND-12, BENCH-02 | standard | M |  | FND-05, EVAL-08 |
| EVAL-07 | Golden resolution corpus and `java-fixtures` stage | FORMAL-01 | deep | L |  | FORMAL-02 |
| EVAL-08 | SCIP oracle (`jfl-oracle`) | EVAL-07 | deep | M |  | EVAL-06 |
| EVAL-09 | E2 resolver bake-off | EVAL-07, EVAL-08, EVAL-10, BENCH-05 | deep | L |  | DEC-03 |
| EVAL-10 | E3 `javac` worker spike: our own worker with a warm javac context | EVAL-01 | standard | M |  | FND-06, BENCH-05 |
| DEC-03 | Storage tier (from E1) | EVAL-05 | deep | S |  | DEC-04, DEC-05, DEC-06, EVAL-09 |
| DEC-04 | Resolver and the SCIP baseline (from E2) | EVAL-09 | deep | S |  | DEC-03, DEC-05, DEC-06 |
| DEC-05 | Semantic diagnostics in v1 (from E3) | EVAL-10 | deep | S |  | DEC-03, DEC-04, DEC-06 |
| DEC-06 | `referencesMode` default (decided 2026-12-21) and the build order after M1 (decided 2026-12-22); E0 confirms both | — | deep | S |  | DEC-03, DEC-04, DEC-05 |
| DEC-02 | Go/no-go memo of one page, after the field test; the speed targets | DEC-03, DEC-06, DEC-07, BENCH-03, BENCH-08, LSP-06 | deep | S | ⛳ | — |
| IDX-01 | Domain: paths, positions and encodings | — | standard | M |  | IDX-04, FORMAL-03 |
| IDX-02 | Domain: summaries, symbols, cache keys, the envelope | IDX-01 | deep | M |  | IDX-04, FORMAL-04 |
| IDX-03 | Protocol v1: messages, versions, frame decoder, goldens | IDX-02 | deep | M |  | IDX-05, IDX-06, FORMAL-05 |
| IDX-04 | `jfl-process`: argv-only child runner | — | deep | M |  | IDX-01, IDX-02, FORMAL-03 |
| IDX-05 | Git adapter: roots, identity, freshness stat, changed files | IDX-01, IDX-04 | standard | M |  | IDX-03, IDX-06 |
| IDX-06 | FS adapter: scanning, nested-worktree exclusion, watcher hints | IDX-01 | standard | M |  | IDX-03, IDX-05 |
| IDX-07 | Syntax adapter: tree-sitter summaries and the golden Java corpus | IDX-02 | deep | L |  | IDX-08 |
| IDX-08 | Summary store at the DEC-03 tier | IDX-02, DEC-03 | standard | M |  | IDX-07 |
| IDX-09 | View registry, generations and freshness (views driver) | IDX-05, IDX-06, IDX-07, IDX-08, FORMAL-03 | deep | L |  | LSP-01 |
| IDX-09d | Settle a view in slices: the daemon's loop never held for the whole view | IDX-09, IDX-12, LSP-02 | deep | L |  | LSP-04 |
| IDX-09e | A rescan with deferred files, in slices (blocks M1's bench gate) | IDX-09d | deep | M |  | LSP-03 |
| IDX-10 | Queries: `sym`, `def`, `hover` | IDX-09 | deep | L |  | LSP-01 |
| IDX-11 | Queries: `refs`, the `possible` superset, completeness | IDX-10 | deep | L |  | IDX-12 |
| IDX-12 | Daemon and IPC: lock, socket, spawn, reconnect (daemon driver) | IDX-03, IDX-09, FORMAL-04 | deep | L |  | IDX-11 |
| IDX-12b | Daemon and IPC follow-ups: a bounded wait for the spawn lock, the `endpoint` contract suite | IDX-12, FND-18, IDX-09e, LSP-02 | deep | M |  | LSP-03 |
| IDX-16 | Other JVM languages' sources make answers incomplete | IDX-11 | deep | M |  | FND-18 |
| IDX-17 | The language seam: a registry, an indexer per language, language-tagged summaries | IDX-16 | deep | L |  | — |
| IDX-18 | Name tables per edit and parsed trees for the queries; the cold index profiled (before M1's bench gate) | IDX-09e, IDX-10, IDX-17 | deep | L |  | LSP-03 |
| IDX-19 | Cold index to plan §1.7 (blocks M1's bench gate) | IDX-18 | deep | M |  | LSP-03 |
| IDX-33 | The cold index of the large tier within plan §1.7, with headroom (on the bench runner over or within by processor; the reference machine decides) | IDX-19 | deep | M |  | any |
| IDX-40 | Index while the first answer is still being made (measured, not taken) | IDX-33, LSP-10 | deep | M |  | any |
| IDX-45 | Register a view's inotify watches in batches | IDX-40, IDX-42 | deep | S |  | any |
| IDX-20 | A watched filesystem unmounted, or the FSEvents root changed, is a lost watch | DEP-07, IDX-09 | standard | S |  | IDX-21 |
| IDX-21 | Raise the daemon's soft `RLIMIT_NOFILE` on macOS (before M1) | DEP-07, IDX-12 | standard | S |  | IDX-20 |
| IDX-22 | A filesystem mounted inside a watched view is seen on Linux (before M1) | IDX-20 | deep | M |  | IDX-21 |
| IDX-23 | The summary vocabulary split: a neutral declaration and a per-language extension table (IDX-17's remains); opens the memory lane, right after M1 | IDX-17, IDX-24, LSP-06 | deep | L |  | PREC-01, IDX-25 |
| IDX-24 | The scope facts' home and the references query's reading of imports, out of Java's shape (IDX-17's remains) | IDX-17 | deep | M |  | IDX-25 |
| IDX-25 | Language-neutral tests of `admit`, `other_languages` and `definition_others` over a fake in `jfl-application` (IDX-17's remains) | IDX-17 | standard | M |  | IDX-23, IDX-24 |
| IDX-27 | The protocol's Java-shaped vocabulary made language-neutral: `SymbolKind`, `SymbolFilter`, `DiagnosticSource::Javac`, `Reason` wording (IDX-17's audit) | IDX-17 | standard | M |  | IDX-23, IDX-24, IDX-25 |
| IDX-28 | A watch's `try_next` off the daemon's runtime thread: `settle` and the mount-table read (IDX-22's review) | IDX-22 | standard | S |  | IDX-23, IDX-24, IDX-25, IDX-27 |
| IDX-29 | Summaries shared in memory between worktrees (over plan §1.7, LSP-06) | IDX-18 | deep | M |  | any |
| IDX-30 | A deleted worktree's view is closed and freed (blocks LSP-06; IDX-29's review) | IDX-29 | deep | M |  | any |
| IDX-31 | A stat audit for changes no event told of, started by a request (after M1) | LSP-10, LSP-06 | deep | S |  | any |
| IDX-44 | A hung mount stops only the requests on it, never the daemon or SIGTERM (after M1; IDX-30's second review) | IDX-30, LSP-06 | deep | M |  | any |
| IDX-32 | The change fuzzer as a seeded test of the daemon against the disk (blocks LSP-06) | LSP-10, IDX-39 | standard | M |  | any |
| IDX-39 | Nothing behind a symbolic link is in a view, however its path was found (blocks IDX-32, which found it) | LSP-10 | deep | S |  | any |
| IDX-41 | A `.gitignore` that is a symbolic link hides nothing Git shows (blocks LSP-06; IDX-39's review) | IDX-39 | deep | S |  | any |
| IDX-42 | A line of a `.gitignore` means what it means to Git: braces, `***`, odd classes (blocks LSP-06; IDX-41's review) | IDX-41 | deep | S |  | any |
| IDX-43 | Ignore rules compare names as `core.ignoreCase` says, macOS's default (blocks LSP-06; IDX-42's review) | IDX-42 | deep | S |  | any |
| IDX-46 | Names whose Unicode form differs between disk, index and ignore rules, on macOS (seen in the first field test) | IDX-43 | deep | S |  | any |
| IDX-65 | A request that spells its file otherwise than the disk is answered, on macOS (IDX-43, IDX-46) | IDX-46 | standard | S |  | any |
| IDX-47 | One take of a hint ends while directories keep appearing (after M1; IDX-45's review) | IDX-28, IDX-45, LSP-06 | deep | S |  | any |
| IDX-34 | `complete` in a repository that also has other JVM languages (straight after M1, before the CLI) | IDX-16, LSP-06 | deep | L |  | IDX-23, IDX-36 |
| IDX-49 | A directory in the place of a file of its name is read (IDX-34's review) | IDX-39, LSP-06 | deep | S |  | any |
| IDX-50 | A view with thousands of tracked files missing, or directories in their place (after M1; IDX-34's review) | IDX-34, IDX-49 | deep | S |  | any |
| IDX-51 | Many hits on one long line of non-ASCII text (after M1; IDX-34's review) | IDX-34 | standard | S |  | any |
| IDX-56 | Views are indexed while questions keep coming, the one asked about first (the first field test, 2026-12-23) | LSP-06 | deep | S |  | any |
| IDX-60 | Files another process only reads send the watch no event (BENCH-09) | DEP-07 | standard | S |  | any |
| IDX-63 | What ignore files hide does not depend on which thread reads them (IDX-41; a race in its test) | IDX-41 | deep | S |  | any |
| IDX-52 | Generated code is said beside the answer, and withholds `complete` only where it may use the target (ADR 0043) | IDX-34, LSP-06 | deep | M |  | any |
| IDX-53 | A method a type below lends to another supertype (IDX-52's review) | IDX-11, LSP-03 | deep | M |  | any |
| IDX-55 | The same, lent by a class of another JVM language: every file that names the type counts (IDX-53) | IDX-34, IDX-53 | deep | S |  | any |
| IDX-58 | **A wrong `complete`, before any new feature:** a view that itself declares a type Lombok's code names (IDX-52) | IDX-52 | deep | S |  | any |
| IDX-66 | **A wrong `complete`:** Groovy's library puts an interface on an object by a name jfl does not know, or from a Java file (IDX-62's plan) | IDX-55 | deep | S |  | any |
| IDX-62 | One word in a Groovy comment costs a whole codebase its methods (IDX-55, measured for IDX-52) | IDX-52, LSP-06, IDX-66 | deep | M |  | any |
| IDX-67 | Fields beside large's Groovy files: words in strings, and `extensions` (IDX-62) | IDX-62 | deep | M |  | any |
| IDX-61 | A narrower guard for `javax.inject` and for benchmarks (IDX-52) | IDX-52 | deep | S |  | any |
| IDX-54 | A narrower rule for it: only a file that may extend the type counts (IDX-55) | IDX-55 | deep | M |  | any |
| IDX-68 | **A wrong `exact`, before any new feature:** a `lombok.config` makes fields private in files that never name Lombok (PROJ-06's plan) | IDX-58 | deep | M |  | any |
| IDX-64 | A type of the view's own that a `lombok.config` names (IDX-58) | IDX-58 | deep | S |  | any |
| IDX-69 | A null annotation that a `lombok.config` names by an inherited or a nested type (IDX-64's review) | IDX-64 | deep | S |  | any |
| IDX-70 | Places for a `lombok.config` take half of what a pin may stat, in views without Lombok too (IDX-68's review) | IDX-68 | deep | S |  | any |
| IDX-71 | A look above the root may ask an automounter for a mount, and wait (IDX-68's review) | IDX-68 | deep | S |  | any |
| IDX-72 | A generation's first query looks at each file's names once (`name_tables` stands 7.8 % over its baseline) | IDX-68 | deep | M |  | any |
| IDX-73 | A field's use beside a variable of its name was in no answer, and the answer said `complete` | IDX-07 | deep | S |  | any that leaves `extract.rs` alone |
| IDX-74 | `X.Y::new` was in no constructor's references, and the answer said `complete` | IDX-73 | deep | S |  | any that leaves `extract.rs` alone |
| IDX-75 | The last operand of a `case` label before a lambda was in no answer, and the answer said `complete` | IDX-73 | deep | S |  | any that leaves `extract.rs` alone |
| IDX-76 | A logger's accessor implemented a method in no answer, and the answer said `complete` | IDX-68 | deep | S |  | PROJ-06 |
| IDX-77 | Five readings of the text go on to its end for each place | PREC-05 | standard | S |  | any that leaves `scan.rs` alone |
| IDX-78 | The files a name was found in are still read first after the view is listed again | LSP-21 | standard | S |  | any that leaves `view_service.rs` alone |
| IDX-79 | The slices' test in a view that is not watched | IDX-09 | standard | S |  | any |
| IDX-80 | A watch refused because an instance or a descriptor ran out says that a limit was reached | IDX-78 | standard | XS |  | any that leaves `jfl-adapter-fs` alone |
| IDX-81 | An annotation's element had no implementations, and the answer said `complete` | PROJ-06 | standard | XS |  | any that leaves `implementations.rs` alone |
| IDX-82 | Lombok called an annotation's element in no answer, and the answer said `complete` | IDX-81 | standard | XS |  | any that leaves `generators.rs` alone |
| IDX-57 | Implementations past the deadline in a file of many types (after M1; IDX-53) | IDX-53 | deep | S |  | any |
| IDX-48 | Narrower rules for AspectJ files and for constructors beside Groovy (after M1; IDX-34's plan) | IDX-34 | deep | M |  | any |
| IDX-36 | Compact summaries in memory, one block each (the memory lane, with IDX-23) | IDX-23 | deep | M |  | lane PREC, IDX-13 |
| IDX-37 | Flat name tables (the memory lane) | IDX-36 | deep | M |  | lane PREC, IDX-13, IDX-14 |
| IDX-38 | The large tier's memory measured again; reference sites on disk only if still over (the memory lane) | IDX-37 | deep | L |  | lane PREC, IDX-13, IDX-14 |
| LSP-01 | LSP adapter on `lsp-server` and the LSP conformance harness | IDX-03 | deep | L |  | IDX-09, IDX-10 |
| LSP-02 | `jfl lsp`: lifecycle, encodings, document sync, deadlines | LSP-01, IDX-12 | deep | L |  | IDX-11 |
| LSP-03 | Navigation methods (`referencesMode` default `superset`, DEC-06) | LSP-02, IDX-11 | standard | L |  | LSP-04 |
| LSP-04 | Syntax diagnostics and the coordinator (diagnostics driver) | LSP-02, FORMAL-05 | deep | L |  | LSP-03, LSP-05 |
| LSP-05 | LSP plugin and `.lsp.json` | LSP-03 | standard | M |  | LSP-04 |
| LSP-07 | `references` list sizes: a limit, `possible` by proximity, the client's handling | LSP-03 | standard | M |  | LSP-04, LSP-05 |
| LSP-08 | `textDocument/implementation`: a limit for long lists | LSP-07, DEC-06's first half | standard | S |  | any |
| LSP-09 | Say it over LSP when a `references` or `implementation` list missed sites | LSP-07 | standard | S |  | any |
| LSP-10 | `workspace/symbol` without a rescan of the worktree on every request (over plan §1.7, LSP-06) | LSP-03 | deep | S |  | any |
| LSP-11 | Say in hover why the reference counts are incomplete (blocks LSP-06; EVAL-13) | LSP-03 | standard | S |  | any |
| LSP-12 | Answer for a declaration inside a body, now a null hover and null references (after M1) | LSP-11, LSP-06 | standard | M |  | any |
| LSP-13 | Hover never says `complete` while the client holds unsaved text (after M1; LSP-06's review) | LSP-06 | deep | S |  | any |
| LSP-14 | An import is counted once in hover (after M1; LSP-06's review) | LSP-06 | standard | S |  | any |
| LSP-15 | A position is asked of the text that answers it (the first field test, 2026-12-23) | LSP-06 | deep | S |  | any |
| LSP-16 | An open document is dated when the client says it (the first field test, 2026-12-23) | LSP-15 | deep | S |  | any |
| LSP-17 | `workspace/symbol` searches the worktree last asked about (the first field test, 2026-12-23) | LSP-06 | standard | S |  | any |
| LSP-18 | Keep the proofs made for a generation, so a very common name's list settles (LSP-09's review) | LSP-09 | deep | M |  | any |
| LSP-19 | What a client sees of every reason an answer may be short (the first field test, 2026-12-23) | LSP-09, LSP-17 | standard | S |  | any |
| LSP-20 | Replay sessions as Claude Code has them, many and busy among them (the first field test, 2026-12-23) | LSP-14, LSP-16, LSP-17, IDX-56 | standard | S |  | any |
| LSP-21 | Say when symbols, an outline or implementations are not whole (LSP-19's table) | LSP-19 | deep | M |  | any |
| LSP-22 | Refuse an empty list of implementations that another language's file contradicts (LSP-21's audit) | LSP-21 | standard | S |  | any |
| LSP-06 | M1 gate suite and the blocking bench gate | BENCH-04, LSP-03, LSP-04, LSP-05, LSP-07, LSP-11, IDX-19, IDX-21, IDX-22, IDX-30, IDX-32, IDX-41, IDX-42, IDX-43 | deep | M | ⛳ | — |
| PREC-01 | A likely definition over LSP (ADR 0045) | LSP-06 | deep | S |  | PREC-02, IDX-23 |
| PREC-02 | The shares, measured against javac by one recipe | LSP-06 | standard | M |  | PREC-01 |
| PREC-03 | Prove `Type.member`, single static imports and the import's own name | PREC-02 | deep | M |  | IDX-36 |
| PREC-04 | Prove types of the same package | PREC-03 | deep | M |  | IDX-36 |
| PREC-10 | A build script's file, or one with an escape, no longer speaks for every type | PREC-04 | deep | S |  | PREC-11 |
| PREC-12 | The class beside its constructor where another may have been added | PREC-10 | standard | XS |  | PREC-11 |
| PREC-11 | Prove the type before a dot, `this.x` beside a variable `x`, and through an interface reached twice | PREC-04 | deep | M |  | PREC-10 |
| PREC-05 | Prove members behind a receiver whose type is written | PREC-04, PREC-11 | deep | M |  | IDX-37 |
| PREC-14 | A name's facts from a parse of its member, not of its file | PREC-05's second landing | deep | S |  | — |
| PREC-13 | A value's type is known and its member is not: the type's own are likely | PREC-05, PREC-01 | deep | S |  | IDX-37 |
| PREC-15 | A call of the method that another overrides by its erasure was proved to be of the other | PREC-04 | deep | S |  | any that leaves `resolve.rs` alone |
| PREC-16 | A method over a generic parent's is proved by the arguments of the `extends` clause | PREC-15 | deep | M |  | any that leaves `resolve.rs` alone |
| PREC-17 | A method that overrides one of a generic type with the same parameters is proved | PREC-15 | deep | M |  | any that leaves `resolve.rs` alone |
| PREC-18 | A likely definition that the call does not fit is withheld where an unread type is above | PREC-01 | deep | S |  | any that leaves `resolve.rs` alone |
| PREC-19 | `just precision` counts the answers it cannot judge, and gives javac large's libraries | PREC-18 | standard | S |  | any |
| PREC-20 | Nothing is proved from what a file with a syntax error may lack | PREC-15 | deep | M |  | — |
| PREC-21 | No `exact` rests on the standard source layout alone (ADR 0049) | PREC-20 | deep | M |  | — |
| PREC-22 | Nothing is proved where a tool other than Lombok changes written classes (right after PREC-21) | PREC-21 | deep | S |  | — |
| PREC-26 | An import is likely where a cached JAR or a `resources` directory speaks against it, and `Enum`'s and `Record`'s members (after PREC-22, before PREC-23) | PREC-21, PROJ-11 | deep | M |  | — |
| PREC-23 | An import into another build of the same worktree is refused (after PREC-26) | PREC-21 | deep | S |  | — |
| PREC-24 | The mark of a broken file is javac's parser's, also where it costs nothing | PREC-20 | standard | S |  | any |
| PREC-25 | `status` names the files with a syntax error | PREC-20 | standard | S |  | any |
| PREC-27 | A static import's name with more than five overloads leads somewhere | PREC-19 | standard | S |  | any that does not touch `likely_definition` |
| PREC-06 | Prove inside lambdas, `switch` and initializers | PREC-05 | deep | S |  | the memory lane |
| PREC-07 | Uses proved to be another declaration's come last | PREC-03 | deep | S |  | the memory lane |
| PREC-08 | Implementations that extend another type of the name come last; the lane's last measurement | PREC-04, PREC-07 | deep | S |  | the memory lane |
| PROJ-06 | Members Lombok adds, worked out from its annotations, in two steps (first of M3) | IDX-58, PREC-03 | deep | L |  | PROJ-03, PROJ-04 |
| PROJ-10 | Lombok's `@Value`, `@FieldDefaults`, `@With` and builders worked out (right after PROJ-06's third slice) | PROJ-06 | deep | M |  | PROJ-03, PROJ-04 |
| PROJ-12 | What Lombok adds, and proofs, in the intact parts of a file with a syntax error (after PROJ-08) | PROJ-10 | deep | M |  | PROJ-03, PROJ-04 |
| PROJ-03 | Class-file, JAR and `lib/modules` reader on cafebabe and ristretto_jimage (after PROJ-11, which brings its reader of JARs) | FND-10 | deep | L |  | PROJ-04, PROJ-06, PROJ-07 |
| PROJ-11 | A likely definition is withheld where a cached JAR has the name | PREC-18 | deep | M |  | PROJ-01 |
| PROJ-04 | The table of the JDK's names, made by a tool and shipped with `jfl` | — (decided by the owner, 2026-12-29) | standard | M |  | PROJ-03, PROJ-06 |
| PROJ-07 | A proof goes on through a supertype of the JDK, where the Gradle model shows which JDK it is | PROJ-04, PROJ-08, PREC-20 | deep | M |  | PROJ-02, PROJ-09 |
| PROJ-01 | The Gradle model, from an init script that the user runs, then `jfl`, in two slices | — (after PROJ-11 by the lane's order) | deep | L |  | any |
| PROJ-13 | The models' upkeep: those of deleted worktrees go, a look has an end, its memory a bound | PROJ-01's S1 | standard | S |  | any |
| PROJ-02 | Modules, visibility and `EnvironmentKey` in the envelope, in two steps (the first right after PREC-23) | PROJ-01 | deep | M |  | PROJ-08 |
| PROJ-08 | A proof goes on through a supertype in a third-party JAR | PROJ-01's S1, PROJ-03 | deep | M |  | PROJ-02, PROJ-09 |
| PROJ-09 | Generated sources found on disk, possibly stale, never a proof | IDX-52, PREC-01 | deep | M |  | PROJ-08 |
| PROJ-05 | Library types in hover and definition; M3 gate | PROJ-02, PROJ-03, PROJ-06, PROJ-07, PROJ-08, PROJ-09 | standard | M | ⛳ | — |
| IDX-13 | `jfl` CLI: subcommands, output, `--json`, exit codes, `jfl impls`, in two steps | LSP-06, IDX-34, PREC-08, PROJ-05 | standard | L |  | IDX-23, IDX-36, IDX-37, IDX-38 |
| IDX-14 | CLI plugin, skill, `AGENTS.md` and cloud setup | IDX-13 | standard | M |  | — |
| IDX-15 | M2 gate: the CLI carrier | IDX-14 | standard | M | ⛳ | — |
| IDX-35 | Incoming calls: `prepareCallHierarchy`, `incomingCalls` and `jfl calls --incoming` | IDX-15 | standard | M |  | PREC-09 |
| PREC-09 | Overrides and overloads told apart in references (after the CLI, ADR 0047) | PREC-06, PREC-07, IDX-15 | deep | M |  | any |
| DEP-01 | Switch cafebabe from the git pin to the first release with the 2026-11-13 hostile-input fix | PROJ-03 and a cafebabe release with the fix | light | S |  | any |
| DEP-02 | Bump similar to 3.2.1 (Dependabot pzmi/jfastlsp#1, re-made as a task commit) | FORMAL-02 | light | S |  | any |
| DEP-03 | Take the rest of Dependabot's cargo group, raise floors (pzmi/jfastlsp#6, re-made as a task commit) | DEP-02, commit 5c9478e | light | S |  | any |
| DEP-04 | Bump mise-action, codeql-action and scorecard-action (Dependabot pzmi/jfastlsp#2, re-made as a task commit) | FND-05 | light | S |  | any |
| DEP-05 | Take the rest of Dependabot's cargo group #7: tree-sitter, tokio, similar (re-made as a task commit) | DEP-03 | light | S |  | any |
| DEP-06 | Bump mise-action and codeql-action (Dependabot pzmi/jfastlsp#9, re-made as a task commit) | DEP-04 | light | S |  | any |
| DEP-07 | Take notify 9.0.0, a major version, for the fs adapter's watcher (Dependabot pzmi/jfastlsp#4, re-made as a task commit) | DEP-03, IDX-09 | standard | M |  | any |
| DEP-08 | Bump codeql-action to 4.39.7, a security release (Dependabot pzmi/jfastlsp#10, re-made as a task commit) | DEP-06 | light | S |  | any |
| DEP-09 | Take rustix, notify, memchr, libc, tokio and mise-action (Dependabot pzmi/jfastlsp#11 and #12, re-made as a task commit) | DEP-05, DEP-06, DEP-07 | light | S |  | any |
| SEM-09 | Spike: more `exact` in references from the source-only resolver (not needed: lane PREC builds it, ADR 0044) | — | deep | S |  | — |
| SEM-01 | Resolver core per DEC-04 | PROJ-05, DEC-04 | deep | L |  | SEM-04 |
| SEM-02 | Resolver: inferred receivers and generated members | SEM-01 | deep | L |  | SEM-05 |
| SEM-03 | Exact answers in the envelope; envelope-honesty mutants | SEM-02 | deep | M |  | SEM-05 |
| SEM-04 | `javac` worker (our own, scip-java plugin) and pool | PROJ-02, DEC-05 | deep | L |  | SEM-01 |
| SEM-05 | Semantic diagnostics, processors and `jfl diag` | SEM-04, LSP-04 | deep | L |  | SEM-02, SEM-03, SEM-08 |
| SEM-06 | SCIP differential gates | SEM-03, EVAL-08 | deep | M |  | — |
| SEM-08 | SCIP baseline import (M6 folded in) | SEM-06 | deep | M |  | SEM-05 |
| SEM-07 | M4 gate | SEM-05, SEM-06, SEM-08, BENCH-05 | standard | M | ⛳ | — |
| REL-01 | Outgoing calls: `outgoingCalls` and `jfl calls --outgoing` | IDX-35, SEM-03 | standard | M |  | SEM-05, REL-03 |
| REL-02 | Resource limits and watcher recovery | SEM-07 | deep | L |  | REL-03 |
| REL-03 | Fuzz lane | SEM-07 | standard | M |  | REL-01, REL-02 |
| REL-04 | Crash and restart soak | REL-02 | deep | M |  | REL-05 |
| REL-05 | Full mutation lane and budget ratchet | REL-02 | standard | M |  | REL-04 |
| REL-06 | Release workflow and release preview | REL-01, REL-03, REL-04, REL-05 | standard | M | ⛳ | — |

## Tasks

### Lane FND: foundation

Seven small tasks assemble the foundation from maintained tools (ADR 0030): mise pins, a `just`
gate, the compiler, clippy and cargo-deny for the dependency law (FND-02), one architecture test
(FND-07), adrs and a land script, the security scanners, CI, coverage and mutation in the diff. The FND checkpoint (FND-05)
puts the Proposed defaults and the skills question to the owner (DEC-07, DEC-08, both decided on
2026-11-17); FND-08 lands the checkpoint reviews' fixes and FND-09 the gaps its re-verification
found; FND-10 moves the toolchain to 1.99.1. Lane XT then ports mayfly's `xtask` over this
foundation piece by piece (ADR 0035).

#### FND-01: Workspace, toolchain, crate stubs, mise
- **Depends on:** none. **Model:** standard. **Size:** M. **Parallel with:** DEC-01.
- **Cites:** plan §6.1, §6.3, §6.5, §1.6, §16; fnd §2.1, §2.3, §2.4, §4.1, §4.2, §8; ADR 0006, ADR 0010, ADR 0030, ADR 0033.
- Create the Cargo workspace with every production, test-only and tool-only crate of plan §6.1 as
  a stub: `Cargo.toml` (explicit `members`, `exclude = ["spikes"]` so the archived E1 spike stays
  outside, resolver 3, `[workspace.package]` with `version = "0.1.0"`, `edition = "2024"`,
  `rust-version = "1.97"`, `license = "MIT"` (ADR 0033; FND-01 wrote ADR 0005's dual licence),
  repository, readme;
  `[workspace.lints]` exactly as fnd §4.2), each crate's `Cargo.toml` (`publish = false`,
  `[lints] workspace = true`, only the path dependencies plan §6.3 allows) and `src/lib.rs` with
  a `//!` naming its single responsibility and role; the pure crates `#![no_std]` with
  `extern crate alloc`; `jfl-cli` with `[[bin]] name = "jfl"` whose `main` prints the version;
  `tools/jfl-architecture` as an empty test crate; `tools/jfl-oracle`, `tools/jfl-eval`,
  `tools/jfl-jdtls` and `tools/jfl-bench` as binaries printing usage. `rust-toolchain.toml`
  (1.97.0, `rustfmt`, `clippy`, `llvm-tools-preview`, `targets = ["x86_64-unknown-none"]` for the
  `nostd` stage, fnd §2.3); `mise.toml` and `mise.lock` pinning `just` (at the version
  `scripts/bootstrap-tools.sh` pins) and `cargo-nextest` at their current releases (checked,
  never invented; prebuilt backends, fnd §8), every lock entry with a checksum or a recorded
  reason; a first `justfile` with `doctor`, which also fails when `just --version` differs from
  the pin; `deny.toml` skeleton per fnd §7.4 with `[graph] targets`; `architecture.toml` with
  `schema = 1` and the `[workspace]`, `[roles]`, `[grants]` (every crate's row of fnd §2.4,
  production and tool and test crates alike) and `[dependencies.normal]` tables of fnd §3.1 and
  plan §6.3 filled, empty `[external.*]` and `[exceptions]`; `.editorconfig`, `.gitattributes`
  (`* text=auto eol=lf`); `Cargo.lock`. No third-party dependency.
- **Reuse considered:** mise for every non-Rust tool (replaces `tools/versions.toml`, `doctor` and
  `install-tools`), bootstrapped by `scripts/bootstrap-tools.sh` (BOOT-02); `#![no_std]` plus a
  no-std target build instead of a purity checker; `cargo-run-bin` rejected (Rust tools only).
- **Accept:**
  - [x] the fallback gate is green; `cargo build --locked --workspace` succeeds
  - [x] `cargo metadata --format-version 1 --no-deps` lists exactly the crates of plan §6.1 (minus `jfl-fuzz` and `jfl-resolve`), and nothing under `spikes/`
  - [x] `grep -L 'publish = false' crates/*/Cargo.toml tools/*/Cargo.toml` prints nothing; every member has `[lints] workspace = true`
  - [x] `target/debug/jfl --version` prints `jfl 0.1.0`; `rustc --version` inside the repository reports 1.97.0
  - [x] `bash scripts/bootstrap-tools.sh` succeeds in the sandbox, then `mise install --locked` succeeds from an empty mise data directory and `just doctor` exits 0
  - [x] each pure crate's `lib.rs` starts with `#![no_std]` (a grep in the commit body; FND-07 makes it a rule) and `cargo build --locked -p jfl-domain -p jfl-protocol --target x86_64-unknown-none` succeeds
- **Impact:** dependency graph (initial).

#### FND-02: `just` gate, nextest, cargo-deny, clippy authority lists, `nostd` stage
- **Depends on:** FND-01. **Model:** deep. **Size:** M. **Parallel with:** DEC-01, BENCH-01.
- **Cites:** plan §6.3, §6.5; fnd §2.3, §2.4, §2.5, §3.3, §3.6, §9; ver §2, §3; ADR 0010, ADR 0018, ADR 0030.
- The gate and the tool-enforced half of the dependency law (fnd §3). `justfile`: `_preflight`
  (fnd §3.6), one recipe per stage (`fmt-check`, `clippy`, `nostd`, `deny`, `unit-tests`,
  `integration-tests`, `doctests`; `architecture` arrives with FND-07), `quick`, `check` and
  `check-only <stage>…`. `.config/nextest.toml` (`default`, `ci` with JUnit and no fail-fast,
  `serial`; `retries = 0`; slow-timeout 30 s × 4; a `daemon-or-jvm` test group bounded to 2);
  `jfl-testkit::poll` (`wait_until(deadline, reason, condition)`). `cargo-deny` pinned by mise;
  `deny.toml` with advisories, the licence allowlist of plan §16.2, crates.io only, and `bans`
  (wrappers for the adapter-only crates of fnd §2.5, features, the build-script allowlist). The
  root `clippy.toml` canonical list grouped by grant and every crate's own list per fnd §2.4's
  table; `disallowed_*` denied in `[workspace.lints.clippy]`. The negative cases of this card's
  rules as small fixture crates under `tools/jfl-architecture/fixtures/` driven by one test file
  there (FND-07 builds the rest of that crate around them).
- **Reuse considered:** `cargo-deny` bans with `wrappers`, clippy `disallowed-*`, `#![no_std]`
  with a no-std target build, and nextest profiles replace mayfly's checker; `cargo-bylaw` and
  `cargo-pup` (0.1, too young) and `dylint` (only for a rule clippy cannot express) were weighed;
  `cargo-make` is stale.
- **Accept:**
  - [x] `just quick` and `just check` exit 0 on the tree; `just check-only nope` exits non-zero naming the valid recipes
  - [x] a path crate wrapped to the wrong parent fails `cargo deny check bans` (confirms `wrappers` on workspace crates)
  - [x] `std::process::Command` in a crate without the `process` grant, and `std::thread::sleep` in a test outside `poll`, each fail clippy; `poll` times out with its reason in the message
  - [x] a pure fixture crate with a path dependency on a std crate builds on the host and fails the `nostd` stage
  - [x] `_preflight` refuses `RUSTC_WRAPPER` (a test that sets it on the child process, not an inline variable in a script)
  - [x] `tasks.md`'s live gate line still holds: the fallback until this commit, `just check` from it
- **Impact:** none (tooling); the tool-enforced dependency law and authority now in force.

#### FND-07: Architecture test (`jfl-architecture`) and its negative fixtures
- **Depends on:** FND-02. **Model:** deep. **Size:** M. **Parallel with:** EVAL-01, EVAL-11.
- **Cites:** plan §6.3, §6.5; fnd §2.1, §2.2, §2.3, §2.4, §2.5, §3.1, §3.2, §3.3, §3.4; ADR 0010, ADR 0030.
- `tools/jfl-architecture`: the graph checks, the clippy-list sync against `[grants]` and the
  source scan of fnd §3.2, as table-driven cases over synthetic `cargo metadata` JSON plus the
  negative fixture workspaces of fnd §3.4, `pure-uses-std` among them; the `architecture` stage
  joins `quick` and `check`; a meta-test fails when a rule of fnd §3.3 has no negative case.
- **Reuse considered:** `cargo_metadata` and `toml` with `deny_unknown_fields`; the ported
  `syn` checker rejected (ADR 0030).
- **Accept:**
  - [x] each rule fnd §3.3 assigns to FND-07 fails its negative case with its id and path; a rule without a negative case fails the meta-test
  - [x] `pure-uses-std` (a `#![no_std]` crate naming `std::fs`) is built by a test and fails to compile
  - [x] a crate's `clippy.toml` that drops a lint its grants do not cover fails `ARCH-clippy-lists`
  - [x] `just quick` runs the stage; the tree is green
- **Impact:** none (tooling); the dependency law now enforced.

#### FND-03: ADR tooling, `scripts/land.sh`, DCO check
- **Depends on:** FND-07. **Model:** standard. **Size:** M. **Parallel with:** EVAL-01, BENCH-02, EVAL-11.
- **Cites:** fnd §7.4, §9, §10.2, §10.3; ADR 0001, ADR 0002, ADR 0030.
- `adrs` pinned by mise and configured for the Nygard format with `doc/adr/template.md`;
  `just adr-index` checks the index rows against the files (`adrs generate toc` compared with the
  table, or a check of about 50 lines if `adrs` does not model our status annotations; the commit
  says which) and joins `check` as the `docs` stage. `scripts/land.sh` (about 150 lines,
  shellcheck-clean): refuse a dirty checkout, fetch, create a temporary worktree at
  `origin/main`, cherry-pick each commit, resolve only `Cargo.lock` (`cargo update -w`) and the
  ADR index, run `just check` on the merged tree (once FND-04 lands `private-names`, with the
  hash file required, fnd §7.4), push, retry once after a fetch on a non-fast-forward,
  `--no-push` for a dry run. `scripts/dco-check.sh`: every
  commit in a range carries a `Signed-off-by` matching its author. Tests in `jfl-architecture`
  drive both scripts against scratch repositories in tempdirs.
- **Reuse considered:** `adrs` (Nygard or MADR 4, index, lint) replaces about 1,090 lines;
  `adr-tools` is unmaintained, `log4brains` a Node site generator. `land`: a merge queue needs an
  organisation-owned repository and a PR flow is not ADR 0002's choice. DCO: the DCO app
  (cncf/dco2) or an inline step; `committed` for message shape where its options fit.
- **Accept:**
  - [x] `just adr-index` is clean over ADRs 0001–0031 as committed (fix the index or the check, never the records' decisions)
  - [x] `adrs new "Test"` in a scratch copy creates the next record from the template and the index check passes after the row is added
  - [x] `land.sh --no-push` on a scratch repository lands a clean commit, refuses a dirty checkout, aborts on a non-lockfile conflict naming the files, and moves nothing when `just check` fails
  - [x] `dco-check.sh` fails on a commit without a matching sign-off; the `docs` stage fails when an index row and a file disagree
- **Impact:** none (tooling).

#### FND-04: Security and supply chain: gitleaks, zizmor, pinact, actionlint, private names
- **Depends on:** FND-03. **Model:** standard. **Size:** S. **Parallel with:** EVAL-11.
- **Cites:** fnd §7.3, §7.4, §8; ADR 0004, ADR 0005, ADR 0030.
- gitleaks, actionlint, shellcheck, zizmor and pinact pinned by mise at their current releases.
  Recipes: `secrets` (gitleaks over the full history; `.gitleaks.toml` with `useDefault` and no
  allowlist), `workflows` (actionlint with shellcheck; zizmor offline audits with an
  `unpinned-uses` hash-pin policy; `pinact run --check --verify-comment`), `private-names`
  (`scripts/private-names-check.sh`: the hashed check of fnd §7.4 over the diff since
  `git merge-base HEAD origin/main`, the working tree and the commit messages in that range,
  against `.private-names.sha256` and `scripts/private-name-add.sh`, both committed in BOOT-02;
  `SECURITY.md` says how the owner adds a name, without naming any). `deny` completed with
  advisories (yanked denied). Fixtures: an unpinned action, a tag-pinned action, a fake secret
  built at run time, a test hash file with its own salt and a planted name.
- **Reuse considered:** zizmor, pinact and actionlint replace mayfly's `action_pins.rs` (about
  860 lines); the gitleaks binary rather than `gitleaks-action` (a licence key for organisation
  accounts); trufflehog (AGPL), `cargo-audit` (redundant with cargo-deny) and `cargo-vet` (heavy
  for one maintainer; optional later) were weighed.
- **Later removed (FND-11, 2026-11-17, the owner's order):** the `private-names` stage, the hash
  file and its scripts; the card stays as the record of what was built.
- **Accept:**
  - [x] the stages, `private-names` included, are in `check` and green on the tree
  - [x] each fixture fails its stage with the offending file named
  - [x] `just private-names` finds the planted name written as `Foo Bar`, `foo-bar` and `FooBar` in a changed line and in a commit message, naming the path and line but never printing the name; a missing hash file fails under `CI=true` and in `land.sh` and only warns otherwise
  - [x] `just doctor` lists the five tools
  - [ ] (owner) further private names added with `scripts/private-name-add.sh` and committed (only hashes) (withdrawn: FND-11 removed the list)
- **Impact:** none (tooling).

#### FND-05: ⛳ CI workflows and required checks
- **Depends on:** FND-04. **Model:** standard. **Size:** M. **Parallel with:** EVAL-02, EVAL-06.
- **Cites:** fnd §7.1, §7.2, §7.3; ADR 0002, ADR 0006, ADR 0030; [`required-checks.md`](required-checks.md).
- `.github/workflows/ci.yml` with the jobs of `required-checks.md` that exist now
  (`architecture`, `static`, `tests`, `linux-arm`, `macos`, `security`, `dco`, `required`): each
  installs tools with `jdx/mise-action` (pinned by SHA) from `mise.lock` and runs `just
  check-only <stage>…`; a `platform-tests` recipe for the native jobs; `Swatinem/rust-cache`
  keyed by toolchain, `Cargo.lock` and `mise.lock`, saved only on `main`. `security.yml`,
  `codeql.yml`, `scorecard.yml`, `.github/dependabot.yml` (cargo, github-actions with a
  cooldown), `.github/CODEOWNERS`, `.github/ISSUE_TEMPLATE/`, `.github/pull_request_template.md`
  (for outside contributors). `ARCH-ci-lockstep` in `jfl-architecture` (fnd §7.2). Rewrite
  `required-checks.md` from the real workflow. This task is the FND checkpoint: its report puts
  DEC-07 and DEC-08 to the owner.
- **Reuse considered:** `jdx/mise-action` rather than `taiki-e/install-action` (one source of
  truth with local runs); `Swatinem/rust-cache`; the OpenSSF Scorecard action; Dependabot rather
  than Renovate (no extra app).
- **Accept:**
  - [x] every workflow green on `main` for this commit; `Required` green
  - [x] zizmor, pinact and actionlint clean; every `uses:` pinned by SHA
  - [x] the lockstep test fails on a fixture `ci.yml` with a stage in two jobs, with `continue-on-error`, and with `|| true`
  - [ ] (owner) GitHub secret scanning and push protection on
  - [ ] (owner) a branch ruleset on `main` requiring only `Required`, if the owner wants one
- **Impact:** CI topology.

#### FND-08: Checkpoint fixes: close the gate bypasses found at the FND-05 ⛳
- **Depends on:** FND-05. **Model:** deep. **Size:** L. **Parallel with:** FND-06, BENCH-03.
- **Cites:** fnd §2.4, §2.5, §3, §3.2, §3.3, §3.6, §7.4, §9; plan §5.3; ADR 0028, ADR 0030; the
  FND-05 checkpoint review and its adversarial second review.
- The fixes of the two FND-05 checkpoint reviews, each written as an allowlist or a pinned shape
  (never a list of bad patterns: fnd §3's standing principle, added here, after FND-02, FND-07
  and FND-05 each needed two or three review rounds for denylist checks), each with a negative
  case that reproduces the reviewer's bypass:
  - **N1** (HIGH): no cargo configuration file inside the repository, at any depth; outside it a
    strict plain shape (`_preflight`), and the same in `CARGO_HOME`; the unicode-escaped runner
    and alias refused.
  - **N3** and the first review's "`check:` not pinned": `ARCH-gate-config` pins the gate's own
    recipes (`check`, `quick`, `check-only`, `ci-parity`, `platform-tests`, every stage and their
    dependencies, the justfile's top-level lines) and the scripts the stages run by SHA-256 in
    `.config/gate.sha256`; `.config/nextest.toml`, `mise.toml` and `rust-toolchain.toml` keep
    allowlisted shapes; the lockstep reads `ci.yml`'s `on:`.
  - **N2**: the source scan's lexer reads every literal prefix (`b`, `c`, `r`, `br`, `cr`) and
    fails closed (`ARCH-hidden-source`) on what it cannot lex; a corpus test over every pair of
    tricky literals and every truncation.
  - **N4**: dependencies matched by source: a member's own path or crates.io, for direct
    dependencies and every package of the graph; no `[patch]`, `[replace]`, `workspace.exclude`
    other than `spikes`, or profile other than `bench-tool`.
  - **N5**: `.gitleaks.toml` is gitleaks' default configuration without its global path
    allowlist, generated from the pinned binary (`scripts/gitleaks-config.sh`) and compared byte
    for byte.
  - **N6**: `mise.toml` is only `[tools]`; no other mise configuration may load; the stages run the
    tools from their install directories, not through shims; the Stop hook and `land.sh` resolve
    `just` the same way.
  - **N7**: the sleep grant covers every timed wait (`recv_timeout`, `Condvar::wait_timeout*`,
    socket read and write timeouts, Tokio's `timeout` and `interval`); `jfl-jdtls` holds it.
  - **N8**, **N9** (LOW): the private-names limits documented; the Stop hook also triggers on
    `.config/`, `.cargo/`, `scripts/`, `.github/`, `.gitleaks.toml` and `mise.*`.
  - Docs: the pre-FND-02/03/05 conditionals of `CLAUDE.md`, `sdlc.md`, `README.md` and the skills
    replaced by the current state; the Accept boxes of the landed tasks ticked; ADR 0028's
    amendment in the `## Amended` form and plan §5.3 stating the socket-path policy that was built
    (Proposed for the product daemon, IDX-12).
- **Reuse considered:** `sha2` (RustCrypto) for the pins, the `toml` crate already in the checker,
  gitleaks' own embedded default configuration rather than a hand-kept copy, `mise bin-paths` and
  `mise config ls` rather than re-implementing mise's search; Python's `tomllib` in `_preflight`
  rejected (not a pinned tool), so the shell half is a strict line subset that fails closed.
- **Accept:**
  - [ ] each finding above has its negative case, which fails before the fix and passes after
  - [ ] `just check` and `just ci-parity` are green on the tree
  - [ ] fnd §3 states the allowlist principle; fnd §3.3 has the `ARCH-gate-config` row and the meta-test covers it
- **Impact:** none (tooling); the gate's configuration is pinned.

#### FND-09: Close the gate gaps left after FND-08
- **Depends on:** FND-08. **Model:** deep. **Size:** M. **Parallel with:** FND-06, BENCH-03.
- **Cites:** fnd §3, §3.3, §3.6, §7.3, §7.4, §8; ADR 0030; the re-verification of FND-08 (the
  FND-05 checkpoint's adversarial review, findings F1 to F4).
- Each fix is an allowlist or a pinned shape (fnd §3) with a negative case that reproduces the
  reviewer's bypass:
  - **F1** (MEDIUM): the linters of the `workflows` stage read no implicit configuration:
    shellcheck runs with `--norc`, actionlint with `-config-file /dev/null`, zizmor with the
    pinned `.github/zizmor.yml`; the entries allowed at the repository root (its dotfiles and
    the `mise*` names), under `.github/` and under `.config/` are allowlists, and no
    `rustfmt.toml` may exist (`scripts/tool-config-check.sh` before any tool, `ARCH-gate-config`
    after).
  - **F2** (MEDIUM): the `secrets` stage also scans every blob reachable from any ref as a file
    (`gitleaks dir`), so a NUL byte, a `-diff` attribute or a merge resolution hides nothing;
    every `.gitattributes` in the history holds only allowlisted attributes; the policy's
    global self-allowlist is gone.
  - **F3** (MEDIUM): no mise runs on a tree before its configuration passes a non-mise shape
    check (`mise.toml` only `[tools]` with allowlisted backends and plain versions, `mise.lock`
    only checksummed GitHub release assets, no other mise file at the root): the justfile's
    top-level lines, `_preflight`, `land.sh` (with the landing checkout's own copy of the check,
    and no longer trusting the merged tree), `scripts/bootstrap-tools.sh` (which no longer runs
    `mise trust`) and the Stop hook. The reviewer's payload (`[env] _.source` and an `exec`
    template, with the tree trusted) runs nothing.
  - **F4** (LOW): `.config/gate.sha256` also pins `scripts/test-*.sh` (by glob), the new check,
    `.github/zizmor.yml`, `deny.toml`, `mise.toml` and `mise.lock`; fnd §3.6 says why
    `architecture.toml`, the `clippy.toml` files and the checker's own sources are not pinned.
  - The review's G1 to G6: blobs are scanned as text and the pass fails on any file gitleaks
    skips as binary or any archive (G1); `land.sh` checks each cherry-picked tree, cargo and
    toolchain configuration included, before any cargo or mise runs, and fnd §3.6 says the gate
    is not a sandbox (G2); inline shellcheck and zizmor suppressions are an allowlist (G3); no
    `.gitleaks.toml` may exist but the root one, which needs no allowlist of its own (G4); `land.sh`,
    `dco-check.sh` and the two hooks are pinned (G5); commit and tag messages are scanned (G6).
  - The secret-scanning alert: the generated policy holds no secret-shaped literal (every text
    its own rules match is rewritten into the same regex with one character in a class), scans
    clean with itself and has no self-allowlist; no token-shaped text is committed whole.
- **Reuse considered:** gitleaks' own `dir` mode over the history's blobs rather than a second
  scanner; a policy that matches nothing of itself rather than any allowlist of its path; the
  linters' own flags (`--norc`, `-config-file`) rather than wrappers; mise's untrusted-config
  behaviour (it reads `[tools]`, refuses `[env]`) rather than trusting the tree.
- **Accept:**
  - [ ] each finding above has its negative case, which fails before the fix and passes after
  - [ ] the reviewer's mise payload runs nothing through `just`, `land.sh` or the bootstrap
  - [ ] `just check` and `just ci-parity` are green on the tree
- **Impact:** none (tooling); the gate reads no implicit tool configuration.

#### FND-06: Coverage, changed lines, mutation in the diff
- **Depends on:** FND-05. **Model:** standard. **Size:** M. **Parallel with:** EVAL-03, EVAL-10, BENCH-03.
- **Cites:** ver §2, §9; fnd §8, §9; ADR 0030.
- cargo-llvm-cov, diff-cover and cargo-mutants pinned by mise. Recipes: `coverage`
  (`cargo llvm-cov nextest` with LCOV and JSON output; `scripts/coverage-floors.sh`, about 100
  lines of jq, compares each crate with `coverage-floor.toml`, floors set to the measured values
  rounded down and only ever raised), `changed-lines` (diff-cover against
  `git merge-base HEAD origin/main` plus the working tree, `--fail-under` 90), `mutants-diff`
  (`cargo mutants --in-diff` over the same diff with a 20-minute cap, outside `check` (fnd §9); a
  missed mutant in `jfl-domain`, `jfl-protocol` or `jfl-application` fails, elsewhere it is
  reported; a run cut by the cap reports what it did not reach and is not green); the `coverage`
  CI job (all three) in `Required`; the orchestrate skill already runs `mutants-diff` before
  landing a task sized `L` once the recipe exists.
- **Reuse considered:** diff-cover replaces the changed-line half of mayfly's `coverage.rs` (about
  900 lines); Codecov's patch status is an external service; cargo-llvm-cov has one global floor
  per run, so per-crate floors are a thin script.
- **Accept:**
  - [ ] the coverage job is green and in `Required`
  - [ ] an untested changed line fails `changed-lines` on a fixture; a planted surviving mutant in the diff fails `mutants-diff`; the base is the merge-base for an uncommitted tree, a commit and a cherry-pick alike (a test over a scratch repository)
  - [ ] `coverage-floor.toml` holds the measured floors, each with the date it was measured
- **Impact:** none (tooling).

#### DEC-07: (owner) Confirm the Proposed defaults
- **Depends on:** FND-05. **Model:** light. **Size:** S. **Parallel with:** DEC-08.
- **Cites:** [`adr/README.md`](adr/README.md); plan §14, §16; ADR 0009, ADR 0019.
- Only ADRs 0001–0004 and 0032 are the owner's decisions; every other record is an orchestrator or planner
  default. In the FND-05 checkpoint report an agent lists each Proposed record (0005–0010,
  0013–0031) in one line with its evidence link, and the two proposed amendments (ADR 0001: the
  `adrs` tool, and optionally MADR 4; ADR 0002: `scripts/land.sh`). The owner accepts, overrides
  or rejects each.
- **Accept:**
  - [x] the list is in the checkpoint report
  - [x] (owner) each record decided; statuses read `Accepted (owner, date)` or `Rejected (owner, date)`; the ADR index and the Decisions table updated
- **Decided:** 2026-11-17, recorded by BOOT-02. Accepted as written: 0006, 0008–0010, 0014–0021,
  0024–0026, 0029, 0031, and the amendments of 0001 and 0002. Accepted with the owner's
  amendment: 0007 (Quint models and `proptest-state-machine` tests, both), 0022 (orchard
  pinned exactly, the switch-back boundary built from the start), 0023 (`ristretto_jimage`, Rust
  1.99.1: FND-10), 0028 (jdtls for testing and comparison only). Superseded: 0005 by 0033 (MIT
  only), 0013 by 0034 (LSP first, CLI second), 0027 by 0036 (our own javac worker), 0030 by 0035
  (mayfly's `xtask`, lane XT). ADR 0001 is amended with what deserves an ADR at all; 0010 and 0018
  were more than needed and no more of that kind are written. Agents are denied `git push`
  (ADR 0018, amended).
- **Impact:** none (decision).

#### DEC-08: (owner) Shared skills plugin or repo-local skills
- **Depends on:** FND-05. **Model:** light. **Size:** S. **Parallel with:** DEC-07.
- **Cites:** plan §16.4; ADR 0018.
- An agent writes `doc/skills-plugin.md`: what a personal marketplace (`pzmi/claude-plugins`)
  with one `sdlc` plugin would hold (`work`, `orchestrate`, `review`, parameterised by each
  repository's `CLAUDE.md` and `doc/`), how a repository adds it (`claude plugin marketplace add
  … --scope project`, pinned by `ref` or `sha`), what stays repository-local, `claude plugin
  eval` cases for the behaviours that matter, the migration steps and their cost. The owner
  decides.
- **Reuse considered:** `superpowers` and the official `feature-dev` and `pr-review-toolkit`
  plugins (generic; they encode none of this repository's rules: DCO, `land`, ⛳, the dependency
  law, Quint conformance).
- **Accept:**
  - [ ] `doc/skills-plugin.md` committed (not needed: the owner decided without it)
  - [x] (owner) decided; if "shared", a follow-up task is added here (repo-local: none)
- **Decided:** 2026-11-17: the skills stay repo-local in `.claude/skills/` for now; the shared
  `pzmi/claude-plugins` plugin is deferred. No ADR (ADR 0001, amended): this line is the record.
- **Impact:** none (decision).

#### BOOT-05: Record the owner's decisions of 2026-11-24
- **Depends on:** IDX-10. **Model:** light. **Size:** S. **Parallel with:** IDX-12.
- **Cites:** [`adr/README.md`](adr/README.md); plan §1.3, §5.5, §5.8, §9.2, §16; fnd §3.6, §10.3,
  §11; ver §11; [`sdlc.md`](sdlc.md) §5; ADR 0031, ADR 0038.
- The owner decided BOOT-04's ADR audit, option a: retire the detail records now, and consolidate
  the others into a new superseding record only when each decision next changes. Before each
  record is retired, its target section is checked to say what the record decided, and completed
  where it did not. A new status, `Retired YYYY-MM-DD (owner): detail lives in <doc §>`, which
  `scripts/adr-index.sh` checks (its pin moved, fnd §3.6). ADR 0010, also proposed for retirement,
  is superseded instead by IDX-12's new record. ADR 0038 stands as written. IDX-10's slower
  definition is accepted.
- **Accept:**
  - [x] 0018 retired into fnd §11.6 (new: the sandbox, "agents never push", `land.sh` the only pusher) and sdlc §5
  - [x] 0019 retired into plan §16 (the rule, the recorded reason, the licence rule, the survey's findings; the debouncer row corrected)
  - [x] 0020 retired into plan §16.2 (new: the LSP stack) and §5.3
  - [x] 0023 retired into plan §5.8 (new: the cafebabe pin and DEP-01, our parsers, the runner-ups) and §16
  - [x] 0025 retired into plan §5.5 (new: the storage crates, `fst` narrowed by IDX-08 and IDX-10) and §16.3 (`redb`, `rkyv`, `cacache`)
  - [x] 0028 retired into plan §1.3 and the BENCH-03 card (new: the pinned stock jdtls and its launcher) and EVAL-06
  - [x] 0029 retired into ver §11 (new: the stream-json fallback, `plugin eval`'s limits, owner-side only, the committed control set) and plan §9.2
  - [x] `just adr-index` accepts a well-formed `Retired` status and refuses a malformed one or a row that differs (`land_scripts.rs`: `should_pass_the_adr_index_check_when_a_record_is_retired_into_a_named_document`, `should_fail_the_adr_index_check_when_a_retired_status_is_malformed_or_its_row_differs`)
  - [x] `doc/adr/README.md` and fnd §10.3 say what `Retired` means; the "an ADR only for an important decision" rule kept
  - [x] IDX-10's speed sign-off recorded on its card and in `doc/bench/README.md`; the tree cache stays a named item
- **Decided:** 2026-11-24 (owner).
- **Impact:** none (docs, the ADR index check).

#### BOOT-08: Record the owner's waiver of 2026-12-22: M1 with the large tier's memory row over
- **Depends on:** IDX-29. **Model:** light. **Size:** S. **Parallel with:** DEC-06, in whose commit it lands.
- **Cites:** plan §1.7, §10.1, §10.2; ADR 0031; IDX-29's measurements.
- Asked "Approve the memory exception for M1, and the build order after M1?", the owner said: "I approve but
  optimising memory is fast follow up". M1 may pass with plan §1.7's "Peak RSS of the syntax tier (large)"
  open: 250 MB, about 499 MiB measured. **The budget is unchanged and the row stays "over".**
- **Fast follow-up:** the memory lane starts right after M1, in parallel with the CLI (since 2026-12-23 with lane PREC and then lane PROJ, ADR 0044, ADR 0047): IDX-23 with IDX-36, then
  IDX-37, then IDX-38. No other row is waived: the cold large index (IDX-33) is still the owner's.
- **Accept:**
  - [x] plan §1.7 and §10.1, `doc/eval/m1.md` and the LSP-06 and IDX-29 cards say the row is over and waived for M1, with the date; the budget's number is as it was
  - [x] the lane's cards exist, in order, and wait for nothing after LSP-06
- **Decided:** 2026-12-22 (owner).
- **Impact:** none (docs).

#### FND-10: Toolchain 1.99.1
- **Depends on:** FND-08. **Model:** standard. **Size:** S. **Parallel with:** XT-01.
- **Cites:** fnd §3.6, §4.1, §7.2, §8; ADR 0023 (amended 2026-11-17), ADR 0035.
- Move Rust from 1.97.0 to 1.99.1, which `ristretto_jimage` 0.35.0 needs (ADR 0023, amended):
  `rust-toolchain.toml`; `[workspace.package] rust-version = "1.99"`; the pin recorded in ADR 0035 (which carries ADR
  0011's toolchain pin; 0011 itself is superseded and stays as written) by a dated amendment, and
  `rust-toolchain.toml`'s comment citing ADR 0035 instead of 0030 and 0011; CI (`ci.yml`'s toolchain and the
  `Swatinem/rust-cache` key); the gate's pins (`.config/gate.sha256` and `rust-toolchain.toml`'s
  allowlisted shape); mise (any pinned tool built against the toolchain, and its lock entries);
  fnd §4.1 and the docs that name 1.97 as current (landed cards stay as history). New warnings
  from clippy 1.98 and 1.99 are fixed in the code, never allowed to get green. `ristretto_jimage`
  itself arrives with PROJ-03, not here.
- **Reuse considered:** none needed: a pin change.
- **Accept:**
  - [ ] `rustc --version` inside the repository reports 1.99.1; `just check` and `just ci-parity` are green
  - [ ] every `ci.yml` job is green on the new toolchain, the native macOS and Linux arm64 jobs included
  - [ ] `grep -rn '1\.97'` finds only history (landed cards, superseded ADRs, the E1 spike)
- **Impact:** toolchain.

#### FND-11: Remove the private-names hashes and check
- **Depends on:** FND-04, XT-02. **Model:** standard. **Size:** S. **Parallel with:** the EVAL lane.
- **Cites:** fnd §7.4, §9, §10.2; ADR 0004 (amended 2026-11-17), ADR 0035; [`required-checks.md`](required-checks.md).
- The owner's order of 2026-11-17: the salted hashes of `.private-names.sha256` are reversed by
  guessing short names in seconds, so the list confirmed what it meant to hide. Removed whole:
  the hash file, `scripts/private-names-check.sh`, `scripts/private-name-add.sh`,
  `scripts/private-names-fold.pl` and `scripts/test-private-names.sh`; the `private-names` stage
  from xtask's catalog (and the frozen catalog test), its recipe, the justfile's `check_stages`
  (read only by `land.sh`'s hook), `ci.yml`'s security step and its `required-checks.md` row;
  `land.sh`'s hook and its three `land_scripts.rs` cases; the pins and `GATE_FILES` entries, and
  the hash file's place in the root allowlists of `tool-config` and `ARCH-gate-config`. The rule
  of ADR 0004 stays; review enforces it (ADR 0004, amended). Removing a gate stage is allowed
  here only because the owner ordered it; every other negative test stays.
- **Reuse considered:** none needed: a removal.
- **Accept:**
  - [x] no file, recipe, stage, CI step, pin or doc of the mechanism is left (`git grep -i private-name` finds only history: landed cards, the ADR amendment, superseded ADR 0030)
  - [x] `just check` and `just ci-parity` are green; `ARCH-ci-lockstep` and the frozen catalog test agree on the stages without `private-names`
- **Impact:** gate (one stage removed, on the owner's order); CI (the security job's step).

#### FND-12: Delete the jdtls proxy; keep stock jdtls as a bench arm
- **Depends on:** FND-11, BENCH-03. **Model:** standard. **Size:** M. **Parallel with:** the EVAL lane.
- **Cites:** plan §1.3, §6.1, §9.2, §16; fnd §2.1, §2.4, §2.7; ADR 0010, ADR 0028 (amended 2026-11-17), ADR 0031.
- The owner's order of 2026-11-17: jdtls is for testing and comparison only and is never
  included, so the multiplexing proxy built for it (`tools/jfl-jdtls`, EVAL-11: pooling,
  per-worktree workspaces, a daemon and its lifecycle), which only made sense for shipping it,
  is deleted with its tests, its workspace member, its `architecture.toml` row and grants (the
  only tool crate that held `socket`, `spawn` and `sleep`), its `deny.toml` and `clippy.toml`
  entries, the `jdtls-it` recipe and `doc/eval/jfl-jdtls.md`. `jfl-bench`'s jdtls arm keeps
  measuring the same thing with a small launcher of its own (`src/jdtls.rs`): the pinned stock
  jdtls, refused unless `scripts/jdtls-fetch.sh` verified it (the install's `.verified` holds the
  pinned SHA-256), a fresh `-data` and configuration per run, the heap cap, argv only with a
  cleared environment, under `timeout(1)`'s deadline, over the existing LSP client (which now
  answers `workspace/configuration` itself). The JVM's pid comes from `/proc` (the `timeout`'s
  child), so `jcmd GC.heap_info` and the RSS are kept. `--trusted-build` still gates a corpus
  run. `scripts/jdtls-fetch.sh` stays (minimal, pinned checksum), installing beside kmp-lsp.
- **Reuse considered:** jdtls's own `bin/jdtls` launcher (Python, and it keys `-data` on the
  working directory unless told otherwise; the arm needs the heap cap, the deadline and the
  cleared environment, so it builds the same JVM command line itself).
- **Accept:**
  - [x] `tools/jfl-jdtls` and every reference to it outside history are gone; `architecture.toml`, `deny.toml`, the clippy lists and `Cargo.lock` agree
  - [x] `jfl-bench run jdtls fixture` runs stock jdtls with a fresh `-data` and reports the same metric names, `backend_heap_used` included (sandbox run, 2026-11-17)
  - [x] `runner::tests::should_refuse_a_corpus_checkout_when_the_jdtls_arm_is_not_trusted` passes; an unverified install is refused (`jdtls::tests`)
  - [x] `just check` and `just ci-parity` are green
- **Impact:** dependency graph (a tool crate removed); bench (the jdtls arm's launcher).

#### FND-13: Make CI green again on main
- **Depends on:** XT-02. **Model:** standard. **Size:** M. **Parallel with:** FORMAL-05.
- **Cites:** fnd §7.2; ver §5; plan §4.3; [`required-checks.md`](required-checks.md).
- CI on `main` has been red since XT-01. `dco` and `security` (and the weekly `security.yml`'s
  `secrets` and `zizmor-online`) die while `just` parses: the justfile builds xtask at parse time
  (XT-01) and the launcher needs the pinned toolchain installed (XT-02), which those jobs never
  installed; they get the toolchain step, and `ARCH-ci-lockstep` now fails a job whose first `just`
  precedes it. The `macos` job fails five tests that assumed Linux: `tool_config`'s per-case trees,
  named after files that differ only in letter case (XT-01), now named by index; the fake `quint`'s
  GNU-only `sed -i` (FORMAL-02), now one portable `sed`; the git and fs contract fixtures' file
  whose name is not UTF-8, which APFS refuses (IDX-05, IDX-06): a fixture now reports the refusal
  (`contracts::NonUtf8Name`) and the contract accepts it only where `PLATFORM_NON_UTF8_NAME` says
  the platform refuses such names; `watch_leaves_out_agent_worktrees` stops on a rescan too, which
  covers the path (IDX-06); and, a product bug, the recursive FSEvents watch never reported an
  unreadable directory (IDX-06): it now walks the accepted directories at the start, as the
  per-directory watch does.
- **Reuse considered:** none needed: fixes.
- **Accept:**
  - [ ] `ARCH-ci-lockstep` fails a job that runs `just` without, or before, `rustup toolchain install` (`ci_lockstep.rs`)
  - [ ] each adapter's real fixture writes or refuses a non-UTF-8 name exactly as `PLATFORM_NON_UTF8_NAME` says (`should_write_or_refuse_a_non_utf8_name_as_the_platform_does_when_the_fixture_makes_one`), and a refusal on Linux fails the case (`contracts::tests`)
  - [ ] `just check` green; every `ci.yml` job, `macos` included, green on the landed commit
- **Impact:** CI (two jobs gain the toolchain step; one lockstep rule); tests (macOS portability);
  `jfl-adapter-fs` (the recursive watch reports an unreadable directory).

#### FND-14: Keep the queue-full reason when hints fold into a pending rescan
- **Depends on:** FND-13. **Model:** standard. **Size:** S. **Parallel with:** none.
- **Cites:** plan §4.3; fnd §4.4 rule 5; ver §5.
- The last red `macos` case after FND-13: `watch_reports_queue_full` saw one rescan with only
  `Unnamed` and 34 paths dropped. FSEvents' event on the root made the rescan first; every path
  after it folded into that rescan, so the queue never filled and `QueueFull` was never raised,
  though far more paths changed than the queue holds (IDX-06). The queue now counts the distinct
  paths that fold into a waiting rescan as it would have held them, and more than its capacity
  adds `QueueFull`. Every other reason already folded into a waiting rescan (`State::rescan`
  inserts it); a test now pins each order.
- **Reuse considered:** none needed: a fix.
- **Accept:**
  - [ ] `hints::tests::should_add_queue_full_when_more_paths_than_the_queue_holds_fold_into_a_pending_rescan` fails before the fix and passes after; paths that fit, or repeat, add nothing (`should_not_add_queue_full_when_paths_that_fold_into_a_pending_rescan_fit_the_queue`)
  - [ ] every reason survives a later one (`should_keep_every_reason_when_any_reason_folds_into_a_pending_rescan`)
  - [ ] `just check` green; the `macos` job green on the landed commit
- **Impact:** `jfl-application` (the hint queue's reasons).

#### FND-15: Accept a rescan in place of an awaited hint, never a silent miss
- **Depends on:** FND-14. **Model:** standard. **Size:** M. **Parallel with:** none.
- **Cites:** ADR 0037; plan §4.3; ver §5.
- The `macos` nightly of 265bcb4 (green the three nights before): `cookie_follows_earlier_changes`
  saw one rescan, `Unnamed`, 6 paths dropped, and no cookie hint until `HINT_DEADLINE` (20 s)
  ran out. The race: FSEvents may deliver an event on the root itself as the stream starts (the
  fixture made the root just before); the root has no `RelPath`, so the adapter raises an
  `Unnamed` rescan, and every path pushed before the consumer takes it folds into it (IDX-06),
  the cookie's create and remove included. The cookie is then never hinted on its own: the
  outcome depends on whether the consumer takes the rescan before the cookie's events arrive.
  Nothing in the adapter can prevent it (notify already starts the stream with latency 0 and
  `NoDefer`; `FSEventStreamFlushSync` orders delivery but the fold happens behind it, and
  dropping the root's events would hide a real change of the root), and any rescan waiting when
  a cookie is written does the same on every platform. The rescan is a legitimate outcome: the
  view service takes it as a loss and the queued cookie as lost, at once, so the answer is
  incomplete, never wrong. The contract now accepts, after the cookie is written, its hint (after
  the earlier change's) or a rescan, never neither; `watch_hints_a_write`, which waited for an
  exact hint, accepts a rescan as every other watch case already did, and so does the adapter's
  `should_not_hint_a_change_when_it_is_behind_a_link_out_of_the_root`, the one other wait for an
  exact hint that runs on macOS. So that the suite still proves hints and cookies work, a new strict
  case, `cookie_follows_earlier_changes_when_settled`, first settles the watch: a sentinel written
  after the watch starts is hinted, or a rescan it folded into is taken. A backend delivers in
  order (FSEvents by event id within one stream), so the root's start-up event is taken by then.
  After that the case requires the change's and the cookie's hints by name, in order, with no
  rescan at all: a few paths cannot overflow a roomy queue, and excusing any reason would let a
  watch that only ever reports that reason pass.
- **Reuse considered:** none needed: a fix.
- **Accept:**
  - [ ] the fake with an `Unnamed` rescan from the start of the watch (`event_on_root`, FSEvents' shape) fails the old contract in `cookie_follows_earlier_changes` and `watch_hints_a_write` and passes the new (`should_pass_the_source_tree_contract_when_a_rescan_waits_from_the_start_of_the_watch`)
  - [ ] a watch that drops cookies without a rescan fails both cookie cases (`should_fail_the_cookie_cases_when_a_cookie_is_dropped_without_a_rescan`)
  - [ ] a watch that turns every hint into a rescan fails exactly `cookie_follows_earlier_changes_when_settled` (`should_fail_the_settled_cookie_case_when_every_hint_is_a_rescan`); the fake with the root's start-up rescan passes it
  - [ ] a cookie folded into a waiting rescan is never handed out after it (`hints::tests::should_never_hand_out_a_cookie_when_it_folds_into_a_pending_rescan`)
  - [ ] a rescan in place of the cookie loses it at once, without waiting out a deadline, and the answer is incomplete; the next request is complete (`should_answer_incomplete_when_a_rescan_comes_in_place_of_the_cookie`)
  - [ ] `just check` green; the `macos` nightly green on the landed commit
- **Impact:** tests (the `source_tree` contract's two watch cases, one new strict case, the fake's
  root event, one adapter watch test); docs of the cookie port.

#### FND-16: Two daemon races from CI: a peer gone before its accept, an exit read before it happened
- **Depends on:** FND-15, IDX-12. **Model:** standard. **Size:** M. **Parallel with:** none.
- **Cites:** plan §5.2, §5.3; ver §2, §3; ADR 0007.
- **Race 1, a product bug on macOS** (the `macos` nightly of c03aa52, the first with IDX-12's
  daemon driver): the regression trace `daemon-two-proxies-spawn-at-once` diverged at step 16,
  `accept` of `c1` refused with `ENOTCONN` (os error 57). The interleaving: `d1` listens (step
  10); `p2`'s second check under the spawn lock (`spawn`, step 13) finds it with
  `client::listening`, which connects and closes at once, leaving a closed connection first in
  `d1`'s backlog; `p1` and `p2` connect (14, 15); `d1`'s accept of `c1` takes the probe first,
  and `Listener::accept` asks for its peer's credentials. Tokio's `peer_cred` on macOS reads
  `LOCAL_PEEREPID` before `getpeereid`, and XNU answers it from the live peer, so a peer already
  gone is `ENOTCONN`; the `?` made it the listener's error. On Linux `SO_PEERCRED` keeps the
  credentials past the peer's close, so the probe is served, reads its EOF and is dropped, as the
  host documents. Beyond the driver, the daemon's loop took the error for a failed accept and
  stopped accepting until its next tick (up to 2 s) after any client that connected and left
  before being accepted. The fix: a peer whose credentials cannot be read is closed unserved and
  the next one accepted (`Listener::accept`); only the kernel's accept is the listener's error.
  The design does not change (plan §5.3 says it now): the probe is no connection of the model and
  the peer check is not modelled (`doc/formal-models.md`), so `daemon.qnt` and its driver stay.
- **Race 2, a test race** (linux-arm, PR run 45355597699):
  `should_keep_serving_others_and_sigterm_when_a_client_stops_reading` read the daemon's exit
  (`try_wait`) as soon as its socket was gone and its lock free. The daemon's shutdown order is
  stop accepting, unlink, release, then return from `run` (the runtime and service dropped) and
  exit, so between the release and the exit the test read `None`. The test now waits for the exit
  itself (`Daemons::wait_exit`, testkit `poll`) and then checks that the socket is gone and the
  lock free, which the order guarantees by then. The daemon's own shutdown was right.
- **Reuse considered:** none needed: fixes.
- **Accept:**
  - [ ] a peer whose credentials fail as XNU fails them for a gone peer is skipped and the next peer served; with the old `?` the accept fails with `NotConnected`, every time (`server::tests::should_accept_the_next_peer_when_the_credentials_of_a_gone_peer_fail`); against the real kernel, a peer closed before its accept never fails the accept (`tests/endpoint.rs::should_serve_the_next_peer_when_one_closed_before_its_accept`, the one that fails on macOS before the fix)
  - [ ] a stopped daemon whose socket is gone and lock file replaced has not exited (the old test's read is `None` every time), and the wait on the exit sees it exit 0 (`should_not_have_exited_when_its_socket_is_gone_and_its_lock_free_while_it_runs`); the SIGTERM test waits on the exit
  - [ ] the affected tests repeated 50 times or more without a failure; `just check` green
  - [ ] the `macos` nightly green on the landed commit (owner-run, not reproducible here)
- **Impact:** `jfl-adapter-ipc` (a gone peer never fails the accept); tests (the SIGTERM test's
  wait, two new IPC tests, one new daemon test); plan §5.3; `doc/formal-models.md`.

#### FND-17: A request through a link to its worktree (macOS's `$TMPDIR`) was refused, never answered
- **Depends on:** FND-16, LSP-02. **Model:** standard. **Size:** M. **Parallel with:** IDX-09e.
- **Cites:** plan §4.1, §2.3; ADR 0014; ver §2.
- **The failure** (`macos` run of 8c17236, the first with LSP-02's daemon test):
  `should_answer_a_definition_from_the_views_with_an_honest_envelope_when_a_client_asks` panicked
  "not answered" after 0.245 s, every other test green. **Not a race, a product bug that is
  deterministic on macOS**: the runner's temporary directory is `/var/folders/…`, and `/var` is a
  link to `/private/var`. The repository probe names a worktree by its canonical root (links
  resolved; IDX-05's `should_resolve_to_the_canonical_root_when_the_path_goes_through_a_link`), and
  the view service took the file's path under that root as spelled, so a file spelled through a
  link at or above its worktree was in no worktree: every `jfl/definition` and `jfl/hover` was
  `NotInWorktree` (-32013). Linux's `/tmp` is no link, so no Linux run could see it; none of the
  FSEvents candidates (a start-up rescan, a late cookie, the 300 ms deadline) was involved, since
  each of those still answers, incomplete. The test was right; the jfl-cli LSP tests
  (`lsp_transcripts`, `lsp_daemon`) would have failed the same way in `lsp-conformance`, which the
  red run never reached. `pushed_diagnostics.rs` asks no view and reads files by the path sent.
- **The fix:** the daemon binds a request by its file's canonical path, by the probe's own rule
  (`jfl_adapter_git::resolve::canonical_path`, which the probe's walk now uses too), and answers
  in the request's spelling of the root (`daemon::spelling::client_root`: the deepest directory of
  the request's path whose canonical path is the root, a link inside the worktree or from another
  worktree on the way or not): the view's worktree and every hit under it are respelled
  (`Envelope::respelled`, ordered again). A spelling that would pass `MAX_PATH_LEN` leaves the
  whole answer in the canonical spelling, never a mix. The refusal of a hit in a modified open
  document does not rest on spellings: an open document is found by its spelling or else by its
  canonical path (`spelling::OpenDocuments`), for the request's own file and for every hit. Plan
  §4.1 says so. The panics of the daemon test now name the refusal.
- **Cost:** one `realpath` of the request's directory per request; a linked spelling one more per
  directory up to the root's spelling; with open documents, one per open document and per file
  the hits name. libc `realpath` of a 15-component directory took 8 µs plain and 11 µs through a
  link on the sandbox VM (Xeon 2.1 GHz, 4 vCPU; 100,000 calls from Python's ctypes, its call
  overhead included): microseconds against the 300 ms deadline, so no benchmark suite was run.
- **Reuse considered:** the probe's directory walk, exported rather than copied.
- **Accept:**
  - [ ] a definition asked through a link above the worktree is answered, the view and every hit in the request's spelling; before the fix both requests are `NotInWorktree`, every time (`tests/daemon.rs::should_answer_in_the_request_s_spelling_when_the_worktree_is_reached_through_a_link`)
  - [ ] a hit in a modified document is refused (`ContentModified`) whatever the spellings: the document opened through a link above the worktree; the request through a link inside the worktree; the document through a link from another worktree (`tests/daemon.rs::should_refuse_a_hit_in_a_modified_document_*`, the last two answered with the hit before the review's fix)
  - [ ] every LSP transcript runs with the worktree spelled as it is and through a link above it, and one `lsp_daemon` test through the link, one plain: through the link they fail before the fix (-32013) and pass after
  - [ ] `spelling::tests` (the canonical path, the client's root, an open document by either spelling), `jfl-adapter-git` `tests/worktrees.rs::should_resolve_the_directory_and_keep_the_rest_when_a_path_goes_through_a_link`, and `Envelope::respelled`'s (a respelling too long is refused whole) and `FileUri::respelled`'s unit tests
  - [ ] the affected tests repeated 50 times or more without a failure; `just check` green
  - [ ] the `macos` job green on the landed commit (owner-run, not reproducible here)
- **Impact:** `jfl-composition` (the daemon binds by canonical path, answers in the request's
  spelling, finds open documents by canonical path); `jfl-adapter-git` (`resolve::canonical_path`,
  public); `jfl-domain` (`FileUri::respelled`, `Envelope::respelled`); `jfl-testkit`
  (`fixtures::symlink`); tests (four daemon tests, the jfl-cli world in both spellings); plan §4.1.

#### FND-18: Two test races on main: a spawn doomed by a stopping daemon's lock, a publication read early
- **Depends on:** FND-17. **Model:** standard. **Size:** M. **Parallel with:** IDX-09e.
- **Cites:** plan §5.2, §7.2; ver §2, §6; ADR 0007.
- **Race 1, a product bug: a spawn doomed by a stopping daemon's lock**
  (`tests/daemon.rs::should_stop_the_daemon_of_another_major_and_start_its_own_when_a_proxy_connects`,
  3 spawns instead of 2, about 2 runs in 50 under load). The interleaving: the proxy of another
  major sends `jfl/stop` and reads its answer and the end of file (`stop_incompatible`); the old
  daemon had dropped its listener when its loop ended and drained its writers (the end of file),
  but released its lock only afterwards, in `Host::shutdown`. The proxy's reconnect in that window
  is refused, its second check under the spawn lock finds nothing listening, and it launches a
  daemon that fails `Host::lock` (`Held`, `Notice::Failed`); `drive` loops and launches a third
  once the lock is free. **Not only the test:** every proxy refused between any shutdown's first
  step and its release did the same (an idle exit racing a connect, which the model's
  `idleExitRacesConnect` even showed as designed; SIGTERM; `jfl/stop`; an upgrade's stop of the
  old daemon), and retried at once, one doomed daemon per try for as long as the shutdown lasted,
  up to a client's 30 s write deadline. **The fix, model first:** the daemon takes the proxies'
  spawn lock as its shutdown's first act (waiting on the blocking pool while a proxy spawns, the
  listener still open) and releases it after the lock (`Host::stop`, `Host::release`, `run.rs`), so
  a proxy refused in the window waits in `wait_spawn_lock`; and the writers, which end the
  connections, drain after the release (on the one-thread runtime nothing runs between the stop
  and the release), so a client that reads its end finds the lock free and the spawn lock is never
  held for a peer's write deadline. `daemon.qnt`: the shutdown steps take the spawn lock, `exit`
  and `crash` release it, the invariant `SpawnWaitsForShutdown`, the control
  `stopWithoutSpawnLock`, `idleExitRacesConnect` rewritten (no failed spawn) and its trace and the
  two other shutdown traces regenerated; the driver observes a host's spawn lock. A spawn can still
  fail the lock after a fault (a spawner's expired wait, a swept socket), as modelled.
  **The wait is bounded** (the review's MEDIUM): a suspended proxy (a Ctrl-Z'd `jfl` mid-spawn),
  or any process that flocks `spawn.lock`, kept the daemon alive through SIGTERMs. The daemon
  waits at most `run::SPAWN_LOCK_WAIT` (15 s: the default spawn wait and a margin) or until a
  second SIGTERM (`timer::within`, ADR 0039's module), then stops without it (`Host::stop_alone`)
  and reports a `WARN` event (`run::Warning`: `spawn_lock_wait_expired`,
  `spawn_lock_wait_interrupted`, `spawn_lock_unavailable`), which `jfl daemon` writes to its log
  (stderr) by its fixed name, no tracing subscriber being installed yet. The runtime ends with
  `shutdown_background`, since a plain drop waits for the expired `flock(2)` still blocked on the
  blocking pool. A shutdown that meets a held spawn lock never fails on it: `Host::shutdown`
  stops alone (the review's LOW: an I/O error, then `Held`). Model first: the fault
  `spawnLockWaitExpires` (like `spawnTimeout`), the daemon record's `alone`, `SpawnWaitsForShutdown`
  stated for a daemon not `alone`, `spawnLockWaitExpiresTest`; every daemon trace regenerated.
  The liveness runs then found the starvation the review foresaw (seed `0x6b5f78fc057be`): after a
  sweep, two proxies retaking the spawn lock between failed spawns left `noticeSwept` enabled only
  now and then, which weak fairness does not force. The deadline is what prevents it in the real
  daemon, so the model has it as a system move, `noticeSweptAlone` (`noticeSweptAloneTest`; the
  driver steps it as the tick's lost socket and `Host::stop_alone`).
  The deadline also ends the one wait cycle through the socket (a proxy holding the spawn lock
  whose second check connects into the waiting daemon's full backlog).
- **Race 2, a test race: both publications read by one poll**
  (`tests/pushed_diagnostics.rs::should_drop_a_publication_when_it_is_older_than_the_documents_last_notification`,
  "the daemon sent nothing within 20s"). `readable` now names its call site, the time waited,
  whether the wait was interrupted, and whether the proxy was connected. Under load (4 CPU
  hogs) it failed 72 times in about 192 runs: every failure waited the full 20 s at `next_published` (line 195), connected, not
  interrupted, and the proxy's trace showed one `poll` reading version 1's and version 2's
  publications together: the daemon compiled and published version 2 before the descheduled
  test thread polled, `take_published` kept the latest (version 2, correctly handed on as
  `stale`), and `next_published` waited for a third publication that never comes, before the
  assertion on `stale` could fail. Neither the slow first compile (i), nor the seq filter (ii: no
  publication was ever filtered wrongly), nor `EINTR` (no handler in the test process). The
  product is right; the LSP link drains the proxy (`publish`, whose `poll` empties the
  connection's own buffer first) before every wait. **The fix:** the test reads version 1's
  publication before the change is sent and takes it after, so nothing version 2 publishes can be
  among what is taken; a new test forces the old test's interleaving (both frames whole on the
  connection, counted with `FIONREAD`, before the read) and checks that only version 2's is handed
  on. The old test's order under that interleaving fails 10 times in 10.
- **Race 3, in this card's own new tests, found by their repeats:** under `cargo test` (tests as
  threads of one process) a child that another test thread is starting holds a copy of every
  descriptor until its exec (close-on-exec), so the stepped host's closed listener still took the
  proxy's connect, and the spawn lock a proxy had released was still held when the test took it
  (8 failures in 100 runs under load; `/proc` showed the listener held by a child of the test
  process not yet exec'd). nextest, which the gate runs, gives each test its own process. A hold
  can only last longer, so the tests wait for the listener's close and for the spawn lock, and the
  first asserts what it is about (nothing spawned while the lock is held) and that the call after
  the release is served, not how many spawns that took.
- **Reuse considered:** none needed: fixes; the existing spawn lock is the wait.
- **Speed:** no bench metric applies: only the daemon's shutdown changes, which no benchmark
  measures (ADR 0031).
- **Follow-up (pre-existing, not this card; done in IDX-12b):** `Proxy::wait_spawn_lock` blocks in
  `Flock::acquire` outside the call's budget, so `Proxy::call`'s "within `budget` in all" does
  not hold while another process holds the spawn lock (a suspended spawner blocks every proxy
  that finds no daemon).
- **Accept:**
  - [ ] a proxy that finds no daemon while a host is between its stop and its release is refused the spawn lock and starts nothing; after the release its spawn serves; before the fix it took the spawn lock and its daemon failed the lock, every time (`tests/daemon.rs::should_wait_for_a_stopping_daemon_and_start_one_that_serves_when_a_proxy_finds_none`)
  - [ ] a stopped daemon keeps its listener while it waits for the spawn lock (a late connect is queued; before the fix it was refused, every time), and by the stopper's end of file the socket is gone and both locks free (`should_keep_its_listener_until_it_holds_the_spawn_lock_and_release_both_before_the_end_when_stopped`)
  - [ ] a held spawn lock delays the exit by the whole wait and does not prevent it: exit 0, socket gone, lock free, the spawn lock still held (`should_exit_once_its_wait_for_the_spawn_lock_expires_when_the_holder_never_lets_go`); a second SIGTERM ends the wait (`should_end_its_wait_for_the_spawn_lock_when_a_second_sigterm_comes`); the wait outlasts a proxy's spawn wait (`run::tests`)
  - [ ] the model: 24 daemon tests, `stopWithoutSpawnLockViolatesSpawnWaitsForShutdownTest`, `stopWaitsForTheSpawnLockTest`, `spawnLockWaitExpiresTest` and `noticeSweptAloneTest` among them; every daemon trace replays; `just formal-verify daemon apalache` green (613 s) and `just formal-verify daemon simulation` green (simulation 205 s, liveness 92 s and its control; 309 s)
  - [ ] the forced both-arrive interleaving: only version 2 handed on (`should_hand_on_only_the_newer_publication_when_both_arrive_before_the_proxy_reads`); the old test's order under it fails every time
  - [ ] the affected tests repeated under load, 4 CPU hogs: `tests/daemon.rs` 100 runs, no failure, and 60 more with the bounded wait, no failure (the major-mismatch test included); `tests/pushed_diagnostics.rs` 100 runs and 60 more, no failure (72 failures in about 192 runs before); `just check` green
- **Impact:** `jfl-composition` (the daemon's shutdown holds the spawn lock, waited for at most
  15 s or until a second SIGTERM; the writers drain after the release; `run::Stopped` with a
  `WARN` event); `jfl-cli` (`jfl daemon` writes the event to its log); `jfl-adapter-ipc` (a doc);
  `jfl-conformance` (the driver observes a host's spawn lock and `alone`, and applies
  `spawnLockWaitExpires`); `formal/daemon.qnt`, the five daemon regression traces, the manifest's
  daemon entry; tests (four daemon tests, one unit test, the pushed diagnostics test rewritten,
  one new); plan §5.2, §7.2; `doc/formal-models.md`.

#### FND-19: The endpoint contract hangs on macOS
- **Depends on:** IDX-12b. **Model:** standard. **Size:** M. **Parallel with:** —.
- **Cites:** plan §5.3; ver §2, §5; ADR 0007; the IDX-12b card (the `endpoint` contract).
- **Why:** the manual `macos.yml` run 45546585441 (macos-15, arm64) on ea6bc4f failed in
  `just platform-tests`, stage integration-tests: `jfl-adapter-ipc::contract
  should_pass_every_case_of_the_endpoint_contract_when_the_carrier_is_the_unix_socket`, the
  suite's first run on macOS, was killed by nextest at 120 s with no panic; the other 634 tests
  passed and Linux CI is green. One test for ten cases said nothing of which one hung.
- **The cause, a test-harness bug, not the product's:** `EndpointUnderTest::open` promises "a
  client connected and the server's accept of it", but the real carrier
  (`crates/jfl-adapter-ipc/tests/contract.rs`) returned once the client connected, and its server
  thread accepted whenever it was scheduled. `clean_end_is_final` and
  `truncated_frame_is_not_clean` write and close their client at once, so the accept usually came
  after the close. On macOS the listener skips a peer that is gone by its accept (Tokio's
  `peer_cred` asks XNU for `LOCAL_PEEREPID`, answered only for a live peer: `server.rs`'s
  `accept_with`, documented and pinned by IDX-12's
  `server::tests::should_accept_the_next_peer_when_the_credentials_of_a_gone_peer_fail`) and
  waits for the next peer, which never comes; the suite's `server_next` was a `blocking_recv`
  with no bound, so the test waited for ever. Linux keeps a gone peer's credentials and serves it,
  so it never showed there. **Not a product bug:** the daemon answers nothing before a peer's
  handshake, a call the proxy awaits, so a peer gone before its accept could never take an answer
  and dropping it loses nothing observable; the uid check (the backstop of the `0700` directory)
  stays as it is, and no daemon, socket or lock decision changes (ADR 0007: no model change).
  **Ruled out by reading and by test:** the socket buffers (macOS's 8 KiB): the server reads ahead
  on its own thread in every case, keeps reading after an oversized frame, and the whole suite
  passed on Linux with both ends' buffers set to 2 KiB (the kernel's floor, 4608 bytes; measured
  once, by hand, on a scratch change not kept); the
  close and EOF paths of `server_close_is_eof` and `lost_framing_ends` end the server thread
  before its join.
- **The fix (tests only):** `open` lets the server accept and waits for the accept before a case
  runs; the harness answers the uid lookup as XNU does on every platform (a peer hung up at its
  accept, `POLLHUP` on a poll of no events, is skipped); every wait is bounded at 20 s without a
  clock or a sleep (each one `poll(2)` on the socket, or on a `Bell` the server thread rings with
  every event it posts: the server's reads, the client's sends, receives and raw writes, the
  accept, the join); and each case is a test of its own, `<case>::should_pass_when_the_carrier_is_the_unix_socket`, through
  `jfl_testkit::contracts::endpoint::check_case` and `case_names` (a list that drifts from the
  suite fails `should_run_every_case_of_the_endpoint_contract_when_the_carrier_is_the_unix_socket`).
  The fake and the eleven broken carriers keep running every case through `check`.
- **Reuse considered:** the crate's `Bell` and `poll(2)`; no new dependency.
- **Left (the review's LOW not taken):** a DEBUG `peer_skipped` event (its error kind a field)
  where `Listener::accept` skips a peer whose credentials cannot be read: no crate of the
  workspace depends on `tracing` yet, and the first such dependency (with its `architecture.toml`
  and `deny.toml` entries and the subscriber IDX-12b left to come) is a change of its own.
- **Speed:** no bench metric applies (ADR 0031): tests only.
- **Accept:**
  - [x] the macOS order forced on Linux: with the accept after the case's first steps and the XNU lookup, `clean_end_is_final` and `truncated_frame_is_not_clean` lose everything their client sent, every time, and fail at once naming their case (`tests/contract.rs::should_lose_the_cases_that_close_first_when_the_accept_comes_after_them`, Linux only: the `AtTheFirstRead` order is a cfg item, so no other target builds it); the old order (the accept not awaited) with the XNU lookup failed both in 9 runs of 10 (measured once, by hand, on a scratch change not kept)
  - [x] each case a test of its own against the socket, the list checked against the suite's; the fake runs each case by name (`contracts::endpoint::tests`)
  - [x] the affected tests repeated under load (4 CPU hogs): `tests/contract.rs` 50 runs, no failure; `just check` green
  - [ ] (owner) `macos.yml` green after landing
- **Impact:** `jfl-testkit` (`contracts::endpoint::check_case`, `case_names`, `open`'s doc);
  `jfl-adapter-ipc`'s tests (`tests/contract.rs` rewritten around bounded waits, `plenty` moved
  to `tests/endpoint.rs`, its only user).

#### FND-20: The architecture tests refuse a tree they were not built from
- **Depends on:** FND-08. **Model:** standard. **Size:** S. **Parallel with:** any.
- **Cites:** fnd §3; ver §13; IDX-53's review.
- **Why:** `tools/jfl-architecture`'s tests find the repository by the `CARGO_MANIFEST_DIR` they were compiled with. When two worktrees share a target directory, Cargo may take the program that
  the other one built, and the stage then judges the other tree: one gate failed so on a file its commit does not have, and could as well have passed.
- **Seen again (2026-12-25), both halves:**
  - **the gate:** a landing's worktree built the test programs in a target directory that a lane then used again. Cargo built nothing (0.07 s), and four
    architecture tests failed on files "missing" at the landing's path, which was deleted by then.
  - **a bench:** two worktrees with one target directory overwrote each other's bench program, and a comparison of before and after ran one build twice, with no sign of it.
- **Decided:** the program compares the checkout around the directory it is started in with the one compiled into it, and refuses, naming both. Cargo
  and nextest start tests and benches in their package's directory, so this sees what the runtime `CARGO_MANIFEST_DIR` would. It also sees a bench program started by its path, where
  cargo sets nothing. It compares the library that holds the check too, since cargo may link another worktree's library into this one's program.
- **Where:** all of `jfl-architecture`'s tests, xtask's integration tests, the tests of `jfl-conformance`, `jfl-cli` and `jfl-composition` that read the
  repository, and the eight benches of `jfl-composition`. Three copies of one short function, since `jfl-architecture`, xtask and `jfl-testkit` may not depend on each other.
- **Not covered:** xtask's unit tests, the goldens of `jfl-lang-java` and `jfl-adapter-java`, the fixtures of `jfl-eval` and `jfl-bench`, the other crates' benches, and the
  `jfl` that `jfl-bench` runs; nor any other library linked in from the other tree. A target directory per worktree (fnd §11.2) is still the rule.
- **Reuse considered:** the standard library only; no new dependency, no new grant.
- **Accept:**
  - [x] a test program run for another worktree fails, naming both paths (`tests/architecture.rs` and xtask's `tests/versions.rs`,
    `should_fail_and_name_both_trees_when_the_program_is_run_for_another_worktree`; by hand with two worktrees and one target directory, the other one there and gone)
  - [x] so does a bench program of `jfl-composition`, started by cargo or by its path (`queries`, by hand)
  - [x] a right run is never refused: a fresh worktree in a used target directory, as `land.sh` makes one, builds its own and passes; `just` starts
    everything in its justfile's checkout, `ci-parity` and the jobs of `bench.yml` with it
- **Impact:** the gate and the benches, where worktrees share a target directory.

#### FND-21: A version of what is kept is a card's id, never a number
- **Depends on:** IDX-08. **Model:** standard. **Size:** S. **Parallel with:** any (it touches every file that has such a version).
- **Cites:** fnd §6; plan §5.4, §6.6; ADR 0002.
- **Why:** LSP-22 and IDX-62 both raised `NAMES_VERSION` from 8 to 9. The two lines were the same, so git merged them, and two readings would have shared one key: a daemon would have
  taken the names that the other build had read, with a wrong `complete=true` as the worst of it. It was seen by eye.
- **What is of that kind** (whatever a key or a kept file reads):
  - in the `SyntaxKey`: `NAMES_VERSION`, `SUMMARISER_VERSION`, and the encoding of the key itself. The names of the readings (`Reading::key_name`) are words, and conflict by themselves;
  - in the other keys: the encodings of `EnvironmentKey`, `SemanticKey` and the declaration API's digest (none is stored yet);
  - the summary store's `FORMAT_VERSION`;
  - contracts, not keys, with the same fault: `PROTOCOL_VERSION` and `SCHEMA_VERSION`.
- **Not of that kind:** `ORCHARD_VERSION` (`Cargo.lock` decides it, and one number is one grammar); the processor table (read when a question is asked, kept nowhere); versions of other programs' formats
  (hyperfine's, Harbor's). Left as they are: the report schemas of `jfl-eval` and `jfl-bench`, which are 1, share no store, and are read by one program at a time.
- **Decided:** the version *is* the id: `RaisedBy::card("LSP-22")`. The inputs of a key have that type, so a new reader cannot be written with a number, and an id of another shape does not compile. No check of
  the gate is needed, and no pin moves. The two contracts are compared as numbers and stay so; each has a history in its documentation, a line per raise with its card, and a test holds that the last line is the version.
- **Tried in git 2.43**, each as merge, rebase and cherry-pick, in both orders, with another file changed beside it: a number raised by both is silent in all six; the id conflicts in all six, and so does the history's line.
  `land.sh` cherry-picks and refuses every conflict but `Cargo.lock` and the ADR index.
- **Considered:**
  - the number with the card in a comment on its line: conflicts as well, but a raise that leaves the comment is silent in all six, and no test of one tree can see it. It also needs a rule that knows which constants to look for;
  - a digest of the reader's source in the key: no raise to forget. But somebody lists the modules it calls, a missing one is as silent as today, and a reworded comment reads every file again.
- **Not covered:** a change of a reader with no raise at all; a new kind of kept file whose author gives it a number (fnd §6 says not to; review reads it).
- **Reuse considered:** the standard library only; no new dependency.
- **Accept:**
  - [x] `raised::tests::should_take_an_id_only_when_it_has_the_shape_of_a_card_s`, `…::should_give_another_code_when_the_id_is_another`
  - [x] the keys differ when only the id does: `keys::tests::should_change_each_key_when_any_of_its_inputs_changes`
  - [x] a number in place of an id, and an id of another shape, do not compile (by hand: E0308 and E0080)
  - [x] a protocol or schema version raised without its line fails: `version::tests::should_end_in_this_version_and_its_card_when_a_history_is_read` (planted)
  - [x] runs on the bench corpus, against 24a3b02 on one machine: `just bench jfl-instructions small`: `index` +0.00 %, `open` +0.01 %, `walk` +0.02 %, `name_tables` -0.18 %, and the four requests 0.9 to 3.3 % fewer
    (nothing they run was changed on purpose; the other keys are the likely cause, not looked into). `just bench-store small`: entries of the same size, all 1,813 read back equal; its times differ by more than one run can tell
- **Impact:** every daemon indexes its worktrees once more: all keys and the store's marker change. No protocol change.

#### FND-22: The field-test kit beside a worktree that Git is still adding
- **Depends on:** EVAL-13. **Model:** standard. **Size:** S. **Parallel with:** any.
- **Cites:** ver §2; plan §4.2.
- **Why:** `test_should_remove_what_it_made_when_it_is_stopped_in_the_edits` failed now and then: its `git worktree list` exited 128. `git worktree add` creates `.git/worktrees/<name>/commondir` and then writes it, and
  in between whatever reads the list of worktrees dies with `fatal: failed to read .git/worktrees/<name>/commondir: Success`: `worktree list`, `add` and `remove`, and `rev-list --all` (Git 2.43).
- **What it showed in the kit,** which runs where agents add worktrees:
  - its first list or its `worktree add` could fail for another's half-made entry, and a failed removal and list left its own worktree there without a word;
  - stopped while Git added its worktree, it killed Git. Killed in that moment Git leaves the empty `commondir` for good, and those commands fail in the repository until someone deletes the entry; `worktree prune` does not, as it is locked. On SIGTERM Git removes
    what it made;
  - a worktree still being added was taken for one to check, and the probe ended where Git could not open it yet.
- **Decided:** the kit asks again, for ten seconds, on that message alone. It stops Git and Git's children with SIGTERM and waits. A signal that comes before `Popen` has returned waits until there is a process to stop. A list that cannot be
  read counts as a worktree left. A worktree with Git's lock `initializing` is not checked; a Git that speaks another language writes that word in it, and such a worktree is still taken.
- **Not covered:** a probe or a Git that is itself killed with SIGKILL.
- **Reuse considered:** the standard library only; the kit has no dependency.
- **Accept:** (`tools/field-test/test_jfl_probe.py`)
  - [x] each list, add and removal meets a half-made entry once: `test_should_finish_when_each_look_at_the_worktrees_meets_one_half_added`
  - [x] stopped in that moment, and as Git starts: `test_should_leave_no_half_added_worktree_when_it_is_stopped_while_git_adds_one`, `…_when_the_stop_comes_as_git_starts`
  - [x] `test_should_leave_out_a_worktree_when_git_is_still_adding_it`, `test_should_say_how_to_remove_the_worktree_when_the_list_cannot_be_read`
  - [x] by hand, with Git itself held between the creation and the write (`strace` delays the write): the old test fails; the old probe, stopped there, leaves a repository in which `git worktree list` fails, 3 of 3, and the new one none of 3
  - [x] eight planted faults are caught; 112 runs of the whole self-test, eight at a time on four CPUs, pass
- **Impact:** the kit only. `jfl` runs no `git worktree` command and reads no other worktree's entry.

#### FND-23: The gate on GitHub before `main` moves
- **Depends on:** FND-05, BENCH-04, PREC-02. **Model:** strong. **Size:** M. **Parallel with:** none in the gate's files.
- **Cites:** ADR 0050; fnd §3.6, §7, §10.2; `sdlc.md` §5.
- **Why:** a landing held the machine for 25 minutes and then GitHub ran the same checks and more, in nine: on b2c9922 CI took 6 min 24 s, the benchmarks 8 min 33 s and CodeQL 8 min 51 s, side by side. The owner, 2026-12-29: "Yes, run the full
  checks on GitHub first".
- **Decided:**
  - `land.sh` pushes the merged commit to `candidate/<n>` and moves `main` to it when it is green. The verdict is `xtask candidate verdict` of the checkout that lands: an allowlist of workflows and jobs, by commit id, over the last attempt of the
    runs that this push started. What it does not find is waited for, for an hour, and then refused.
  - The secrets scan runs before that push, with the landing checkout's script: the branch is public.
  - What a commit may change without `--allow-gate-change` is a list in the checkout that lands: `src`, `tests` and the data of the production crates, `plugin/`, and prose below `doc/`. Every other path is named. Naming the judges instead was tried first and
    missed most of them (the review: `justfile`, a precision pin, one line of xtask).
  - No branch is deleted: the first trial (2026-12-30) was refused as it should, but the machine that lands may not delete one. So the branches have numbers, one that landed serves the next, and what did not land leaves one, which is named.
  - Every call over the network has a deadline, and the hour is one of real time.
  - A push to `main` starts no gate. The history is stored from the candidate's report, found by commit id. CodeQL runs again there, since code scanning keeps its alerts from `main`'s analysis. Weekly runs on `main` keep the caches, which no
    candidate writes; a workflow that is called for that alone would have had to pass on the right to write.
  - The DCO job takes a branch's first push as what `origin/main` lacks.
- **Not covered:** an alert of CodeQL's does not fail its run, and the token of the machine that lands may not read alerts. A job of the right name whose steps do nothing (`ARCH-ci-lockstep` and review). A `land.sh` that is killed outright leaves its
  runs behind.
- **Reuse considered:** GitHub's merge queue (an organisation's repository and pull requests only); `gh run watch` (GraphQL and a run at a time, and it knows nothing of a run that is missing). `serde_json` for xtask, in the graph already.
- **Accept:** (`tools/jfl-architecture/tests/land_scripts.rs`, module `github`, against a bare origin and a stand-in for `gh`; `tools/xtask/src/candidate.rs`)
  - [x] green moves `main` to the very commit; red, skipped, cancelled, missing, another commit's, a dispatch's, a pull request's and a fork's do not, nor does the limit without an answer; a call that hangs has an end
  - [x] the failing job is named and its log kept; an interrupt cancels its own runs and no other, also while a call hangs
  - [x] a branch whose candidate landed serves the next, one that did not land is left and named; a commit that was pushed before, and a branch that another landing took, are refused
  - [x] `main` moves while it waits, and between the last look and the push: once again, on the new base; a push whose answer was lost has landed
  - [x] a secret is pushed nowhere; what is not on the list, or was moved off it, is refused without the flag; after `--local` CI and the benchmarks are started, or the commands printed
  - [x] the lists equal the jobs of the workflow files, and the workflows that a candidate starts
  - [ ] a trial on GitHub, by the orchestrator: a candidate that is green, and one that is red
- **Impact:** the gate, CI and landing. Nothing in `jfl`.

#### FND-24: The gate costs less time and less disk
- **Depends on:** FND-23. **Model:** strong. **Size:** L, in small commits. **Parallel with:** none in the gate's files.
- **Cites:** ADR 0050, ADR 0035; fnd §3.6, §7, §9; ver §2; `sdlc.md` §5.
- **Why:** checking a change takes longer than making it. Before: a landing took 1,599 s with other work beside it
  and 907 s alone; the first through GitHub took 665 s.
- **To do,** each measured before and after, and no test name lost but those a commit names:
  - [x] a landing that is stopped, or whose push has no answer, says of `main` and of its candidate only what it knows
  - [ ] the time of every stage, and of `land.sh`'s own steps, slowest first
  - [ ] each architecture test runs once: every test binary belongs to exactly one stage
  - [ ] less debug information in development and test builds, in one pinned form; a panic still names file and line
  - [ ] what two stages build alike is built once
  - [ ] the local gate builds in a warm tree at a fixed path; it is cleaned by a flag, and by itself when the lock file, the
    toolchain or the gate's configuration changed
  - [ ] too little free disk is refused with how much is missing, and a warm target directory has an upper bound
  - [ ] the slowest tests of the gate are faster and still catch what they caught
  - [ ] GitHub: the tests in two parts, and what the longest jobs wait for; a result of a check is never cached
  - [ ] a compiler cache for the lanes, if it saves a quarter of the build time
- **Reuse considered:** cargo-nextest's partitions and timings; sccache, by trial. Nothing new in the first commit.
- **Impact:** the gate, CI and landing. Nothing in `jfl`.

### Lane XT: port mayfly's `xtask`, piece by piece

ADR 0035 (the owner, 2026-11-17) supersedes ADR 0030: `tools/xtask` with a `cargo xtask` surface
replaces the justfile, mise and the shell scripts **one piece per card**. External tools stay and
xtask runs them: cargo-deny, gitleaks, zizmor, actionlint, shellcheck, hyperfine, cargo-nextest
and Quint, and the others the gate uses today until a card decides. Tool versions go in
`tools/versions.toml` with `cargo xtask doctor` (ADR 0011). Rules for every XT card:

- **Nothing stops running.** Each card lists the stages, scripts and tests it moves; every
  negative test, every `scripts/test-*.sh` case and FND-09's negative tests for what it moves
  are its acceptance criteria, ported as Rust tests that fail before the fix they pin. A stage is
  never dropped and re-added later.
- **The gate stays pinned** (fnd §3.6): when a script's logic moves into xtask, its line in
  `.config/gate.sha256` moves to the xtask source that replaces it, in the same commit.
- **Cite the mayfly module** each piece starts from, and say what was adapted. Reuse considered:
  mayfly's `tools/xtask` (itself ported from site-preview and hardened by review rounds).
- `.claude/` (hooks, settings) belongs to the orchestrator: a card that changes what a hook or
  the allow list must call reports the change rather than making it.
- Later, not scheduled: the parts shared with mayfly and site-preview move into a separate
  project that the three repositories depend on.

#### XT-01: Scaffold `tools/xtask` and port the gate composition
- **Depends on:** FND-08, FND-09. **Model:** deep. **Size:** M. **Parallel with:** FND-10, the EVAL lane.
- **Cites:** fnd §2.4, §3.3, §3.6, §9; ADR 0035; mayfly `tools/xtask` (`cli`, `process`, `repo` preflight, `catalog`, `check`, `quick`).
- `tools/xtask` as a tool-only crate (`members`, its `architecture.toml` row and grants, `deny.toml`
  and `clippy.toml` entries in the same commit). One `.cargo/config.toml` holding exactly
  `[alias] xtask = "run --locked -p xtask --"`, admitted by FND-08's N1 rule as a pinned shape (the
  only cargo configuration file allowed; any other key or file still fails). `cargo xtask check`,
  `quick`, `check-only <stage>…` and `list [--json]`: the stage catalog, its order and the
  `_preflight` refusals in Rust, each stage still running the same tool command its `just` recipe
  runs today. `just check`, `quick` and `check-only` become one-line delegations to `cargo xtask`,
  so CI, `land.sh` and the Stop hook keep working unchanged. `ARCH-gate-config` pins the xtask
  composition sources; `ARCH-ci-lockstep` reads the catalog from `cargo xtask list --json`. The
  gate's shape checks move in with the composition, FND-09's `scripts/tool-config-check.sh` (and
  its self-test `scripts/test-tool-config.sh`) among them.
- **Accept:**
  - [ ] `cargo xtask list --json` names exactly the stages `just check` ran before this card, in the same order (a test against the catalog frozen in this commit)
  - [ ] every `_preflight` negative case (`RUSTC_WRAPPER`, `RUSTFLAGS` beyond `-D warnings`, `CLIPPY_CONF_DIR`, `RUSTC_BOOTSTRAP`, `CARGO_UNSTABLE_*`, a cargo configuration file other than the alias, N1's unicode-escaped forms) and FND-09's negative tests pass against `cargo xtask`
  - [ ] an edited xtask composition source without its `.config/gate.sha256` line fails `ARCH-gate-config`
  - [ ] FND-09's tool-configuration shape check (`scripts/tool-config-check.sh`) runs as an xtask stage; every negative case of `scripts/test-tool-config.sh` is a Rust test that fails before the check and passes after, and both scripts are removed with their pins moved
  - [ ] `cargo xtask check` and `just check` are green; `ci.yml` is unchanged and green
- **Deviation (orchestrator, 2026-11-17): alias deferred: needs the G2 rule to admit one pinned
  shape, landed by hand per sdlc step 5.** FND-09's G2 rule refuses any cargo configuration file
  at any depth (cargo configuration is a code-execution vector), and `land.sh` runs main's own
  copy of that check, so a commit adding `.cargo/config.toml` cannot land through it. XT-01 adds
  none: the gate recipes delegate to `bash scripts/xtask.sh <args>`, which builds xtask from
  outside the tree (where the tree's cargo configuration does not apply, a `runner` included) and
  runs it; `cargo run --locked -q -p xtask -- <args>` stands for `cargo xtask` meanwhile. The
  preflight case "a cargo configuration file other than the alias" is today "any cargo
  configuration file". The alias itself is a follow-up on XT-08's card.
- **Impact:** none (tooling); dependency graph (a new tool crate).

#### XT-02: Tool pins: `tools/versions.toml`, `cargo xtask doctor`, `install-tools`
- **Depends on:** XT-01. **Model:** standard. **Size:** M. **Parallel with:** the EVAL lane.
- **Cites:** fnd §8; ADR 0011, ADR 0035; mayfly `tools/xtask` (`tools`: doctor, install-tools, versions).
- `tools/versions.toml`: every tool `mise.toml` pins today, with its version and, per platform,
  the release URL and SHA-256 (the values `mise.lock` holds); `cargo xtask install-tools` downloads
  into a cache directory outside the repository and refuses a checksum mismatch; `cargo xtask
  doctor` fails closed on a missing or wrong tool, naming it and the fix; the stages run tools from
  that directory. mise stays installed and in CI until XT-08; a test fails when `versions.toml`
  and `mise.lock` disagree.
- **Accept:**
  - [ ] `doctor` names a missing tool and a wrong version (fixtures); `install-tools` refuses a tampered archive
  - [ ] FND-08's N6 cases (no other mise configuration, tools run from their install directories) hold for both paths
  - [ ] the network facts of fnd §8 hold: every download is a GitHub release asset or a crates.io file, never `api.github.com`
  - [ ] the XT-01 review's LOWs, carried here:
    - **PATH:** `scripts/xtask.sh` builds xtask with the pinned toolchain's own `cargo` (and finds rustup from the pinned install, not from the caller's PATH), so a `cargo` or `rustup` earlier on PATH cannot build or replace it; a planted one fails a test
    - **a shared target directory:** the landing check builds xtask into a target directory the gate never shares, or verifies the binary it runs against cargo's own `deps/xtask-<hash>` artifact, so code a gated tree runs cannot leave a binary the next land's trusted `check_tree` executes; a planted binary fails a test
- **Impact:** none (tooling).

#### XT-03: Security and workflow stages into xtask
- **Depends on:** XT-02. **Model:** standard. **Size:** M. **Parallel with:** the EVAL lane.
- **Cites:** fnd §7.3, §7.4; ADR 0004, ADR 0035; mayfly `tools/xtask` (`security`, `action_pins`).
- `secrets`, the generated `.gitleaks.toml` check and `workflows` become xtask stages and
  subcommands that run gitleaks, actionlint, shellcheck, zizmor and pinact;
  `scripts/secrets-check.sh`, `scripts/gitleaks-config.sh` and `scripts/workflows-check.sh` are
  removed with their pins moved. `SECURITY.md` names the new command. (`private-names` is not
  ported: FND-11 removed it on the owner's order.)
- **Accept:**
  - [ ] every case of `scripts/test-secrets.sh` and `scripts/test-workflows.sh` is a Rust test and passes; FND-04's fixtures and FND-08's N5 case still fail their stages
  - [ ] FND-09's negative tests for these stages pass against xtask
  - [ ] the XT-02 review's findings, carried here (these stages are the first to run more tools from xtask's cache):
    - **Z1:** a tool on the stages' PATH is the pinned one: either the preflight refuses a non-default `MISE_DATA_DIR`, `XDG_DATA_HOME` or `XDG_CACHE_HOME`, or xtask verifies each cached tool's SHA-256 against `tools/versions.toml` before it puts the cache on the stages' PATH; a planted fake `cargo-nextest` in the cache (which made three stages pass in the review) fails a test
    - **Z2:** the `land-xtask` cache (`$XDG_CACHE_HOME/jfastlsp/land-xtask`) stays writable by code the gate runs as the same user: XT-02 keeps it apart from the gate's target directory, which does not close that hole, and this card does not claim it closed (XT-05, which moves landing into xtask, takes it up)
    - **Z3:** `install-tools` re-verifies an existing install by its digest instead of trusting that it is there; a tampered installed binary is reinstalled or refused (test)
  - [ ] the LOWs of FND-09's adversarial review, carried into the port:
    - **M1:** the suppression allowlist has one source: one data file that both the workflows stage and `ARCH-workflow-yaml` read, or a single `allowed_suppressions` definition whose opener is enforced to occur exactly once; a decoy list fails (test)
    - **L1:** the gitleaks policy generator's regex-rewrite structural check has committed tests (the implementer's probes plus a rewrite inside `\Q…\E`, inside `(?…)` and inside `\p`/`\x` escape arguments), and the `\Q…\E` refusal is kept
    - **L2:** the binary-skip detection reads gitleaks' structured output, or compares the files scanned with the files written, never console text; a planted skip fails (test)
    - **L3:** a heredoc or string line containing `# shellcheck ` is still refused (it fails closed today), and the message tells the author to reword it; a test pins both
    - composite actions (`.github/actions/*/action.yml`), whose `run:` scripts actionlint does not shellcheck, have their decoded `run:` scripts shellchecked by xtask; a planted SC2086 in one fails
    - **H3:** the docs and the stage's output say that secrets in encodings other than the listed archive and compression formats (zlib, lz4, brotli and the like) are out of scope
- **Impact:** none (tooling).

#### XT-04: Clippy lists, ADR index and DCO into xtask
- **Depends on:** XT-03. **Model:** standard. **Size:** S. **Parallel with:** the EVAL lane.
- **Cites:** fnd §2.4, §10.3; ADR 0001, ADR 0035; mayfly `tools/xtask` (`adr`).
- `cargo xtask clippy-lists`, `adr new <title>`, `adr index [sort]` and `dco <range>` replace
  `scripts/clippy-lists.sh`, `adrs`, `scripts/adr-index.sh` and `scripts/dco-check.sh`; the `docs`
  stage and `ci.yml`'s `dco` job call them.
- **Accept:**
  - [ ] every case of `scripts/test-clippy-lists.sh` and the `adr_index` and DCO cases of `land_scripts.rs` pass against xtask
  - [ ] `cargo xtask adr new "Test"` in a scratch copy writes the next Nygard record with the index row
- **Follow-up (FND-13):** since XT-01 every `just` call builds xtask while the justfile parses
  (`mise_bins`' `shell()`), so a recipe that runs no xtask (`dco-event`, `workflows-verify`) still
  needs the toolchain and a build. just's `set lazy` skips an unused variable but still evaluates
  an `export`ed one, so avoiding the build means moving the `PATH` export into the recipes that run
  pinned tools: not cheap, and once this card and XT-03 move DCO and the security stages into xtask
  those jobs run xtask anyway. Not worth doing before XT-08 removes the justfile.
- **Impact:** none (tooling).

#### XT-05: `cargo xtask land` replaces `scripts/land.sh`
- **Depends on:** XT-04. **Model:** deep. **Size:** M. **Parallel with:** the EVAL lane.
- **Cites:** fnd §10.2; ADR 0002, ADR 0018 (amended 2026-11-17), ADR 0035; mayfly `tools/xtask` (`land`).
- `cargo xtask land <sha>… [--no-push]` does what `land.sh` does today: refuse a dirty checkout,
  fetch, a worktree at `origin/main`, cherry-pick, sign-off and signature checks, resolve only
  `Cargo.lock` and the ADR index, the gate on the merged tree, push only on green, one retry after
  a non-fast-forward. It stays the only pusher: the report asks the orchestrator to allow
  `cargo xtask land` in `.claude/settings.json`, where the `git push` deny stays.
- **Accept:**
  - [ ] every `land_scripts.rs` case (clean land, dirty checkout, non-lockfile conflict naming the files, a red gate moves nothing, the retry, the signature and sign-off refusals) passes against `cargo xtask land`
  - [ ] `scripts/land.sh` removed; `sdlc.md` and fnd §10.2 name the new command
- **Impact:** none (tooling).

#### XT-06: The architecture checks move into `cargo xtask architecture`
- **Depends on:** XT-05. **Model:** deep. **Size:** M. **Parallel with:** the EVAL lane.
- **Cites:** fnd §3.1–§3.6; ADR 0010, ADR 0035; mayfly `tools/xtask` (the architecture checker's policy, inventory, graph and external layers).
- `jfl-architecture`'s rules, its negative fixture workspaces, its meta-test (every rule of fnd
  §3.3 has a negative case), the clippy-list model, the source scan and lexer, the lockstep and
  `ARCH-gate-config` move into xtask as `cargo xtask architecture`; `tools/jfl-architecture` is
  removed; fnd §3 names the new home.
- **Accept:**
  - [ ] every rule id keeps its negative case and fails it with its id and path; the meta-test passes
  - [ ] the `architecture` stage runs `cargo xtask architecture`; the tree is green
- **Impact:** none (tooling).

#### XT-07: Bench and fetch scripts into xtask
- **Depends on:** XT-06. **Model:** standard. **Size:** S. **Parallel with:** the EVAL lane.
- **Cites:** fnd §9; ADR 0031, ADR 0035.
- `scripts/bench-corpus.sh` and `scripts/jdtls-fetch.sh` (the bench's jdtls arm's pinned fetch)
  become `cargo xtask bench-corpus` and `cargo xtask jdtls-fetch`; hyperfine stays the timing tool `jfl-bench` drives.
- **Accept:**
  - [ ] every case of `scripts/test-bench-corpus.sh` and `scripts/test-jdtls-fetch.sh` passes against xtask
  - [ ] `doc/bench/README.md` and `doc/bench-corpus.md` name the new commands
- **Impact:** none (tooling).

#### XT-08: Remove just and mise
- **Depends on:** XT-07. **Model:** standard. **Size:** M. **Parallel with:** the EVAL lane.
- **Cites:** fnd §7.2, §8, §9; ADR 0018, ADR 0035; [`required-checks.md`](required-checks.md).
- The `cargo xtask` alias deferred from XT-01: alias deferred: needs the G2 rule to admit one
  pinned shape, landed by hand per sdlc step 5 (one `.cargo/config.toml` holding exactly
  `[alias] xtask = "run --locked -p xtask --"`, admitted by `tool-config`, the preflight and
  `ARCH-gate-config` as a pinned shape; the launcher `scripts/xtask.sh` stays the way the gate
  builds xtask, since `cargo run` under the tree's configuration would honour a `runner`). Until
  then the commands below read `bash scripts/xtask.sh`.
- Every `ci.yml` job calls `cargo xtask check-only <stage>…` and installs tools with
  `cargo xtask install-tools` (cached), not `jdx/mise-action`; the `justfile`, `mise.toml`,
  `mise.lock` and `scripts/bootstrap-tools.sh` are removed; `ARCH-ci-lockstep` and
  `ARCH-gate-config` read only xtask. `CLAUDE.md`, `README.md`, `CONTRIBUTING.md`, fnd §8 and §9,
  `sdlc.md` and `required-checks.md` name `cargo xtask`; the report lists the hook and allow-list
  changes the orchestrator makes in `.claude/` (SessionStart, Stop, `Bash(just *)`, `Bash(mise *)`).
- **Quint without mise (added by FORMAL-01, the review's W2):** `install-tools` installs Quint
  (`kind = "npm"`) itself, from the locked graph in `.mise/locks/` (or its successor), with
  lifecycle scripts disabled (`protobufjs` declares a `postinstall`), and a test shows Quint's
  `typecheck`, `test` and `run` work without them; each job installs only the tools it runs, the
  JDK and Apalache only in `formal.yml`, as `install_args` does now.
- **Accept:**
  - [ ] every stage of the catalog frozen in XT-01 still runs in `cargo xtask check` and in CI (the catalog test passes)
  - [ ] no workflow, script or doc command table names `just` or `mise`
  - [ ] `cargo xtask check` and every CI job green; `Required` green
- **Impact:** CI topology; tooling.

### Lane BENCH: benchmarks from the start

Speed is the product's primary value (plan §1.1), so measurement starts with the workspace, on
real public Gradle Java repositories pinned at fixed commits, beside the rest of FND and phase 0
(ADR 0031). From M1 on, a tracked metric that regresses by more than 10 % fails the
`bench-gate` job of `bench.yml`, run on one fixed runner class (fnd §9). No Gradle build and no
jdtls import of a corpus repository runs in the cloud sandbox: those runs are `bench.yml`
dispatch jobs or `(owner)` items.

#### BENCH-01: Benchmark corpus: pinned real repositories and the fetch script
- **Depends on:** FND-01. **Model:** standard. **Size:** S. **Parallel with:** FND-02.
- **Cites:** plan §1.7, §8; ver §4, §10; ADR 0004, ADR 0031.
- `doc/bench-corpus.md` (written in BOOT-01 from the E1 spike) lists the corpus: small
  junit-framework, medium spring-framework with kafka as the huge-file variant, large
  elasticsearch, and gradle/gradle as the permissive large fallback, each at a fixed commit.
  `just bench-corpus [size]` (`scripts/bench-corpus.sh`): fetch each repository at its commit
  (shallow) into a cache directory outside the repository (`$XDG_CACHE_HOME/jfastlsp/bench-corpus`
  by default, a recipe parameter to override), verify the commit and the `.java` file count, a
  no-op when cached; and a helper that adds N linked worktrees under the checkout's
  `.claude/worktrees/` for multi-worktree runs. Nothing from the corpus is committed;
  elasticsearch (SSPL, Elastic License 2.0 or AGPL-3.0) is cloned at bench time only and no
  fixture, snippet or position file is ever derived from it.
- **Reuse considered:** `git fetch --depth 1 <sha>`; Multi-SWE-bench images (built for
  evaluation, not benchmarks); git-annex or DVC (nothing to version but pins).
- **Accept:**
  - [x] `just bench-corpus small` fetches and verifies into an empty cache, and is a no-op on the second run; a wrong commit fails verification
  - [x] the file counts match `doc/bench-corpus.md`; `git status` is clean after a fetch
  - [x] the helper creates 10 linked worktrees of the small repository
- **Impact:** none (tooling).

#### BENCH-02: Bench harness: `jfl-bench`, hyperfine, divan, the `rg` floor
- **Depends on:** BENCH-01, FND-02. **Model:** standard. **Size:** M. **Parallel with:** FND-03.
- **Cites:** plan §1.7; ver §10; fnd §2.7, §8, §9; ADR 0031.
- `tools/jfl-bench` (tool only, independent; grants per fnd §2.4), seeded from the archived E1
  spike in `spikes/e1-parse/` (its `parse-spike/` harness: an `ignore` walk, a rayon pool with one
  tree-sitter parser per thread, read, blake3, parse and declaration-extract stages timed
  separately, cold runs after dropping the page cache, warm runs as the median of three; its
  `bench.sh`, `floors.sh` and `summarize.py` drivers), rewritten under the workspace's rules.
  Only what has a subject now: suites as TOML (corpus size, operation, query positions picked by
  seed from the corpus); a hyperfine runner (hyperfine and ripgrep pinned by mise) for commands
  end to end; RSS sampling (peak and steady); the `rg-floor` suite (`rg` answering name queries
  over the corpus) and the `e1` parse suite; JSON results with machine facts (CPU, RAM, OS, disk,
  toolchain, tool versions, commit) in the format github-action-benchmark reads
  (`customSmallerIsBetter`), each metric the median of N runs; `just bench [suite] [corpus]`,
  which reports and never gates; the in-process convention for product crates
  (`crates/*/benches/` with divan, criterion where a statistical comparison matters) written in
  `doc/bench/README.md`. Freshness lag and the 1/3/10-worktree marginal cost need a product:
  they arrive with LSP-06 (M1) for `jfl` and with E4 (EVAL-06) for jdtls.
- **Reuse considered:** hyperfine, divan, criterion, github-action-benchmark's JSON; a bespoke
  timer was rejected.
- **Accept:**
  - [x] `just bench rg-floor small` writes JSON with machine facts and p50 and p95 per query
  - [x] `just bench e1 small` reproduces the spike's junit-framework row of `doc/bench-corpus.md` within the noise band the report states (same machine class), or the commit body says why not
  - [x] two runs on the same machine agree within that noise band
  - [x] the JSON is accepted by the history tool's format (a test against its schema or examples)
  - [x] `jfl-bench` imports no production crate
- **Impact:** none (tooling).

#### BENCH-03: Comparison arms and the first baseline
- **Depends on:** BENCH-02, EVAL-11. **Model:** standard. **Size:** M. **Parallel with:** FND-06.
- **Cites:** plan §1.3, §1.7, §9.2; ver §10; ADR 0028, ADR 0031.
- Arms in `jfl-bench`: jdtls behind our proxy (`jfl-jdtls`, EVAL-11; since FND-12 stock jdtls, started by the arm itself) driven over LSP
  (definition, references, workspace symbol, hover, `initialize`), kmp-lsp at a pinned commit, and
  the `rg` floor. In the sandbox the jdtls arm runs only on the synthetic multi-module fixture with
  `java.import.gradle.enabled=false` and `java.import.maven.enabled=false` (a jdtls import runs the
  project's build); kmp-lsp and `rg` run on the small and medium corpus where they need no build.
  The jdtls arm on the corpus is a `bench.yml` dispatch job (BENCH-04 adds it) or an `(owner)`
  run. `doc/bench/baseline.md`: the numbers with machine facts and, per §1.7 target, a
  recommendation to confirm or correct it.
- **The incremental suite** (the owner asked whether incremental indexing is feasible; speed is
  the point of the project), on medium (spring-framework) and lombok (fineract):
  - the time from one disk edit until a published generation answers;
  - a branch switch and a rebase between pinned commits;
  - a change to a widely used type: how many files re-resolve (the fan-out) and the time;
  - the cost of updating the references postings;
  - a warm reopen.

  Until IDX exists the suite measures the syntax-tier proxies (re-hash, `git diff` between the
  pinned commits, re-parse of the changed set) and the report says so per row; each full metric
  turns on with the task that makes it measurable (IDX-09 freshness and generations, IDX-11
  postings, SEM-01/SEM-02 re-resolution fan-out) and those tasks run it. The results feed DEC-02,
  against the incremental rows of plan §1.7 (*proposed*).
- **Reuse considered:** kmp-lsp as shipped; jdtls's own sharing options (`sharedIndexLocation`,
  the syntax server).
- **The jdtls arm, as it stands** (ADR 0028 recorded the proxy and its removal; the owner retired
  it into plan §1.3 and this card on 2026-11-24): stock jdtls is a comparison arm and the
  kill-criterion baseline only, never part of anything jfastlsp ships, and nothing of ours sits
  between the client and it. The pinned release is 1.61.0, the newest that runs on Java 21,
  fetched and checksum-verified by `scripts/jdtls-fetch.sh`; `jfl-bench`'s own launcher
  (`tools/jfl-bench/src/jdtls.rs`) starts it with a fresh `-data` and configuration per run, a
  heap cap, argv only, a cleared environment and a deadline. jdtls is EPL-2.0, so it only ever
  runs as a separate process, never linked or bundled. E4 measures it alone (EVAL-06); E0's
  jdtls arm is the stock `jdtls-lsp` plugin (EVAL-03).
- **Accept:**
  - [x] the baseline report committed; an arm that cannot run is recorded with the reason, never dropped
  - [x] the incremental suite runs on medium and lombok, each row marked "proxy" or "full", with the pinned commit pairs (branch switch, rebase) and the widely used types chosen named in `doc/bench/baseline.md`; its proxy numbers go into DEC-02's inputs
  - [ ] (owner) the jdtls arm on the medium corpus (or BENCH-04's dispatch job) and the large corpus run on the reference machine, named in the report
- **Impact:** none.

#### BENCH-04: Results history and the regression gate on one runner class
- **Depends on:** BENCH-03, FND-05. **Model:** standard. **Size:** S. **Parallel with:** FORMAL-01.
- **Cites:** plan §1.7; ver §10; fnd §7.1, §9; ADR 0031.
- `bench.yml` (push to `main`, dispatch) on **one fixed runner class** (named in the workflow and
  the results; a change of class starts a new series): the small-corpus suites (medium where the
  runner holds it), each metric the median of N runs written by `jfl-bench`, results stored per
  runner class in the `gh-pages` branch by github-action-benchmark (current release checked,
  pinned by SHA; `alert-threshold: 110%`; the job alone gets `contents: write`, with the reason
  beside it). The `bench-gate` recipe compares a run with that class's history and, on an alert,
  reruns the suite once and fails only if the regression reproduces; in-process suites gate on
  instruction counts (`gungraun` or cachegrind, pinned) where available, with wall time
  reported. `bench-gate` is never a stage of `check` and never runs in `land.sh` (fnd §9); it
  reports here and becomes blocking at LSP-06 (the M1 gate). Dispatch jobs for corpus work the sandbox must not
  do: the jdtls arm of BENCH-03 on the medium corpus (with its Gradle import), and a hook for
  BENCH-05's `scip-java` indexes. A short guide to reading the history in `doc/bench/README.md`.
- **Built (2026-12-22), before any run on the runner:**
  - The gate judges only metrics measured steady: eight instruction counts (callgrind) and three of the
    daemon's memory (plan §1.7 names them). Six runs over unchanged code in the sandbox: no alert in 120 comparisons. Wall
    times, now medians of sessions, would still fail 66 of 120, so they are reported
    (`doc/bench/README.md`, "What gates").
  - The writing job runs no code of this repository; github-action-benchmark's own alert is not used
    (it compares with one previous run and has no rerun).
  - valgrind is pinned by apt's exact version: mise has none, and valgrind ships no binaries.
  - Steps each within 10 % that add up to more warn as creep, against the best five-run median of the last
    fifty stored runs; it blocks nothing (LSP-06's card).
  - The planted slowdown is `jfl-bench gate-run --plant`, the dispatch input `plant`. In the sandbox, in
    mode `block`: `always` fails, `once` passes after the second run.
- **Run on the runner (2026-12-22):** seven stored runs, both planted runs and LSP-06's cold rows
  (`doc/bench/README.md`); LSP-06 then made `block` the default of `mode`.
- **Remains:** BENCH-03's jdtls run (`job` `jdtls`), which has never run on a corpus.
- **Reuse considered:** github-action-benchmark (no account or token) over bencher.dev (the
  runner-up: statistical thresholds, but a SaaS and a token); own history storage rejected.
- **Accept:**
  - [x] a dispatch run stores its results in the history: 50996614302, 50997687823, 51000636802, 51001725573 and 51002950868, beside the pushes 50995254858 (which made `gh-pages`) and 50999348128
  - [x] a planted 20 % slowdown in a test suite raises the alert and fails `bench-gate` after the rerun (run 51004009201: `definition` +19.5 % twice); a one-off slow run that does not reproduce passes (run 51005562018)
  - [x] before the gate blocks (LSP-06), an A/A run on the runner class is green: `bench-gate` over unchanged code, several times, with no metric failing: the five dispatches above, on four CPU models with the pushes, no warning (before it, `doc/eval/m1.md`: with single-shot metrics it fails 82 % of the time in the sandbox)
  - [x] `just check` and `land.sh` do not run `bench-gate` (a test over the `justfile` dump): `tools/jfl-architecture/tests/bench_workflow.rs::should_reach_bench_gate_from_its_own_recipe_only_when_the_justfile_is_dumped`
  - [x] zizmor and actionlint clean on `bench.yml`
  - [ ] (owner) the `gh-pages` branch allowed for GitHub Pages, if the owner wants the charts published
- **Impact:** CI topology.

#### BENCH-05: Real-corpus golden cases
- **Depends on:** BENCH-04, EVAL-08. **Model:** deep. **Size:** M. **Parallel with:** EVAL-10.
- **Cites:** plan §5.6, §8; ver §4, §7.1; ADR 0004, ADR 0031.
- `fixtures/corpus/<repository>/`: expectation files only (repository, commit, file, position,
  construct, expected symbol or `possible` reason), picked by construct with ast-grep (pinned by
  mise) from the **Apache-2.0 repositories only** (spring-framework, fineract, kafka,
  gradle; never elasticsearch, and not junit-framework's EPL-2.0 code), with expected answers from a `scip-java`
  index of the repository at its commit. Indexes are built outside the gate and outside the
  sandbox (a `bench.yml` dispatch job this task adds, which runs the Gradle build on the runner,
  or the owner's machine) and kept as artefacts, never committed. `jfl-oracle corpus-check`
  loads the cases. Only positions and symbol strings are committed, never code.
- **Reuse considered:** `scip-java` as the oracle, ast-grep for picking sites by construct, the
  `scip` crate; copying corpus code into fixtures (licences, size) was rejected.
- **Accept:**
  - [ ] at least 300 cases over at least 8 constructs from at least 2 Apache-2.0 repositories, each validated against its SCIP index (a test)
  - [ ] the fixtures hold positions and symbols only (a schema test)
  - [ ] (owner) the `scip-java` indexes for the medium corpus, if the sandbox cannot build them
- **Impact:** none (fixtures).

#### BENCH-06: Lombok repository in the corpus and as a second evaluation target
- **Depends on:** BENCH-01. **Model:** standard. **Size:** S. **Parallel with:** BENCH-05.
- **Cites:** ADR 0032, `doc/bench-corpus.md`; plan §3, §9.1, §9.2.
- The owner's decision of 2026-11-17 (ADR 0032, amended): apache/fineract (Apache-2.0) at
  `9dfe8dfe5e162afe09f102a9aa57d00a70c770f2` becomes the `lombok` size of the corpus and a
  second E0 and E3 target beside spring-framework, which stays primary. `scripts/bench-corpus.sh`
  gains the size (7,301 `.java` files, checked at the pin) and `doc/bench-corpus.md` the row, with
  the survey of `spikes/lombok/RESULTS.md` as evidence. The cards that leaned on synthetic-only
  processor coverage (EVAL-02, EVAL-07, EVAL-10, SEM-05) name fineract where a real Lombok or
  MapStruct build helps. No Gradle run or build of fineract in the sandbox.
- **Reuse considered:** the existing fetch script (one more pin line); openrewrite/rewrite
  (mixed licence, little MapStruct) and datahub (mixed-language tree) rejected in the survey.
- **Accept:**
  - [x] `just bench-corpus lombok` fetches and verifies fineract at the pin (7,301 `.java` files); `check-doc` and `scripts/test-bench-corpus.sh` pass
  - [x] ADR 0032 carries the dated amendment, Accepted (owner, 2026-11-17), and its index row (unchanged: `adr-index` ties the title to the file's) stays `Accepted (owner, 2026-11-17)`
  - [x] EVAL-02, EVAL-07, EVAL-10, SEM-05 and DEC-01's note name fineract where it applies
- **Impact:** none (tooling and docs). `tools/jfl-bench` takes the size name as it takes the others.

#### BENCH-07: Creep fails against values recorded at each ⛳
- **Depends on:** BENCH-04, LSP-06. The values are recorded first at the M1 checkpoint. **Model:** standard. **Size:** S. **Parallel with:** any.
- **Cites:** plan §1.7; fnd §7; `doc/sdlc.md` §6; `doc/bench/README.md`, "What gates"; ADR 0031; LSP-06's card.
- **Why:** `bench-gate` compares with the last five stored runs, so steps within 10 % each can add up. Decided on LSP-06's
  card (orchestrator, 2026-12-22): a fixed point, moved at each checkpoint, bounds the sum to 10 % between two.
- A committed file of values, one for each metric that gates: the median of its last five stored runs, with the commit and the
  date. `jfl-bench` writes it from the history, never by hand. `bench-gate` fails when a metric is more than 10 % worse than its
  value, twice, as it does against the moving median. The present creep warning goes.
- It moves only at a ⛳ (the step is in `doc/sdlc.md` §6) or with a regression the owner accepts, in that commit.
- **Reuse considered:** `gate`'s comparison, its rerun and `--plant`; no new dependency.
- **Accept:**
  - [ ] the file recorded at the M1 checkpoint, from the runs then stored
  - [ ] steps of 4 % that add up to more than 10 % fail (a test), and pass once the values are recorded again
  - [ ] a metric with no value, and a value with no metric, fail with the command that records them
  - [ ] the moving window's warning and its text in `doc/bench/README.md` removed or reworded
- **Impact:** CI (`bench-gate`).

#### BENCH-08: The rows of plan §1.7 on one machine, a Mac included
- **Depends on:** BENCH-04, LSP-06. **Model:** standard. **Size:** M. **Parallel with:** any.
- **Cites:** plan §1.7; fnd §2.3 to §2.4; `doc/eval/m1.md`, "For the checkpoint", decision 5; `doc/bench/README.md`, "The rows on one machine".
- **Why:** the owner's Mac, idle, is the reference machine for the budgets (owner, 2026-12-23). A cold file cache and the
  daemon's memory were read only from Linux's `/proc`.
- `just bench-rows [purge]` runs the suites that have a row and writes one file, `rows.md`: the machine, its idleness and power,
  each row against its budget or "not measured: why".
- Memory on macOS from its own tools (`ps`, `/usr/bin/time -l`), RSS and physical footprint under their own names. The cold rows only with
  `purge`, which the owner asks for, and only with a sign that the cache was empty.
- **Reuse considered:** the suites, `jfl-bench`'s machine facts and reports; crates over `libproc`
  would give the same current RSS and the footprint, and no peak RSS, so `time -l` stays needed; no new dependency.
- **Accept:**
  - [x] each figure named for what it is, and the footprint never held to the RSS budget (`rows.rs`, `memory.rs`: tests)
  - [x] no cold figure without the opt-in and the sign (test); no path, host or user in `rows.md` (test)
  - [x] a step that failed, an empty answer or an incomplete view gives no figure (tests); sudo asked once (`scripts/test-bench-rows.sh`)
  - [x] what an interrupted run left in the corpus cache is removed by the next, and nothing else (test)
  - [x] a busy machine, or battery, said at the top (test); every row of plan §1.7 present with its budget (test)
  - [x] the whole recipe run on Linux, `purge` included, before its steps moved to `scripts/bench-rows.sh`; that script with stand-ins
        (`scripts/test-bench-rows.sh`), and medium's views, `jfl-lsp`, `jfl-worktrees` and `rows` by hand
  - [x] the macOS half type-checked on Linux for `aarch64-apple-darwin`, with a stand-in for the C compiler (no Apple SDK here), so nothing was linked
  - [ ] (owner) run on the Mac. **Never run on one:** the recipe under bash 3.2; `ps`, `time -l`, `top`, `pmset`, `vm_stat` and `sysctl`
        output as that macOS version prints it; the `perl` alarm in place of `timeout`; `purge` through `sudo -n` from the bench's
        own process group; whether `vm_stat` shows the emptying
- **Left:** the `jdtls` arm starts coreutils' `timeout`, for jdtls itself (`jdtls.rs`) and for `jcmd` (`arms.rs`), which macOS does not have, so there it runs only with coreutils installed under that name. The owner's Mac is where stock jdtls is compared (DEC-02): `under_deadline` there too,
  and the arm's `Drop` checked, which ends `timeout` and not jdtls.
- **Impact:** benchmarks only.

#### BENCH-09: `jfl-instructions` counts no walk made between two operations
- **Depends on:** BENCH-04. **Model:** standard. **Size:** S. **Parallel with:** any.
- **Cites:** `doc/bench/README.md`, "What gates"; ADR 0031.
- **Why:** `name_tables`, a metric that gates, read 34 or 80 M instructions for one program. The query's own count never moved. The rest was a
  listing of the checkout made between `open` and `name_tables`: the walk's thread has a collection switch of its own, which counts wherever
  a walk runs, and the next profile held it. It has been so since the suite's first commit (BENCH-04).
- **What makes the view list again:** a change in the checkout, or the watch's queue overflowing because another process reads it (IDX-60).
  Counted: one overflow, one more listing, one more registration of every watch, and 79.8 M.
- callgrind starts each operation from zero (`--zero-before`), so whatever set-up left behind is dropped.
- **Weighed:** a private copy of the checkout for each run (it does not stop a walk from being counted, only what causes one here); an empty
  operation before `name_tables` to take the count (a metric that means nothing).
- **Reuse considered:** callgrind's own option; no new dependency.
- **Accept:**
  - [x] the option is on the command line: `instructions::tests::should_collect_and_dump_at_the_measured_function_when_the_program_is_run`
  - [x] `name_tables` by `jfl-bench` with eight `rg` reading the checkout: 80,167,716 before, 34,043,031 after, 34,047,533 with nothing reading
  - [x] the other seven operations count what they did, so no baseline starts again
- **Impact:** benchmarks only.

#### BENCH-10: The field-test kit checks a class below a cached JAR's type
- **Depends on:** EVAL-13, PROJ-11. **Model:** standard. **Size:** S. **Parallel with:** any.
- **Cites:** plan §2.5, §5.8; ver §2; ADR 0047.
- **Why:** PROJ-11 withholds the project's method where a library's may be meant, by the JARs that the machine has cached. The kit had no check of it, and one over the person's own caches could not say who is wrong.
- **What it does:** the probe makes a project of one file and a JAR of one class, in a directory of its own, with its own daemon and an empty home, and asks for the definition at seven calls. Three mean the JAR's method: a call with
  an `Object`, and one with no argument in an anonymous and in an inner class that extend the JAR's type. Four mean the project's: one that overrides, two of a name that the JAR has not, and one below a type that no JAR has. javac 21 binds the
  seven so (by hand, 2026-12-29). No cache of the person's is read, and no worktree of theirs is touched.
- **It does not measure how much of a real cache is read:** the counts of unread JARs and of types known whole are in `jfl/status`, which `jfl lsp` does not pass on. `SCENARIOS.md` says so, and scenario B asks for calls below a library's types by hand.
- **Reuse considered:** the standard library only (`zipfile`); the class file is written by some thirty lines, since the kit runs where no JDK need be.
- **Accept:** (`tools/field-test/test_jfl_probe.py`)
  - [x] the seven calls pass, and nothing of the run is left: `test_should_pass_and_name_nothing_when_the_run_finishes`
  - [x] a JAR whose class has no method fails the three and not the four: `test_should_fail_when_what_the_jar_has_is_offered_as_the_project_s`
  - [x] by hand: `jfl` before PROJ-11 fails the three, and one before its last review fails the two without an argument
- **Impact:** the kit only.

### Lane FORMAL: formal models and conformance

The toolchain and the conformance harness (FORMAL-01, FORMAL-02) come right after CI, beside
phase 0; the three models (FORMAL-03 to FORMAL-05) precede the tasks that implement what they model
(model first, ADR 0007): `views.qnt` before IDX-09, `daemon.qnt` before IDX-12, `diagnostics.qnt`
before LSP-04.

#### FORMAL-01: Formal toolchain: Quint, Apalache, JDK pins, `MODELS`, formal stages
- **Depends on:** FND-05. **Model:** standard. **Size:** M. **Parallel with:** EVAL-12, BENCH-04.
- **Cites:** ver §6.1, §6.3; fnd §8, §9; ADR 0007, ADR 0035 (which superseded ADR 0030).
- Node with Quint 0.33.1 (`npm:@informalsystems/quint`), Apalache 0.62.1 (checksum in
  `mise.lock`) and a Temurin JDK 21 pinned by mise (current releases re-checked); the `MODELS`
  registry as `formal/models.toml` (file, main module, steps budget), read by the recipes and by a
  test in `jfl-conformance`; recipes `formal-typecheck` (every registered `.qnt`; an unregistered
  `.qnt` fails) and `formal-test` (Quint tests; zero tests fails); `just formal-verify [model]`;
  `formal.yml` (weekly and dispatch, one job per registered model, a test keeps the matrix equal
  to the registry); the `formal` CI job; a trivial `formal/smoke.qnt`.
- **Adapted 2026-11-17 (FORMAL-01), the card predating XT-01, XT-02 and ADR 0035:**
  - **The gate runner is xtask.** `formal-typecheck` and `formal-test` are rows of xtask's stage
    catalog (`tools/xtask/src/formal.rs`), stages of `check` after `script-tests` (fnd §9's
    order), each with its one-line just delegation; `formal-verify [MODEL]` is an xtask command
    and a recipe, not a stage. The frozen catalog test and ARCH-ci-lockstep's case that used
    `formal-typecheck` as a non-stage name were updated; no stage was removed. The registry is
    read by xtask in a pinned line shape and again with a TOML parser in
    `crates/jfl-conformance/tests/models.rs`, which also checks `formal.yml`'s matrix.
  - **Pins in both places.** mise.toml and mise.lock pin `node` 26.13.1, `npm:@informalsystems/
    quint` 0.33.1 (its npm graph locked in `.mise/locks/`, digest in mise.lock), `github:apalache-
    mc/apalache` 0.62.4 and `java` `temurin-21.0.13+9.0.LTS`; `tools/versions.toml` mirrors them
    (`kind = "tree"` for the three archives, `kind = "npm"` for Quint, `prints` for the JDK) and
    `doctor` checks all four. `install-tools` installs Node, the JDK and Apalache; Quint stays
    mise's until XT-08. The shapes of `tool-config` and ARCH-gate-config admit exactly these
    backends, Node's `nodejs.org/dist` archives, Temurin's `%2B` and the `.mise/locks/` files,
    which are pinned in `.config/gate.sha256`.
  - **Versions re-checked:** Apalache 0.62.4, not 0.62.1 (Quint 0.33.1's own pairing; 0.63.0 is
    newer); Node 26.13.1 (Active LTS); Temurin 21.0.13+9.
  - **ADR 0007 as amended needs Quint models and `proptest-state-machine` tests.** This card sets
    up the Quint side only; the state-machine tests need no toolchain and arrive with the
    components they test (ver §6.4).
  - **Each job installs what it runs (review round 2, W1).** mise-action's `install_args` is
    `--locked` followed by tool names from ARCH-ci-lockstep's `CI_TOOLS` (no flag, no bare
    `--locked`, never the JDK or Apalache in ci.yml): the gate's eleven tools in every job, plus
    Node and Quint in `formal`, which also runs `doctor` now (the only job with every tool
    `doctor` requires); `formal.yml` installs just, Node, Quint, the JDK and Apalache. The
    bootstrap installs the JDK and Apalache only with `--formal-verify`; `doctor` reports them
    as optional (`only = "formal-verify"` in versions.toml), and `formal-verify` probes all four
    at their pinned versions before it runs, in a fresh private scratch directory (W3).
  - **What `just check` runs now:** fmt-check, architecture, clippy, nostd, docs, unit-tests,
    integration-tests, doctests, script-tests, formal-typecheck, formal-test, deny, secrets,
    workflows. `formal-verify` (Apalache, a JVM per model) is outside it: the `formal.yml`
    workflow, weekly and by hand, one job per model; the `formal` job of ci.yml runs the two
    stages.
- **Reuse considered:** mise's npm, java and github backends for Node, Quint, the JDK and Apalache
  (replaces mayfly's `formal.rs` and `apalache.rs` downloads and digests); Quint's TypeScript
  backend, never a run-time download.
- **Accept:**
  - [x] the stages are green with `smoke.qnt` and fail closed (with the install command) when Node or Quint is missing
  - [x] an unregistered `.qnt` fails `formal-typecheck`
  - [x] `just formal-verify smoke` passes locally with the pinned Apalache
  - [x] `just doctor` reports Node, Quint, Apalache and the JDK
- **Impact:** none (tooling).

#### FORMAL-02: Conformance harness: ITF drivers, committed-trace replay, negative controls
- **Depends on:** FORMAL-01. **Model:** deep. **Size:** M. **Parallel with:** EVAL-07, EVAL-05.
- **Cites:** ver §6.2; plan §7; ADR 0007, ADR 0035 (which superseded ADR 0030).
- `jfl-conformance` (test only) on `quint-connect` 0.1 and `itf` 0.4: drivers implement
  `quint-connect`'s `Driver` (`step` dispatches actions with `switch!`; the state is compared
  after every step through `itf`'s serde types, initial state included); generated traces through
  `#[quint_run]`, named Quint tests through `#[quint_test]`; our own code is the committed-trace
  replay (about 200 lines: the regression manifest reader, replay through the same driver, the
  divergence report with model, seed, trace, step, action, expected, actual and a diff). Recipes
  `formal-freshness` (regression traces regenerate byte for byte) and `conformance-replay`
  (seeded runs plus the committed traces; the seed printed; `just conformance [model] [seed]
  [traces] [steps]` repeats a run). Prove the harness on `smoke.qnt` with a test-only driver over
  a counter, and a negative control where the counter skips a value and the replay fails at the
  named step.
- **Adapted 2026-11-17 (FORMAL-02), the card predating XT-01 and ADR 0035, and quint-connect not
  fitting:**
  - **quint-connect 0.1.2 is not taken** (ADR 0007, amended; ADR 0019, amended): its `Step` cannot
    be built outside the crate, so committed traces cannot go through its `Driver`; it runs
    `quint run` on Quint's default `rust` backend, which downloads an evaluator at run time; its
    seed and verbosity are compile-time `option_env!`s; its divergence report names no step; and
    it depends on `anyhow`, wrapped away from libraries in deny.toml. `jfl-conformance` holds the
    harness over `itf` 0.4 instead (with `serde`, `serde_json`, `toml` and `similar`): a `Driver`
    of quint-connect's shape, the ITF reading (anything but a trace with Quint's `--mbt`
    metadata is `HARNESS_ERROR`), the replay with its divergence report, the regression manifest
    reader, the driver registry (each registered model has a driver with its negative control,
    or is pending with the task that brings it) and a binary, `jfl-conformance replay [--model
    M] [--seed S --generated DIR]` (exit 0, 1 divergence, 2 usage, 3 harness error). `deny.toml`
    admits the build scripts of `dashu-int` and `rustversion` (itf's) by checksum.
  - **The stages are xtask's** (`tools/xtask/src/conformance.rs`), rows of the catalog after
    `formal-test` (fnd §9's order), each with its one-line just delegation; `conformance
    [MODEL|all] [SEED] [TRACES] [STEPS]` is an xtask command and a recipe, not a stage. xtask
    generates (it holds the process grant; `jfl-conformance` does not) and runs the binary with
    cargo. `formal-freshness` regenerates each trace of `formal/traces/regression/manifest.toml`
    (read in a pinned line shape by xtask and with a TOML parser by `jfl-conformance`; every
    registered model has a trace there, plan §7) and compares outside the top-level `#meta`. `conformance-replay` draws a fresh seed, prints it
    with the `just conformance` line that repeats the run, generates 10 traces of 25 steps per
    model twice and fails unless they are equal (the seed reproduces the run), then replays them
    and the committed traces, and fails unless each driver's negative control diverges on the
    generated ones. Traces live in a private scratch directory, kept and named on failure.
  - **CI:** only the `formal` job of ci.yml (the one with Node and Quint) runs the two stages;
    ARCH-ci-lockstep's inputs (ci.yml, doc/required-checks.md) and the frozen catalog gained rows
    only. `formal.yml` is unchanged: every ci.yml run is a fresh-seed run.
  - **The smoke driver** drives a test-only `Counter`; its control skips 3 and fails at step 3 of
    the committed trace `smoke-counts-up` (0 to 6, seed `0x2a`).
- **Reuse considered:** `quint-connect` and `itf` replace mayfly's `conformance.rs` (trace
  generation, seeds and replay, about 2,670 lines with the formal stages); `stateright` (models in
  Rust lose Quint and Apalache) was rejected; `proptest-state-machine` serves components without a
  model. As built: `itf` kept, `quint-connect` not taken (the adaptation above); the harness is
  about 1,200 lines with its unit tests, manifest reader and binary, the stages about 800 in xtask.
- **Accept:**
  - [x] `check` runs both stages green; the same seed reproduces a run
  - [x] the negative control fails at the expected step with expected and actual state in the report
  - [x] a stale regression trace fails `formal-freshness`
  - [x] a malformed ITF file is `HARNESS_ERROR`, never a pass
- **Impact:** none (tooling).

#### FORMAL-03: `views.qnt`: generations, freshness, completeness
- **Depends on:** FORMAL-02. **Model:** deep. **Size:** M. **Parallel with:** IDX-01, IDX-04.
- **Ordering:** started before DEC-02 by the owner's delegation (2026-11-17). DEC-02 now follows M1 (the owner, 2026-12-23).
- **Cites:** plan §4, §7.1, §2.1; ver §6.1; ADR 0007, ADR 0014, ADR 0017.
- The model of plan §7.1: worktrees with files and versions, `HEAD` changes touching many files,
  watcher hints that can be lost, duplicated or reordered, reconcile steps, atomic publish,
  requests that stat, pin, read and finish, `sync`. Invariants `NoMixedGeneration`,
  `GenerationsIncrease`, `AtomicPublish`, `FreshAfterStat`, `CompleteIsHonest`, `NoCrossView`,
  `allInvariants`. Named scenarios: a checkout during a reconcile; a lost watcher event caught by
  the stat; a request in a nested worktree; `sync` after a burst of writes. Broken-model controls:
  publish before every summary is stored (violates `AtomicPublish`), answer from the newest
  generation mid-request (violates `NoMixedGeneration`), skip the stat (violates
  `FreshAfterStat`). Regression traces for each scenario, registered. Document the observation
  the IDX-09 driver must produce in `doc/formal-models.md` (created here).
- **As built (FORMAL-03):** `formal/views.qnt` with two worktrees (`n` a linked worktree nested
  in `m`, its HEAD and index outside its root), three files, one in-order watcher instance, two
  requests and a `sync` per view; the six invariants plus `SyncIsBarrier`; seven scenarios, the
  card's four plus `twoViewsShareAGeneration` (completeness is tied to a (view, generation) pair,
  the IDX-02 review), `headMovedOutsideTheRoot` (round 2) and `concurrentEditsDuringRequest`
  (round 3); thirteen controls. Each scenario's
  regression trace comes from a scripted step that enables one action per state, so the trace is
  the same at every seed; its Quint test takes the same steps as named actions, since `quint
  test` runs a test that draws a value 10000 times. `views` is pending on IDX-09.
  - **Round 2 (the review's FIX FIRST):** the correct model broke `CompleteIsHonest` in 13 steps
    (a checkout reconciled through file events only kept the old HEAD under `complete=true`). The
    design is now ADR 0037 (Proposed): the pin re-stats HEAD and the index; HEAD-only moves and
    staging are stimuli; events arrive in order and the request's cookie is modelled as an event;
    a per-view watched/certain state (watch, then scan; every loss signal, an overflow for every
    view of the instance); git's racy-mtime rule. IDX-09's obligations are on its card.
  - **Round 3 (the re-verify's HIGH):** round 2's `CompleteIsHonest` bounded each file
    separately, so a complete answer could mix versions no disk state held (a call moved from A
    to B in neither). The invariant now requires a snapshot (the pinned index equals one state of
    the request's ghost history from sync point to pin), and the model has the mechanism: read
    stamps on summaries and a second cookie at the pin; the control
    `requestPinIgnoringLateReads` is the review's counterexample. ADR 0037 states the snapshot
    rule, the second cookie and the `mmap` limitation. A pin waits for a queued cookie, and `step`
    picks among four equally likely groups of stimuli, so the simulation reaches a complete answer
    through a second cookie.
  - **The registry carries two numbers:** `steps` (Apalache's bound) and `sim_steps` (the depth of
    `formal-verify`'s 20000-sample simulation and of `conformance-replay`'s generated traces);
    `formal-verify` reads Quint's IR from `--out` and checks it whole. The FORMAL-02 review's V1
    (a pending task must have an open `Accept:` box) and V2 (the replay owns the comparison, and
    the observation must name every trace variable) are in `jfl-conformance`.
- **Accept:**
  - [x] typecheck, Quint tests and simulation of `allInvariants` green at the registered budget
  - [x] each broken-model control violates its named invariant within the bound (a Quint test)
  - [x] regression traces committed and fresh
  - [x] `doc/formal-models.md` states stimuli, observation and invariants for `views`
- **Impact:** none (model).

#### FORMAL-04: `daemon.qnt`: single owner, spawn, reconnect, no ghost buffers
- **Depends on:** FORMAL-03. **Model:** deep. **Size:** M. **Parallel with:** IDX-02.
- **Cites:** plan §5.2, §7.2; ver §6.1; ADR 0007, ADR 0016.
- The model of plan §7.2: proxies (connect, spawn racing, reconnect, open and close documents,
  drop), daemons (start, lock acquire or fail, crash, idle exit, SIGTERM). Invariants
  `AtMostOneOwner`, `ServedOnlyByOwner`, `NoGhostBuffers`, `ShutdownReleases`; temporal
  `EventuallyServed` under fairness, checked in the Apalache lane. Scenarios: two proxies spawning
  at once; a crash with open documents and a reconnect; idle exit racing a new connection.
  Broken-model controls: release the lock before removing the socket; keep overlays across a
  restart. Regression traces, registered; `doc/formal-models.md` section for `daemon`.
- **As built (FORMAL-04):** `formal/daemon.qnt` with a state directory (the lock an flock on the
  inode `daemon.lock` names, the socket file and its binder, the spawn lock), two proxies, three
  daemon and three connection slots, two documents, and an initial state clean or with a crash's
  stale socket. The card's four invariants, plus `OwnerReachable` (plan §7.2's own control,
  release before unlink, breaks none of the four: the new owner becomes unreachable) and
  `ReconnectRestores` (documents and request re-sent, plan §5.2); four scenarios, the card's
  three plus `sigtermAfterStaleStart`; nine controls, at least one per invariant, and a liveness
  control. `EventuallyServed` is a `temporal` with fairness spelled out for Apalache, which
  accepts it but cannot check it at a bound that reaches its counterexamples; the model's
  `Progress` simulation checks what it reduces to, and fails on the liveness control. The start
  and shutdown orders and IDX-12's obligations are in `doc/formal-models.md`; `daemon` is pending
  on IDX-12.
  - **Review round (FIX FIRST, one MEDIUM):** `Progress` ran by hand only. The registry now takes
    an optional `progress` entry (step, invariant, control, steps, samples); `formal-verify` runs
    the liveness simulation after the safety one and then its control, which must report a
    violation, so `formal.yml` checks liveness weekly (`tools/xtask/src/formal.rs`, its pin
    moved). The review's LOWs are IDX-12 obligations: close-on-exec for every descriptor and
    workers that die with the daemon, the proxy's deadlines, the lock-path check, `setsid` first.
- **Accept:**
  - [x] typecheck, tests and simulation green; each control violates its named invariant
  - [x] `just formal-verify daemon` passes at the documented bound, or the report names the tooling blocker (never a fabricated pass)
  - [x] regression traces committed and fresh
- **Impact:** none (model).

#### FORMAL-05: ⛳ `diagnostics.qnt`: staleness
- **Depends on:** FORMAL-04. **Model:** deep. **Size:** M. **Parallel with:** IDX-03.
- **Cites:** plan §3.2, §7.3; ver §6.1; ADR 0007.
- The model of plan §7.3: documents with versions, compile jobs started per version, results
  arriving in any order, worker crash and restart, close. Invariants `NeverOlderOverNewer`,
  `PublishedMatchesVersion`, `ClosedPublishesNothing`. Scenarios: two quick edits with results in
  reverse order; a crash mid-compile; close while a compile runs. Broken-model control: publish
  every result as it arrives. Regression traces, registered; `doc/formal-models.md` section.
  This task is the FORMAL checkpoint: the review covers all three models and the harness.
- **As built (FORMAL-05):** `formal/diagnostics.qnt` with two documents, `a` reading `b` (a
  dependency's change makes `a` stale at an unchanged version), a disk the server sees late, open
  sessions whose versions restart at 1, Claude Code's Edit (disk write and `didChange`) and an
  agent's shell edit, one javac worker of three job slots whose replies come in any order, with
  crash (running jobs lost, written replies still read), restart and timeout, and the client's
  last `publishDiagnostics` per document. Results are keyed by (session, input epoch), never by
  the LSP version alone; disk content newer than the overlay is published without a version.
  The card's three invariants, stated on the input epoch within an open session, plus
  `FreshAfterEdit` (plan §3.2's "pending": diagnostics arriving after an edit are for it or newer,
  what Claude Code relies on); liveness `EventuallyUpToDate` as a `progress` simulation. Seven
  scenarios, the card's three plus `dependencyEditMakesStale`, `diskWinsOverOverlay`,
  `timeoutLateReply` and (round 2) `createdFileMakesStale`; eight controls, at least one per invariant, the card's
  `deliverEveryResult` among them, and a liveness control; witnesses for every interleaving the
  simulation must reach. LSP-04's obligations are in `doc/formal-models.md`; `diagnostics` is
  pending on LSP-04.
  - **Review round (FIX FIRST, one MEDIUM):** javac's inputs are dynamic: "cannot find symbol
    `C`" followed by creating `C.java` changed nothing the coordinator tracked, so the stale error
    stayed current. The model adds a file `c` that `a` reads only while it exists (a negative
    lookup), the scenario `createdFileMakesStale`, the control `noticeDiskTrackingReads`, and
    `FreshAfterEdit` now also compares the published inputs with the current ones; LSP-04 gains
    the obligation to record what javac actually read (files with hashes, negative lookups, class
    folders, classpath and `EnvironmentKey`). The LOWs: `didOpen` takes its version as a pick (a
    proxy re-sends at the client's version, never renumbered), unversioned diagnostics' ranges,
    the E0 dependency on Claude Code's `didOpen`, and `jfl diag`'s stat and cookie first.
- **Accept:**
  - [x] typecheck, tests and simulation green; the control violates `NeverOlderOverNewer`
  - [x] regression traces committed and fresh
  - [x] `doc/formal-models.md` covers the three models with their drivers' tasks (IDX-09, IDX-12, LSP-04)
- **Impact:** none (model).

### Lane EVAL: phase 0, measure before building

Phase 0 runs beside the foundation (plan §9). Harnesses are built and tested here on synthetic
fixtures; runs against the target repository and Claude Code sessions are `(owner)` items. If the
target repository is private, only aggregated reports under `doc/eval/` are committed (ADR 0004,
`sdlc.md` §7).

#### DEC-01: (owner) Choose the target Java repository
- **Depends on:** none. **Model:** light. **Size:** S. **Parallel with:** FND-01, FND-02.
- **Cites:** plan §9.1, §9.2; ADR 0004, ADR 0009.
- An agent writes `doc/eval/target-criteria.md`: what E0–E4 need from the target (a large Gradle
  Java build, at least several modules, Lombok or MapStruct if possible, a history of agent-sized
  changes with tests, a build that runs on the owner's machine, the licence or permission to run
  tools on it), what stays private and how results return as aggregates. The owner chooses.
- **Accept:**
  - [x] `doc/eval/target-criteria.md` committed
  - [x] (owner) the target repository chosen; an ADR records the choice, naming it only if it is public (otherwise "a private repository meeting the criteria", with its size class) and the commit to pin
- **Decided:** 2026-11-17, option B. [ADR 0032](adr/0032-evaluation-target-spring-framework-at-the-bench-pin.md) (Accepted, owner) names spring-framework (public, Apache-2.0) at the bench pin `4cb62d893e09e23791d661e8d9b35aedee7006d0`. Lombok and MapStruct stay with the synthetic fixtures (EVAL-07, SEM-05, EVAL-10), and, amended the same day (BENCH-06), apache/fineract is a second target for them.
- **Impact:** none (decision).

#### EVAL-01: Evaluation harness: Harbor adapter, arms, transcript metrics
- **Depends on:** FND-02. **Model:** standard. **Size:** M. **Parallel with:** FND-07, FND-03.
- **Cites:** plan §1.2, §9.2; ver §11; fnd §2.7; ADR 0029.
- `tools/jfl-eval` (tool only, independent) around Harbor (ADR 0029): a task-set format (TOML: id,
  starting commit, prompt, test command, known-good diff reference, category) converted to Harbor
  tasks, an arm format (plugins, settings, environment, setup commands, the Docker image with a
  pre-warmed Gradle cache), a smoke task that shows whether language servers start under `claude -p`
  in a Harbor container (if not, a thin `claude -p --output-format stream-json` runner takes
  Harbor's place), and a reader for Harbor trajectories and Claude Code transcripts (JSONL) that
  extracts per run: success (from the recorded test-command result), tool calls by kind, tokens,
  edits followed by a compile failure and whether a pushed diagnostic preceded the fix, the
  histogram of LSP operations, empty-reference responses and the next action, time to first LSP
  answer; and `report`, which aggregates runs per arm and per task with means and spreads and writes
  a report with no task text, paths or code (only ids and numbers). Synthetic transcript fixtures;
  Harbor itself runs only on the owner's machine.
- **Reuse considered:** Harbor (Apache-2.0, the Terminal-Bench 2 harness, Docker tasks, a built-in
  Claude Code agent) instead of our own runner; `claude plugin eval` only for skill regressions (two
  arms, a 120 s scaffold, no custom graders).
- **Accept:**
  - [x] `cargo run --locked -p jfl-eval -- report <fixture dir>` produces the expected aggregate report (a golden)
  - [x] the transcript reader extracts each metric from the synthetic fixtures (one test per metric)
  - [x] a report never contains a prompt, path or source line from the input (a test plants one and asserts its absence)
  - [x] `jfl-eval` imports no production crate (`architecture.toml` lists it independent)
- **Impact:** none (tooling). Matched to Harbor 0.26.0 (commit `3cb6273`); runbook
  `doc/eval/harness.md`.

#### EVAL-11: jdtls behind our multiplexing proxy (`jfl-jdtls`)
- **Depends on:** FND-02. **Model:** deep. **Size:** M. **Parallel with:** FND-07, FND-03, FND-04.
- **Cites:** plan §1.3, §9.2; fnd §2.7; ADR 0020, ADR 0028.
- `tools/jfl-jdtls` (tool only, independent): `jfl-jdtls lsp`, a stdio proxy, and a per-user
  daemon running one jdtls per worktree root (the innermost `.git`; a nested worktree binds to
  itself), with `-data` under the state directory keyed on a digest of the full canonical
  worktree path, `-Djdt.core.sharedIndexLocation` on one shared directory, a heap cap, and
  optionally the syntax server until the import finishes. Multiplexing: request ids remapped per
  client, `didOpen`/`didClose` reference-counted per URI (the last buffer wins), cancellation
  forwarded, a client's exit never stops a jdtls others use, idle eviction. jdtls pinned and
  checksum-verified. A `.lsp.json` plugin variant for E0 and E4 and `doc/eval/jfl-jdtls.md`.
  Tested against a scripted fake language server; one integration test with the real pinned
  jdtls on a synthetic single-module fixture with `java.import.gradle.enabled=false` when the
  sandbox can fetch jdtls (never a Gradle import in the sandbox). Authority per fnd §2.4.
- **Reuse considered:** jdtls's launch options; `lsp-server` for framing; Plumb's shared-daemon
  proxy and Serena's collision fix (ideas only); the stock `jdtls-lsp` plugin as is (unfair
  baseline, ADR 0028).
- **Accept:**
  - [x] two clients in one worktree share one backend and each sees only its own responses with its own ids (fake backend)
  - [x] two worktrees with the same basename get different `-data` directories
  - [x] a client that exits mid-request leaves the backend serving the others
  - [ ] (owner) with Claude Code and three subagents in one worktree, one jdtls process runs for it (withdrawn: FND-12 removed the proxy)
- **Later removed (FND-12, 2026-11-17, the owner's order):** jdtls is for testing and comparison
  only and never included, so the proxy and its plugin were deleted; the bench's jdtls arm starts
  stock jdtls itself. The card stays as the record of what was built; its owner criterion is
  withdrawn.
- **Impact:** none (tooling; for testing and comparison only, never a shipped product: ADR 0028, amended 2026-11-17).

#### EVAL-02: E0 task set from the target repository's history
- **Depends on:** DEC-01, EVAL-01. **Model:** standard. **Size:** M. **Parallel with:** FND-05.
- **Cites:** plan §9.2 (E0); ver §11; ADR 0004, ADR 0032 (amended 2026-11-17).
- Select 15 to 20 tasks from the target's history (bug fixes, signature changes, cross-module
  features, one rename), each with its starting commit, prompt, test command and known-good diff,
  in the EVAL-01 format. If the target is public, the agent does this and commits the task set
  under `doc/eval/e0/`; if private, the agent commits only a selection guide
  (`doc/eval/e0-selection.md`) and the owner builds the set outside this repository.
  Fineract (ADR 0032 amendment; Lombok and MapStruct, public) gets a smaller second set of 5 to 8
  tasks under `doc/eval/e0/fineract/`, at least two touching Lombok-generated or MapStruct-generated
  members, reported beside spring-framework's and never pooled with it. Its test commands run on
  `bench.yml` or the owner's machine, never as a Gradle build in the sandbox.
- **Accept:**
  - [ ] the task set (public target) or the selection guide (private target) committed
  - [ ] each task's test command fails at the starting commit and passes with the known-good diff (checked by the agent for a public target)
  - [ ] (owner) for a private target: the task set built and checked the same way, kept outside this repository
  - [ ] the fineract second set committed under `doc/eval/e0/fineract/` (5 to 8 tasks, two or more on Lombok or MapStruct members); (owner) its test commands checked at the starting commits on `bench.yml` or the owner's machine
- **Impact:** none.

#### EVAL-03: E0 arms, Harbor images and runbook
- **Depends on:** EVAL-01, EVAL-11. **Model:** standard. **Size:** M. **Parallel with:** FND-06.
- **Cites:** plan §1.3, §9.2 (E0), §2.6; ver §11; ADR 0028, ADR 0029.
- The four arms as EVAL-01 arm files with their Harbor images: grep only (no language-server
  plugin); the stock `jdtls-lsp` plugin (the kill-criterion baseline; the proxy arm went with
  FND-12); `kmp-lsp` at a pinned commit. `doc/eval/e0-runbook.md`: machine setup,
  pinned versions of Claude Code and each arm's server, how to build the images and run each task
  three times per arm from a clean worktree, the control set (EVAL-12) included, where transcripts
  go, how to record the test-command result, how to measure 10 concurrent worktrees, and how to run
  `jfl-eval report`. Includes the unverified facts E0 must settle (plan §9.2).
- **Accept:**
  - [ ] arm files and runbook committed; `jfl-eval` validates the arm files (a test)
  - [ ] (owner) one dry-run task per arm on the owner's machine, confirming the runbook works
- **Impact:** none.

#### EVAL-12: E0 control set from Multi-SWE-bench Java
- **Depends on:** EVAL-01. **Model:** standard. **Size:** S. **Parallel with:** FORMAL-01.
- **Cites:** plan §9.2 (E0); ver §11; ADR 0029.
- Pick 10 to 20 Gradle instances from Multi-SWE-bench's Java set (record the dataset version),
  mixed by category (bug fix, signature change, feature), convert them to the EVAL-01 task format,
  and commit them under `doc/eval/e0-control/` with the selection criteria. Public, so committed
  whole.
- **Reuse considered:** Multi-SWE-bench's images and test oracles; SWE-bench-java-verified and
  SWE-PolyBench as optional extra controls.
- **Accept:**
  - [ ] the control set committed with the dataset version; `jfl-eval` validates it (a test)
  - [ ] (owner) each instance's oracle fails at the base commit and passes with the reference patch, where Docker runs
- **Impact:** none.

#### EVAL-13: A one-command install and a field-test kit
- **Depends on:** LSP-05, XT-01. **Model:** standard. **Size:** S. **Parallel with:** any.
- **Cites:** plan §2.5, §5.2, §6.6; fnd §3.6, §9; ADR 0006, ADR 0035.
- **Why:** the owner wants to try jfl on macOS on a large repository with many worktrees, and there are no
  release binaries before REL-06.
- `xtask install [--to DIR]` (fnd §9), as `cargo run --locked -p xtask -- install`: the `cargo xtask` alias
  needs a cargo configuration file, which the gate refuses (XT-08's note). It names a running daemon and the
  `kill` that stops it cleanly, and stops none: a daemon of the same protocol major is accepted by
  the handshake whatever build it is.
- `tools/field-test/`: `SCENARIOS.md` for an agent, and `jfl_probe.py`, which checks answers, isolation,
  freshness and latency over the existing worktrees, writes only in one of its own, and reports no name.
- **Reuse considered:** `cargo install --path` (warns about its staging directory and cannot take a plain
  target directory); `jfl-bench` and `m1_gate.rs` (they need the workspace and the pinned corpus, the
  probe runs on any repository). Python because the kit runs without a build; no rule forbids it. `just field-test-check`
  runs its tests, and since IDX-34 the `integration-tests` stage does too.
- **Accept:**
  - [x] `install --to` from a fresh clone installs a `jfl` that names its commit; the PATH and daemon warnings (`tools/xtask/src/install.rs`'s tests)
  - [x] the probe leaves no worktree, daemon or state directory after a run and after SIGTERM, runs no hook, and its summary holds no name (`tools/field-test/test_jfl_probe.py`)
  - [x] the Rust type-checks for `aarch64-apple-darwin` (clippy `--all-targets`, the C stubbed)
  - [ ] (owner) installed and run on macOS
- **Impact:** `jfl`'s version line names the commit of an installed build.

#### EVAL-04: (owner) Run E0 and report
- **Depends on:** EVAL-02, EVAL-03, EVAL-12, LSP-06. **Model:** standard. **Size:** M. **Parallel with:** none.
- **Cites:** plan §1.2, §1.3, §9.2; ver §11.
- **After M1** (the owner, 2026-12-23). E0 has never run, and none of EVAL-02, 03 and 12 is built. The gates that follow
  (IDX-15, SEM-07) rerun a subset of it.
- **With `jfl`'s LSP plugin, three arms** (moved from LSP-06's card): `exact`; `superset` whole (`referencesLimit` 0); and
  `superset` with `referencesLimit` 50, the default; optionally a fourth at 100. Each is set through `initializationOptions`.
  They confirm DEC-06's first half or reopen it by that card's criteria: each failure is traced to whether the missed
  site was beyond the cut.
- The owner runs every task of the target set and the control set (EVAL-12) three times per arm on
  Harbor and hands the trajectories to `jfl-eval report` locally. An agent turns the aggregated
  report into `doc/eval/e0-results.md`: the metrics of plan §1.2 rows 1 to 3 per arm, separately for
  the target and the control set, the LSP operation histogram, behaviour on empty references,
  diagnostics wait times, and answers to the unverified facts.
- **Accept:**
  - [ ] (owner) all runs done; the aggregated report produced
  - [ ] `doc/eval/e0-results.md` committed with only aggregates, each number traceable to the report
- **Impact:** none.

#### EVAL-05: E1 in the harness: parse and summarise the corpus on the bench runner and the target
- **Depends on:** BENCH-04. **Model:** standard. **Size:** S. **Parallel with:** FORMAL-02.
- **Cites:** plan §1.7, §5.5, §9.2 (E1); ver §10; ADR 0022, ADR 0031.
- E1 is answered in spirit by the spike recorded in `doc/bench-corpus.md` (measured 2026-11-16 on
  a 4 vCPU Xeon 2.3 GHz VM): a full parse and declaration walk takes 7.2 s warm and 8.7 s cold on
  elasticsearch with 4 threads, about 50 MB/s, 153 MB peak RSS. This task runs BENCH-02's `e1`
  suite in `bench.yml` on its fixed runner class (and on the target, owner-run): cold and warm wall time,
  CPU time, files per second, per-file p50, p95 and max, peak RSS of the in-memory summaries, and
  each grammar's parse-error rate (orchard and upstream), with machine facts.
- **Reuse considered:** the spike's harness and corpus instead of a synthetic generator; `ignore`
  for the walk.
- **Accept:**
  - [ ] `just bench e1` on the small, medium and large corpus in a `bench.yml` dispatch run (the sandbox runs small only); results in `doc/eval/e1-results.md` with machine facts, compared with the spike's numbers
  - [ ] cold runs drop the page cache or say they could not (never report warm as cold)
  - [ ] (owner) run on the target repository; aggregate numbers added to `doc/eval/e1-results.md`
- **Impact:** none.

#### EVAL-06: E4: stock jdtls at 1, 3 and 10 worktrees
- **Depends on:** FND-12, BENCH-02. **Model:** standard. **Size:** M. **Parallel with:** FND-05, EVAL-08.
- **Cites:** plan §1.3, §1.7, §9.2 (E4); ADR 0028 (amended 2026-11-17), ADR 0031.
- A `jfl-bench` suite `e4`: stock jdtls only (one per client, as a user gets it; started by the
  bench's launcher, `src/jdtls.rs`, and nothing of ours in between), driven with `initialize` and a fixed query script over LSP, with
  RSS over time, time to first useful answer and project import count for 1, 3 and 10 linked
  worktrees and 1 and 3 clients per worktree; runbook in `doc/eval/e4-runbook.md`. In the sandbox
  it runs on the synthetic multi-module fixture with `java.import.gradle.enabled=false` (no build
  of any repository here); the corpus and target runs, which import with Gradle, are `(owner)`.
- **Accept:**
  - [ ] `just bench e4` produces a report on the synthetic fixture, or the runbook-only fallback is recorded with the reason
  - [ ] (owner) run on the medium corpus with its Gradle import; aggregates in `doc/eval/e4-results.md`
  - [ ] (owner) run on the target repository at 1, 3 and 10 worktrees; aggregates in `doc/eval/e4-results.md`
- **Impact:** none.

#### EVAL-07: Golden resolution corpus and `java-fixtures` stage
- **Depends on:** FORMAL-01 (the pinned JDK). **Model:** deep. **Size:** L. **Parallel with:** FORMAL-02.
- **Cites:** plan §5.6, §8; ver §4, §7.1; fnd §9.
- `fixtures/java/resolution/`: 200+ small cases by construct (plan §5.6 list plus overloads,
  inheritance, generics, inner, anonymous and local classes, static imports, enums, records,
  sealed types, switch patterns), each a compilable snippet project with an expected-answer file
  (the target of every marked reference: `exact` with its symbol, or the `possible` reason).
  `fixtures/java/projects/`: the projects of ver §4 (single module, multi-module Gradle, nested
  worktrees as a script that builds them, Lombok and MapStruct with generated sources present and
  missing, Java 8, 17 and 21 syntax). The `java-fixtures` stage compiles every fixture with the
  pinned JDK (offline; Lombok and MapStruct jars from a pinned, checksum-verified download cached
  by a recipe, or the cases that need them stay syntax-only and say so); its CI job. These
  synthetic Lombok and MapStruct projects stay the offline gate; fineract (BENCH-06) is the real
  counterpart, read through BENCH-05's cases and never copied into a fixture.
- **Deferred from IDX-07 (2026-11-18):** each new `.java` file here gets its summary golden
  (`fixtures/java/summaries/orchard/`): `tests/goldens.rs` writes a missing one and fails once;
  review it and lock it (`just fixtures-lock`). `grammar/ImportModule.java` and
  `grammar/FlexibleConstructorBodies.java` need Java 25 where the pinned JDK is 21.
- **Deferred from IDX-10 (2026-11-23):** the `java-fixtures` stage also runs
  `just javac-bindings check`, which recompiles `projects/shop` and the queries' generated corpus
  (`crates/jfl-adapter-java/tests/fixtures/javac/generated`) and fails when javac's bindings
  differ from the recordings the javac differential reads in `check`
  (`jfl-adapter-java/tests/definitions/main.rs`); until then a wrong recording with right file
  digests is caught only by `fixtures.lock` review.
- **Accept:**
  - [ ] `java-fixtures` runs `just javac-bindings check` (IDX-10's javac differential), and a hand-edited recording under `crates/jfl-adapter-java/tests/fixtures/javac/` fails it
  - [ ] at least 200 resolution cases, at least 8 per construct of plan §5.6; a coverage table in `fixtures/java/resolution/README.md`
  - [ ] `java-fixtures` green in `check` and CI; a broken fixture outside `fixtures/java/broken/` fails it
  - [ ] no fixture copies code from any real project (synthetic only; ADR 0004)
- **Impact:** none (fixtures).

#### EVAL-08: SCIP oracle (`jfl-oracle`)
- **Depends on:** EVAL-07. **Model:** deep. **Size:** M. **Parallel with:** EVAL-06.
- **Cites:** ver §7.1; plan §5.6; fnd §2.7.
- `tools/jfl-oracle` (tool only, independent): read a SCIP index with the `scip` crate (0.10), map
  occurrences to (file, range, symbol, role), classify each call site by construct (from its syntax,
  with its own tree-sitter use, not `jfl`'s), and compare a candidate's answers (the `jfl --json`
  envelope shape, or a bake-off adapter's output) with SCIP: precision of `exact`, coverage per
  construct, recall of `exact ∪ possible` when `complete=true`; report with aggregates only. A small
  SCIP fixture generated from a single-module resolution-corpus project (EVAL-07) by a pinned
  `scip-java` driving `javac` directly (no Gradle build in the sandbox), else a hand-written
  index with a test that it decodes.
- **Reuse considered:** `scip-java` (Apache-2.0) as the independent indexer and the `scip` crate
  (its `protobuf` =3.7.2 pin watched by cargo-deny); Kythe and Glean were rejected as heavy.
- **Accept:**
  - [ ] the oracle's metrics on hand-made inputs match hand-computed values (tests per metric)
  - [ ] the construct classifier labels the resolution corpus's cases as their directory says (a test)
  - [ ] `jfl-oracle` imports no production crate
- **Impact:** none (tooling).

#### EVAL-09: E2 resolver bake-off
- **Depends on:** EVAL-07, EVAL-08, EVAL-10, BENCH-05. **Model:** deep. **Size:** L. **Parallel with:** DEC-03.
- **Cites:** plan §5.6, §9.2 (E2), §9.3; ver §7.1; ADR 0036.
- Run each candidate resolver of plan §5.6 on the resolution corpus through thin wrappers in
  `jfl-eval` (a minimal tree-sitter resolver prototype of our own written as a spike; `ktcore`, which
  is not a crates.io crate, so the card's agent first records its repository URL, pinned commit
  and licence file, and records it as not runnable if it cannot; the
  `kmp-lsp` resolver at a pinned commit; the **javac-attributed** arm, scip-java's plugin in
  EVAL-10's warm worker, timed per file), on the resolution corpus and the real-corpus cases
  (BENCH-05), feed results to `jfl-oracle`, and write `doc/eval/e2-results.md`: precision, coverage
  by construct, latency and cost per candidate, and whether a hybrid (javac for `exact`, tree-sitter
  for `possible`) beats each alone. Stack Graphs is not a candidate (archived 2025-09). A candidate
  that cannot be built or run is recorded with the reason, never dropped silently.
- **Reuse considered:** the candidates themselves are reuse: `ktcore` and `kmp-lsp` (MIT),
  scip-java's plugin; Stack Graphs dropped (archived).
- **Accept:**
  - [ ] corpus results for every runnable candidate committed, with the oracle's raw aggregate files
  - [ ] (owner) a SCIP index of the target repository produced with `scip-java` and the bake-off run against it; aggregates added
- **Impact:** none.

#### EVAL-10: E3 `javac` worker spike: our own worker with a warm javac context
- **Depends on:** EVAL-01. **Model:** standard. **Size:** M. **Parallel with:** FND-06, BENCH-05.
- **Cites:** plan §3, §9.2 (E3); ver §10; ADR 0036, ADR 0032 (amended 2026-11-17).
- Write our own small worker in `java/javac-worker/` as the spike (ADR 0036; java-language-server
  and the JDK as reference only, no copied code, since its `ReusableCompiler.java` is GPL-2.0
  with the Classpath Exception): one warm JVM keeping one javac context warm across single-file
  compiles, falling back to a fresh compiler when reuse fails, `-proc:none -implicit:none` and a
  given `-sourcepath` and classpath, class folders from earlier builds read when present, with
  scip-java's plugin 0.14.2 optionally loaded; an ECJ batch arm (`-proceedOnError`). Two questions
  answered first: does javac check method bodies of dependency sources under `-implicit:none` (if
  so, body blanking of those sources goes in; if not, it is dropped), and what does the scip-java
  plugin emit for a file with errors, at what latency. `jfl-eval e3` drives both over a list of files and reports p50, p95, RSS,
  false errors, the plugin's attribution cost and, given several worktrees' classpaths, the number
  of distinct `EnvironmentKey`s (plan §5.4). Measured on the multi-module fixture project with a
  classpath the fixture declares (no Gradle run in the sandbox); a module of the small bench
  corpus, whose classpath needs a Gradle resolve, is an `(owner)` or `bench.yml` dispatch run.
  Fineract is the real Lombok and MapStruct target: whether `-proc:none` leaves false errors on
  its generated members, and what loading the processors costs, are measured there on the same
  kind of run (criterion S2 of `doc/eval/target-criteria.md`; spring-framework runs no such processor).
- **Reuse considered:** forking java-language-server's core (ADR 0027) rejected for its GPL file
  and its autocomplete-only body erasure (ADR 0036); ECJ as a comparison arm; jdtls's javac
  backend (incubating) and NetBeans' nb-javac for ideas only.
- **Accept:**
  - [ ] fixture results committed in `doc/eval/e3-results.md` with machine facts, for javac and ECJ, on JDK 17, 21 and 25, warm reuse and the fresh-compiler fallback
  - [ ] the `-implicit:none` body-checking answer and the scip-java plugin's output and latency on files with errors recorded there, each with the fixture that shows it
  - [ ] (owner) one module of the small corpus measured the same way; aggregates added
  - [ ] (owner) run on two modules of the target repository and over 10 worktrees' classpaths; aggregates added
  - [ ] (owner) run on two fineract modules that use Lombok and MapStruct, with and without the processors loaded; false errors and cost added to `doc/eval/e3-results.md`
- **Impact:** none.

#### DEC-03: Storage tier (from E1)
- **Depends on:** EVAL-05. **Model:** deep. **Size:** S. **Parallel with:** DEC-04, DEC-05, DEC-06, EVAL-09.
- **Cites:** plan §5.5; ADR 0009.
- From `doc/eval/e1-results.md`, a draft ADR (Proposed) picking the tier of plan §5.5 with the
  numbers that decide it. The E1 spike already points the way (plan §5.5): rebuild in memory at
  start for small and medium repositories (≤ 2 s cold), persisted per-file summaries keyed by
  blake3 with Git blob ids as a pre-filter above about 10–15k files or 50 MB of Java; the draft may
  be written from the spike and confirmed by EVAL-05's run.
- **Accept:**
  - [x] ~~the draft ADR committed, citing the E1 numbers~~ not needed: the owner took the default (ADR 0038: the tier is a detail of plan §5.5, recorded there and on this card)
  - [x] (owner) the tier decided; plan §5.5 and §14 updated
- **Decided:** 2026-11-18 (owner, at the FORMAL checkpoint), the default of plan §5.5 without
  waiting for EVAL-05. Small and medium repositories: a per-view in-memory index rebuilt at open
  from a flat on-disk summary cache keyed by `SyntaxKey` (an LRU size cap, no snapshots or GC).
  Large repositories (above about 10–15k files or 50 MB of Java): persisted per-file summaries,
  reference sites kept on disk, and an in-memory name → file postings index (plan §5.5 as
  amended by the IDX-02 review). EVAL-05's numbers are recorded when they come; they reopen the
  choice only if they move a repository across a row of §5.5's table.
- **Impact:** none (decision).

#### DEC-04: Resolver and the SCIP baseline (from E2)
- **Depends on:** EVAL-09. **Model:** deep. **Size:** S. **Parallel with:** DEC-03, DEC-05, DEC-06.
- **Cites:** plan §5.6, §9.3, §10.4; ADR 0009.
- A draft ADR (Proposed) choosing the resolver (possibly a hybrid: javac-attributed `exact`,
  tree-sitter `possible`) and the coverage share M4's gate will require, per construct where it
  differs, from `doc/eval/e2-results.md`. It also says whether M4 keeps the SCIP baseline import
  (SEM-08). Where a resolver of our own lives is no longer DEC-04's to decide: the owner chose it
  on 2026-12-21 (IDX-17, option (a); plan §5.6). It is a crate per language behind
  `jfl-application`'s `NameResolver` port, `jfl-lang-java` for Java. A javac-attributed arm answers
  through the same port.
- **Accept:**
  - [ ] the draft ADR committed with the E2 numbers
  - [ ] (owner) decided; the Decisions table updated
- **Impact:** none (decision).

#### DEC-05: Semantic diagnostics in v1 (from E3)
- **Depends on:** EVAL-10. **Model:** deep. **Size:** S. **Parallel with:** DEC-03, DEC-04, DEC-06.
- **Cites:** plan §3.4, §9.3; ADR 0009.
- A draft ADR (Proposed): semantic diagnostics on every edit, or "on save, best effort", with the
  E3 numbers and the worker cap they imply.
- **Accept:**
  - [ ] the draft ADR committed
  - [ ] (owner) decided; the Decisions table updated
- **Impact:** none (decision).

#### DEC-06: `referencesMode` default and the build order after M1
- **Depends on:** nothing: both halves are decided. E0 (EVAL-04, after M1) confirms them. **Model:** deep. **Size:** S. **Parallel with:** DEC-03, DEC-04, DEC-05.
- **Cites:** plan §1.4, §2.4, §2.5, §9.2, §10; ADR 0034, ADR 0040, ADR 0042, ADR 0044.
- Two halves, both decided (below): the `referencesMode` default, and the operation priority (the order in
  which LSP operations and CLI subcommands are built), with what the CLI's skill teaches.
- **Decided (first half):** 2026-12-21 (owner, on an advisor's recommendation; ADR 0040).
  - `superset` is the default, no longer provisional. `exact` is never cut; `possible` is cut to
    the 50 nearest by default.
  - The default is the server's, for every client (`translate::DEFAULT_REFERENCES_LIMIT`).
    `initializationOptions.referencesLimit`: absent or invalid is the default, `0` is no limit, a
    positive integer is that limit.
  - LSP is best effort; the CLI is the complete, labelled interface. Hover on the declaration is
    the documented channel for the counts and for saying that the list may be cut.
  - The CLI's compact output shrinks an oversized answer to counts per file and then to a total,
    always labelled; `--json` is never cut (plan §2.4; IDX-13 builds it).
  - The LSP plugin ships short guidance for agents (`plugin/lsp/skills/navigate/SKILL.md`).
  - E0 (EVAL-04) confirms the decision instead of preceding it.
- **What reopens the first half:**
  - the client delivers long lists whole, and an uncapped E0 arm clearly beats the capped one;
  - E0 failures traced to sites beyond the cut;
  - the client renders about 10 to 15 tokens per location rather than about 56 (a longer list
    would then cost what 50 was chosen to cost);
  - SEM-03 shows `exact` lists in the tens of thousands of tokens (`exact` is never cut).
- **Decided (second half):** 2026-12-22 (owner, on an advisor's recommendation; ADR 0042). After M1:
  1. **The CLI** (IDX-13): `refs`, `sym`, `status`; then `def`, `hover`, `impls`; `sync` last and not taught to
     agents. `refs` and `def` also take a name. The compact output is what the skill teaches and ends with one line
     of counts, `complete` and why; `--json` is never cut (plan §2.4).
  2. **Who calls this:** incoming calls right after IDX-15 (IDX-35, moved up from M5); outgoing calls after SEM-03
     (REL-01), and until then an error that says why, never an empty list.
  3. **M3, then M4.** SEM-03 is not pulled ahead. A spike beside PROJ (SEM-09) looks for more `exact` from the
     resolver there is.
  4. **Not built:** the LSP operations the client's tool cannot call (plan §1.4).

  The memory lane runs beside the CLI (BOOT-08).
- **Changed, 2026-12-23** (owner; ADR 0044): **precision from source alone comes before the CLI** (lane PREC, PREC-01..PREC-09),
  with the memory lane beside it, and SEM-09 falls away. Steps 1 to 4 follow, otherwise as they are. References
  and like searches on very common names may get slower for it, inside plan §1.7's 300 ms row and with a fixed time allowance for the
  proofs; `bench-gate` red on that is the slowdown accepted, nothing wider. And `jfl lsp` may send a likely
  definition where none is proved (ADR 0045).
- **Changed, 2026-12-24** (owner; ADR 0047): **libraries and generated code (M3, lane PROJ) come after lane PREC and before the
  CLI**. Steps 1, 2 and 4 follow, then M4. PREC-09 waits until after the CLI.
- **What reopens the second half**, once E0 reports:
  - call hierarchy is 10 % or more of the LSP calls: incoming calls go ahead of M2; under about 2 %: back to M5;
  - `workspaceSymbol` dominates: `sym` and names come first in IDX-13;
  - agents ignore the CLI even with the skill: no more CLI breadth, and completeness goes into hover.
- The token cost that was weighed: common names cost about 9k, 33k and 90k tokens at p50, p95 and max
  under `superset`, and `exact` mode answers `[]` at p95, before SEM-03 (`doc/bench/README.md`,
  the list sizes; LSP-03's Done). LSP-07 added the limit and the proximity
  order; the post-SEM-03 sizes come later (SEM-03's card) and may reopen it.
  LSP-07's sizes on small (common names, p50 and p95): `superset` with `referencesLimit` 25, 50
  and 100 costs about 1.4k and 1.6k, 2.8k and 3.1k, 5.7k and 6.1k tokens, cutting 37, 34 and 30
  of 50 answers (LSP-07's Done); whether Claude Code truncates a long list itself, and shows the
  cut's `window/showMessage`, is LSP-07's (owner) check (`doc/plugins.md`).
- **Accept:**
  - [x] (owner) the first half decided: ADR 0040; plan §2.5 and the Decisions table (plan §14) updated
  - [x] the default built and pinned: `fixtures/lsp/references-default-limit.jsonl` (no `initializationOptions`, 53 possible, the 50 nearest sent, the cut said twice), `references-no-limit.jsonl` (`referencesLimit` 0, all 53), `translate::tests::should_read_the_references_limit_when_the_client_names_a_whole_number`, `::should_say_the_list_may_be_cut_when_hover_s_counts_are_complete`
  - [x] the LSP plugin's guidance ships by a documented mechanism, its number held to the constant (`crates/jfl-composition/tests/plugin.rs::should_state_the_server_s_default_limit_when_the_lsp_plugin_s_skill_guides_an_agent`; `doc/plugins.md`)
  - [x] (owner) the second half decided: ADR 0042; plan §1.4, §2.4, §2.5, §10 and the Decisions table (plan §14) updated
  - [ ] (owner) E0 confirms both halves, or reopens one by the criteria above (EVAL-04, after M1; until then both stand unconfirmed)
- **Impact:** LSP capabilities (references cut by default); distribution (the plugin's skill); fixtures; bench (`queries`).

#### DEC-02: ⛳ Go/no-go memo, the kill criterion and the speed targets
- **Depends on:** DEC-03, DEC-06, DEC-07, BENCH-03, BENCH-08 (a cold cache and memory measured on macOS), LSP-06 (its field test, stock jdtls beside it). **Model:** deep. **Size:** S. **Parallel with:** none.
- **Re-cut by the owner, 2026-12-23:** one page after the field test, in place of a memo that waited for E0 to E4. DEC-04 and
  DEC-05, with E2 and E3, are no longer its inputs: each is decided before the milestone it decides (SEM-01, SEM-04). E4 is
  not one either: the field test's scenario J starts stock jdtls in one worktree and in three (EVAL-06 stays, for ten).
- **Cites:** plan §1.3, §1.7, §9.3; ADR 0009, ADR 0028, ADR 0031.
- `doc/eval/go-no-go.md`, one page, on the kill criterion of plan §1.3:
  1. **speed beside stock jdtls** on the owner's Mac: time to a first right definition and memory, in one worktree and in three;
     the §1.7 rows on the same machine;
  2. **honest answers:** any wrong `complete`, any path of another worktree;
  3. **whether agents went back to `rg`**, and how often because an answer said `incomplete`; the three to five tasks done with
     and without `jfl`.

  **It says what it cannot show:** task success with any statistical weight, a control set, ten worktrees of jdtls, and
  anything about E2 and E3. Then the recommendation: go; a rescope, with the task-card edits it needs (agents back at `rg`
  asks for one, not for a stop); or stop, if jfl cannot beat stock jdtls on speed with honest envelopes. It never
  recommends shipping jdtls, which stays a testing and comparison arm (ADR 0028, amended).
- **The budgets of plan §1.7 are set again** from the owner's Mac, idle: they came from a cloud VM. The full index runs on
  four threads whatever the machine has, so more cores do not shorten its rows.
- A draft ADR (Proposed) records the decision and supersedes what is left of ADR 0009's order (product lanes after DEC-02).
  Work after M1 does not wait for it: ADR 0042 orders that.
- **Waits for the second field round, which has not been run; later lanes wait for neither** (the owner, 2026-12-25; `doc/eval/m1.md`, "Evidence so far").
- **Accept:**
  - [ ] memo and draft ADR committed; every number traces to a committed report, aggregates only
  - [ ] (owner) go, go with changes (a rescope), or stop, and the §1.7 targets confirmed; the ADR's status says so and `doc/tasks.md` reflects it
- **Impact:** none (decision).

### Lane IDX: M1, the shared engine

M1 (plan §10.1): syntax index, envelope, views, queries and daemon (IDX-01..IDX-12), carried to
agents first by the LSP lane (ADR 0034, LSP first). The CLI cards IDX-13..IDX-15 keep their ids
but follow in lane CLI (M2). Starts after the go decision.

#### IDX-01: Domain: paths, positions and encodings
- **Depends on:** none. **Model:** standard. **Size:** M. **Parallel with:** IDX-04, FORMAL-03.
- **Ordering:** started before DEC-02 by the owner's delegation (2026-11-17). DEC-02 now follows M1 (the owner, 2026-12-23).
- **Cites:** plan §2.3, §6.1; fnd §2.3, §4.3; ver §2, §3.
- In `jfl-domain`: validated value types for worktree-relative paths and `file://` URIs (percent
  encoding, no `..` escape), a `LineIndex` over UTF-8 bytes (LF, CRLF and a lone CR, LSP 3.17's
  set and JLS §3.4; a final line without a newline), and pure conversions between byte offset,
  (line, UTF-16 unit), (line, UTF-8 byte) and (line, scalar) in `#![no_std]` code (with `line-index` used directly if it builds under `no_std` +
  `alloc`, otherwise as the property-test oracle, ADR 0020), with typed refusals for positions past
  a line or file end and inside a surrogate pair or a multi-byte sequence. `Range` and an encoding
  tag. No I/O.
- **Reuse considered:** `line-index` (rust-analyzer) for UTF-8 ↔ UTF-16; `text-size`.
- **Accept:**
  - [x] property tests: round trips over arbitrary UTF-8 including astral characters and CRLF; offsets never split a character (`crates/jfl-domain/tests/properties.rs`, seeded, `line-index` as the oracle: it is not `no_std`)
  - [x] unit tests for each refusal and for the CLI's 1-based byte column (plan §2.3)
  - [x] `ARCH-domain-purity` green; no `unwrap`, indexing or unchecked arithmetic on inputs
  - [x] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05): BENCH-05 has no cases yet, so `just bench-domain SIZE` (divan, in process) first checks every char boundary of every corpus file against `line-index`, then times the conversions
- **Impact:** public API (domain types).

#### IDX-02: Domain: summaries, symbols, cache keys, the envelope
- **Depends on:** IDX-01. **Model:** deep. **Size:** M. **Parallel with:** IDX-04, FORMAL-04.
- **Ordering:** started before DEC-02 by the owner's delegation (2026-11-17). DEC-02 now follows M1 (the owner, 2026-12-23).
- **Cites:** plan §2.1, §2.2, §5.4; ADR 0014.
- In `jfl-domain`: `FileSummary` (package, imports, declarations with kind, name, signature,
  modifiers, Javadoc range, supertypes by name; reference sites by simple name, arity and syntactic
  shape, with comments and strings excluded), `SymbolId` (the plan §2.1 textual form, parsed and
  printed), `SyntaxKey`, `EnvironmentKey`, `SemanticKey` derivations (pure, over digests the
  caller supplies), and the `Envelope` with `exact`, `possible` (each with a `why`), `complete`,
  `incomplete_because`, `view` and `freshness`, plus a pure `completeness(visible modules, index
  state)` function that returns `complete=false` with reasons unless every input is indexed and
  fresh. Ordering: `exact` before `possible`, stable by URI and range.
- **Reuse considered:** `blake3` digests supplied by the adapters; the envelope itself has no
  published equivalent.
- **Done note (IDX-02, round 2):** the bench item was met with synthetic inputs sized from the
  corpus (spring-framework's and junit-framework's per-file declaration and identifier counts),
  not a corpus run: the envelope, completeness and summary types read no files before IDX-07.
  `just bench-domain-envelope` reports them.
- **Accept:**
  - [ ] unit tests: `complete` is `true` only when every visible module is indexed and fresh; each missing condition yields its reason
  - [ ] property test: shuffling inputs never changes the envelope's order or content
  - [ ] `SymbolId` round-trips its text form for every declaration kind (property test)
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** public API (domain types).

#### IDX-03: Protocol v1: messages, versions, frame decoder, goldens
- **Depends on:** IDX-02. **Model:** deep. **Size:** M. **Parallel with:** IDX-05, IDX-06, FORMAL-05.
- **Ordering:** started before DEC-02 by the owner's delegation (2026-11-17). DEC-02 now follows M1 (the owner, 2026-12-23).
- **Cites:** plan §2.4, §5.3, §6.6; ver §4; fnd §6; ADR 0021.
- `jfl-protocol`: the handshake (protocol major and minor, client kind), request and response
  messages for every operation of plan §2.4 and document sync (open, change, close with versions),
  typed errors, the envelope's JSON form with `schema_version` and `position_encoding`, all carried
  as JSON-RPC 2.0 payloads (method names and params) for the LSP base-protocol framing of ADR 0021,
  and a sans-io `Content-Length` frame decoder (`no_std`, about 60 lines) that checks the declared
  length against the maximum frame size before any allocation; the IPC and LSP adapters feed it
  bytes. Goldens for every message first, then the codec (golden first, rule 8).
- **Reuse considered:** `lsp_server::Message` as the JSON-RPC type in the adapters (ADR 0021);
  `serde_json` with `alloc`; `schemars` for the `--json` schema; `jsonrpsee` and `tarpc` rejected.
- **Done note (IDX-03):** the decoded envelope is a wire type (`WireEnvelope`, its `complete` a
  `ClaimedCompleteness`) with no conversion back into the domain's, so `jfl_domain::completeness`
  stays the only source of `complete=true` (`tests/claims.rs`); a `DocumentUri` keeps a URI's
  text as sent beside its `FileUri` (LSP-01's echo); the view carries the worktree root (IDX-09).
  The bench item was met with synthetic inputs sized from BENCH-03's fan-out (hits over 1,600
  files), not a corpus run: the protocol reads no source file. `just bench-protocol` reports it:
  a 10,000-location `jfl/references` response costs about 9 ms to encode and decode on the typed
  path and about 20 ms through `serde_json::Value` (1,000 locations: about 1 ms and 1.9 ms), so
  result payloads take the typed path (plan §5.3). Round 2 (review): a minor never adds a member
  `complete` covers (plan §6.6); an oversized frame is skipped and reported, not fatal; the
  cross-major contract (`jfl/handshake`'s `protocol`, -32010, `jfl/stop`) is frozen.
- **Accept:**
  - [x] golden tests for every message; a decode of an unknown field succeeds (additive) and of a different major fails with a typed error (`crates/jfl-protocol/tests/golden.rs`, `tests/compat.rs`, fixtures in `tests/fixtures/{v1,compat}/`)
  - [x] a frame over the limit is refused before allocating (a test with a lying `Content-Length`); junk and duplicate headers are refused (`src/frame.rs` tests, `tests/properties.rs::should_refuse_before_allocating_when_content_length_lies`)
  - [x] property test: encode then decode is identity for generated messages (`tests/properties.rs`)
  - [x] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05): no corpus input applies; `just bench-protocol` times encode, frame decode and envelope decode at 1k and 10k locations
- **Impact:** protocol (v1).

#### IDX-04: `jfl-process`: argv-only child runner
- **Depends on:** none. **Model:** deep. **Size:** M. **Parallel with:** IDX-01, IDX-02, FORMAL-03.
- **Ordering:** started before DEC-02 by the owner's delegation (2026-11-17). DEC-02 now follows M1 (the owner, 2026-12-23).
- **Cites:** plan §6.2, §6.5, §11; fnd §2.4, §4.4; ver §5.
- `jfl-process` (support): run a child from a program path and argv (no shell, no string splitting),
  a cleared environment plus an explicit allowlist, a working directory, a deadline, its own process
  group killed as a group on deadline or drop, stdout and stderr captured up to a byte limit (excess
  counted, not buffered), and an outcome that keeps exited, killed on deadline, failed to start and
  output-truncated apart. Also a long-lived child mode with framed stdin and stdout for the JVM
  helpers (SEM-04, PROJ-01), and a detached mode (left in the launcher's process group so the
  daemon's own `setsid` succeeds, which it cannot as a group leader; null stdin, output to a log
  file) for the daemon launcher (ADR 0021, amended 2026-11-17). The `process_runner` contract suite in `jfl-testkit`
  with a scripted fake.
- **Reuse considered:** std `Command` with `process_group(0)` (no `pre_exec`, which is `unsafe`);
  `rustix` 1.1.6 for the safe calls std lacks (the group kill, `waitid` with `WNOWAIT`, Linux's
  pidfd, `poll(2)`), so one thread waits on both pipes and the exit with no sleep (the crate holds
  no spawn or sleep grant); the daemon calls `setsid` itself (ADR 0021). `command-group` and
  `process-wrap` rejected: they add the group and kill-on-drop that `process_group(0)` and
  `killpg` already give, and neither bounds output or enforces a deadline without threads;
  `daemonize`/`fork` rejected. macOS has no safe exit descriptor (rustix's `kevent` is
  `unsafe`), so there a wait is cut into 5 ms slices between checks of the leader.
- **Accept:**
  - [x] integration tests: a child that ignores SIGTERM is killed with its group at the deadline; a grandchild does not survive; an argument with spaces and quotes arrives intact; the environment holds only the allowlist
  - [x] the contract suite passes for the fake and the real runner and fails for a deliberately broken runner
  - [x] clippy's lists refuse `std::process` in every crate without the grant (FND-02's negative case still passes)
  - [x] runs on the bench corpus (small at least, `just bench-process small`: the git adapter's two reconcile calls in the small corpus, through `jfl-process` and std) and reports the metrics it affects; no real-corpus case applies (the crate reads no Java)
- **Impact:** public API (support crate).

#### IDX-05: Git adapter: roots, identity, freshness stat, changed files
- **Depends on:** IDX-01, IDX-04. **Model:** standard. **Size:** M. **Parallel with:** IDX-03, IDX-06.
- **Cites:** plan §4.1, §4.3, §4.6; ver §5; ADR 0017, ADR 0024.
- `RepoProbe` port in `jfl-application`; `jfl-adapter-git`: the innermost worktree root of a path
  (cached per directory prefix), the common directory, the `HEAD` and index files to stat for a main
  or linked worktree, the changed files since a tree (`diff --name-only`, `status -z`, parsed
  defensively). Per ADR 0024: the `git` CLI through `jfl-process` on the reconcile path and
  stat-only files on the hot path; this task measures the spawn cost. The `repo_probe` contract
  suite with a scripted fake; `jfl-testkit` builders for temporary repositories with linked
  worktrees under `.claude/worktrees/`.
- **Reuse considered:** the `git` CLI (ADR 0024); `gix` (linked-worktree gap) and `git2` (C build)
  rejected for now.
- **Accept:**
  - [x] contract suite green for fake and adapter; a broken fake fails it (`jfl_testkit::contracts::repo_probe`, 20 cases against `FakeRepoProbe` and, in `crates/jfl-adapter-git/tests/contract.rs`, real `git`; seven broken implementations each fail exactly their cases)
  - [x] integration tests: a path in a nested linked worktree resolves to it, not the parent; checkout, stash, reset and commit each change the stat and the changed-file set (`tests/worktrees.rs`, `tests/stat_set.rs`; staging moves the stat only)
  - [x] the spawn cost per command measured on the fixtures and the small bench corpus, recorded in the commit body (and an amendment of ADR 0024 if it changes the decision): `just bench-git SIZE`, numbers in `doc/bench/README.md`; they do not change the decision (ADR 0024 amended 2026-11-18 for the configuration it reads, not the numbers)
  - [x] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05): BENCH-05 has no cases yet, so `just bench-git SIZE` first checks that `tracked_java` of the corpus checkout is exactly `git ls-files '*.java'`, that a tracked file resolves to the checkout and that a status leaves the stat set unmoved (small and medium agree)
- **Impact:** dependency graph.
- **Decided (IDX-05):** the stat set is `$GIT_DIR/HEAD`, each loose ref a symbolic `HEAD` leads to
  (a commit or `reset --soft` moves only the branch's ref), the common directory's `packed-refs`
  and `$GIT_DIR/index`; absent files are recorded as absent. Each file is stat'ed before it is read,
  and only one stat calls regular is opened. A reftable repository is refused
  (`ReftableUnsupported`) until a pinned git lets a test pin its set. `StatRecord` carries device, inode,
  size, mtime and ctime with nanoseconds, and `settled_before` is the racy-mtime rule.
- **Decided (IDX-05):** the directory walk to the innermost root is redone on every call (one
  `lstat` per level, about 20 µs on the corpus, crossing filesystem boundaries); only Git's
  confirmation of a root is cached per root, keyed by a `.git` directory's (or a linked
  directory's) device, inode and `config` stat (never its times, which every `git add` moves) or a
  `.git` file's whole stat. Before any spawn, a `.git` that Git could not open (no regular `HEAD`,
  a missing gitdir, a FIFO, a dangling link) is refused, re-checked by stat on every request. A
  refusal the repository's structure decides is cached; a deadline or a failed or killed `git` is
  retried on the 1st, 2nd, 4th, 8th, … request after it (at most every 1024), with no clock. A directory holding a `.git` entry of any type, links not followed, is a nested root:
  `jfl_application::source_tree::nested_root`, the one rule the fs walk and resolution share. A cached directory prefix would miss a `git init`
  or `git worktree add` inside it, which no hint announces (ADR 0017, amended 2026-11-18).
- **Decided (IDX-05):** `git` runs with no system or user configuration, ignore or attributes
  file, `GIT_OPTIONAL_LOCKS=0`, `GIT_NO_REPLACE_OBJECTS=1`, and no command the repository's
  configuration names (`core.fsmonitor`, hooks, every filter driver turned off before `diff` and
  `status`, external diff, textconv, lazy fetch, bare-repository discovery); `jfl-adapter-git`'s
  `cli` module lists each (ADR 0024, amended 2026-11-18). A user's global `safe.directory` no
  longer applies.
- **Left to IDX-09 (IDX-05):** take `snapshot` before `changed_since` (the port doc says why); read
  the wall clock before `snapshot` and compare with `GitSnapshot::settled_before` (on NFS or SMB,
  cover the server's clock skew or treat the files as never settled); pass the last `head_tree` back as the base; treat
  `ChangedFiles::everything`, an error or `unrepresentable > 0` as a rescan; union the listing with
  `tracked_java`. `status` with optional locks off cannot refresh a racy index, so it rehashes those
  entries on each call; `--untracked-files=all` is three quarters of its cost on medium (39 ms
  against 10 ms with `no`): if the watcher's hints and the listing are trusted for untracked files,
  a parameter can drop it. The `repo_probe` fake cannot yet be told to fail with an I/O error as ver
  §5 asks: add that when the views driver needs it. A reftable repository is refused today; IDX-09
  or IDX-15 lifts the refusal once a pinned git (≥ 2.45) lets a test pin the stacks' `tables.list`.

#### IDX-06: FS adapter: scanning, nested-worktree exclusion, watcher hints
- **Depends on:** IDX-01. **Model:** standard. **Size:** M. **Parallel with:** IDX-03, IDX-05.
- **Cites:** plan §4.2, §4.3, §11; ver §5; ADR 0017.
- `SourceTree` port; `jfl-adapter-fs`: list `.java` files under a root, skipping directories with
  a `.git` file or directory, `.claude/worktrees/`, build output directories and symlinked
  directories that leave the root; read bounded bytes; stat (mtime, size, inode); a watcher
  (`notify` 8.2 with `notify-debouncer-mini`) whose events are hints with overflow reported; the
  walk on `ignore` (`.gitignore`-aware). The `source_tree` contract suite.
- **Reuse considered:** `notify` and `ignore` (ripgrep's walker); `watchman_client` (old
  dependencies, needs watchman) only as a later optional backend; `notify` 9 when final (REL-02).
- **Accept:**
  - [x] contract suite green for fake and adapter; a broken fake fails it (`jfl_testkit::contracts::source_tree`, 20 cases; nine broken implementations in its tests; `crates/jfl-adapter-fs/tests/contract.rs`)
  - [x] the nested-worktree fixture (a main checkout with three `.claude/worktrees/*`) lists each file once, under its own root (`crates/jfl-adapter-fs/tests/worktrees.rs`, real `git worktree add`)
  - [x] a symlink to a directory outside the root is not followed (integration test: `tests/symlinks.rs`, the walk and the watcher)
  - [x] CC0-1.0 (`notify`) and Unlicense (`ignore`) accepted by `deny.toml` as plan §16.2 lists; `notify`'s Linux backend `inotify`/`inotify-sys` is ISC, a per-crate exception (ADR 0019, amended 2026-11-18)
  - [x] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05): BENCH-05 has no cases yet, so `just bench-fs SIZE` first checks that the listing of the corpus checkout is exactly `git ls-files '*.java'` (small, medium and lombok agree), then times it
- **Decided (IDX-06):** no `notify-debouncer-mini`: it drops the backend's overflow event (no path)
  and feeds its thread through an unbounded channel; a bounded, coalescing hint queue in
  `jfl-application` replaces it (ADR 0019, amended 2026-11-18). The port is a native `async fn`
  trait (fnd §4.4) whose adapter runs its blocking jobs on an injected `BlockingPool` (plan §6.4).
  Build output is `build`, `target`, `out` or `bin` only beside a build file, plus `.gradle`:
  spring-framework has a package named `build`.
- **Decided (IDX-06 review, orchestrator):** watch, then hint. On Linux the adapter keeps one
  non-recursive inotify watch per directory the exclusion rules accept (none for `.git`, nested
  worktrees and repositories, `.claude/worktrees/` or build output) and watches a new directory
  (and what the rules accept below it) before its hint is handed out; a directory it cannot watch
  is a `Rescan(WatcherError)`. macOS keeps one recursive FSEvents stream. A pending rescan keeps
  every reason, and the end of a watch is a last `Rescan(WatchEnded)`. The extension rule of
  `hint_excluded` applies to files only (`java.base` is a directory).
- **Left to IDX-09 (IDX-06):** the walk honours `.gitignore` as ripgrep does, so a tracked `.java`
  file that also matches a `.gitignore` pattern is neither listed nor reported as a gap (Git keeps
  tracking it), and neither is a tracked file under a skipped build-output directory (`bin/`,
  `out/` beside a build file). The view unions the listing with the repository's tracked files
  (`RepoProbe`), skipped `BuildOutput` directories included, before it can answer
  `complete=true`; `just bench-fs` shows the corpus has no such file. The watcher's own gaps are
  IDX-09's obligations (its card).
- **Impact:** dependency graph.

#### IDX-07: Syntax adapter: tree-sitter summaries and the golden Java corpus
- **Depends on:** IDX-02. **Model:** deep. **Size:** L. **Parallel with:** IDX-08.
- **Cites:** plan §2.1, §2.2, §5.4, §11; ver §2, §4, §8; fnd §3.3; ADR 0022.
- `SyntaxIndexer` port; `jfl-adapter-java`: `tree-sitter` with `tree-sitter-java-orchard` parsing
  into `FileSummary` through our own `tags.scm` and `locals.scm` (nvim-treesitter's locals as the
  Apache-2.0 start, with attribution), syntax errors as diagnostics with ranges, comments and
  strings excluded from reference sites, Javadoc attached to declarations, method references matched
  by name only; bounded input size and depth, no panic on any bytes. `fixtures/java/summaries/`
  goldens for every corpus file (golden first), `fixtures.lock` and the `ARCH-fixtures-lock` rule
  (fnd §3.3). The `syntax_indexer` contract suite (canned fake vs adapter).
- **The switch-back boundary** (ADR 0022, amended 2026-11-17; about 1–2 days more):
  `tree-sitter-java-orchard` pinned exactly (`=`), and upstream `tree-sitter-java` as a
  dev-dependency; only `jfl-adapter-java` names grammar nodes and fields; `tags.scm` and
  `locals.scm` per grammar; every node kind and field name the adapter uses resolved into a table
  at indexer start-up, failing loudly with the missing name; a synthetic per-feature Java corpus
  (`fixtures/java/grammar/`, one file per feature: records, sealed types, switch patterns, text
  blocks, `import module`, flexible constructor bodies, annotations in every position) parsed by
  both grammars against per-grammar golden summaries, with the known upstream gaps in a committed
  list; the grammar's crate name and exact version in `SyntaxKey`.
- **Reuse considered:** `tree-sitter` + `tree-sitter-java-orchard` (ADR 0022); `tree-sitter-tags`
  rejected (hides ranges and scopes); `java-lang` too new.
- **Decided (orchestrator, IDX-01 review):** check the grammar for a CRLF-terminated line comment: a
  token ending on the `\n` of a `\r\n` is refused by `LineIndex` (`InsideLineTerminator`), so the
  adapter ends such a range at the line end (before the `\r`), with a test on a CRLF fixture.
- **Decided (orchestrator, IDX-01 review):** strip a leading UTF-8 BOM when reading a file from disk,
  before indexing, as editors drop it from document text; a test with a BOM fixture.
- **Decided (orchestrator, IDX-02 review):** before interning any name (declaration or reference
  site), decode `\uXXXX` escapes and drop the identifier-ignorable characters of JLS §3.8 (`Cf`,
  such as U+200B and U+FEFF), so that one identifier has one spelling and a reference spelled
  otherwise still matches its declaration; `SymbolId` names admit more than Java's identifier
  characters, and this extraction step is what keeps them Java's.
- **Decided (orchestrator, IDX-02 review):** `Declaration::signature` is the header as written,
  white space collapsed, *with* its annotations and their arguments and without body, Javadoc or a
  field's initializer; `annotations` lists their names; `permits` names go to `permits`, never to
  `supertypes`; parameter types go through `jfl_domain::erase_parameter_type` with the type
  parameters in scope (method first, then each enclosing type), so a type variable erases to its
  first bound.
- **Decided (orchestrator, IDX-02 review):** reference sites leave out uses bound to locals and
  parameters, using `locals.scm` (plan §5.5's memory decision); a use whose binding is unclear stays.
- **Deferred (IDX-07, 2026-11-18):** `fixtures/java/projects/` and `fixtures/java/resolution/`
  do not exist yet (EVAL-07's); `crates/jfl-adapter-java/tests/goldens.rs` covers every `.java`
  under `fixtures/java/`, so their summary goldens are written, reviewed and locked when EVAL-07
  lands them. BENCH-05's real-corpus cases have not landed either; the adapter ran on the corpus
  (`just bench-syntax`: no file refused, none with a syntax error).
- **Accept:**
  - [ ] summary goldens match for every file of `fixtures/java/projects/` and `fixtures/java/resolution/`
  - [ ] property test: arbitrary bytes and mutated corpus files never panic and finish within a bound
  - [ ] `ARCH-fixtures-lock` fails on an edited golden with a stale lock (negative fixture)
  - [ ] both grammars parse the per-feature corpus to their goldens in the test stages and CI; a gap that opens or closes without the known-gaps list changing fails the test
  - [ ] a node or field name missing from the loaded grammar fails start-up naming it (test with a renamed name)
  - [ ] the tree-sitter dependencies (C code) named in the external allowlist, `deny.toml`'s build-script allowlist and the commit, with their licences
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** dependency graph; fixture corpus.

#### IDX-08: Summary store at the DEC-03 tier
- **Depends on:** IDX-02, DEC-03. **Model:** standard. **Size:** M. **Parallel with:** IDX-07.
- **Cites:** plan §5.4, §5.5, §5.10; fnd §6; ver §5; ADR 0025.
- `SummaryStore` port; `jfl-adapter-store` at the tier DEC-03 chose (decided 2026-11-18: for
  small and medium repositories a flat on-disk cache keyed by `SyntaxKey` with an LRU size cap,
  read into a per-view in-memory index at open; for large ones, above about 10–15k files or 50 MB
  of Java, persisted per-file summaries with reference sites on disk and an in-memory
  name → file postings index) on the crates of ADR 0025 (`blake3` keys,
  `postcard` blobs in our content-addressed directory, `fst` for names, `rusqlite` from the second
  tier): a versioned header (a different version is
  discarded, never migrated), atomic writes (temporary file and rename), a torn or corrupt entry
  treated as a miss. The `summary_store` contract suite.
- **Reuse considered:** `rusqlite`, `fst`, `postcard`, `blake3` (ADR 0025); cacache's layout copied,
  not the crate; `redb` the runner-up; `bincode` (unmaintained) and `rkyv` (unmeasured) rejected.
- **Decided (orchestrator, IDX-02 review):** on the large tier, reference sites stay in the
  persisted summaries and are not held in memory; memory holds a name → file postings index, and
  a `refs` query loads the files its name lists (plan §5.5). The §1.7 syntax-tier RSS budget
  (≤ 250 MB on elasticsearch) is unchanged; whole summaries in memory project to about 311 MiB
  there (325 MiB with IDX-02's final 80-byte declarations).
- **Decided (IDX-08, 2026-11-18):** the reference-name postings are a sorted name table, not
  `fst`, because they are rebuilt at every open and an `fst` build cost about 50 ms more on
  spring-framework for no faster lookup (plan §5.5). `fst` stays ADR 0025's choice for
  `workspace/symbol` (IDX-10); `rusqlite` is not taken at this tier.
- **Accept:**
  - [x] contract suite green for fake and adapter; a broken fake fails it
  - [x] a truncated entry on disk is a miss, never a corrupt summary (integration test)
  - [x] the cap evicts least-recently-used entries (test on fake clock)
  - [x] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** cache format (v1).

#### IDX-09: View registry, generations and freshness (views driver)
- **Depends on:** IDX-05, IDX-06, IDX-07, IDX-08, FORMAL-03. **Model:** deep. **Size:** L. **Parallel with:** LSP-01.
- **Cites:** plan §4, §7.1; ver §6; ADR 0007, ADR 0017.
- In `jfl-application`: the view registry (a view per worktree root, opened on first request),
  reconcile (watcher hints and the per-request stat start it; changed files re-summarised through
  the store), generations built beside the published one and published atomically, requests that
  pin a generation, `sync` as a barrier. Model first: `formal/views.qnt` exists (FORMAL-03); write
  the `views` conformance driver in `jfl-conformance` over the registry with testkit fakes, then
  the code; the negative control (publish before the last summary is stored) fails at its named
  step.
- **Obligations from `formal/views.qnt` and ADR 0037 (Accepted, owner, 2026-11-18; doc/formal-models.md lists
  them with the model's names):** watch, then scan, then publish (at open, start and every
  re-established watch); scan each new directory after adding its watch; treat an `add_watch`
  error (ENOSPC, EMFILE), `IN_IGNORED`, `IN_DELETE_SELF`, `IN_UNMOUNT`, `IN_Q_OVERFLOW` (every
  view on the instance) and FSEvents' drop, `RootChanged` and `EventIdsWrapped` flags as losses
  that leave the view uncertain until a full scan started after the watch is back; check the
  filesystem type with `statfs` and never claim `complete` on network, FUSE or overlay
  filesystems (NFS, SMB, sshfs, 9p, virtiofs, an overlayfs lower layer); apply git's racy-mtime
  rule in every stat; a cookie per request through the in-order event stream, the cookie and the
  view's files on one inotify instance or FSEvents stream with no debouncer or other reordering
  layer between (`FSEventStreamFlushSync` on macOS); a read stamp on every summary and a second
  cookie at the pin when the pinned generation holds a summary read after the first (at most two
  round trips per completeness-claiming request, measured against plan §1.7's 100 ms freshness
  target), so a complete answer is a snapshot of one real disk state; re-stat `HEAD` and the
  index at the pin (a linked worktree's live under the common directory's `worktrees/<name>/`);
  writes through a writable `mmap` are an accepted limitation (ADR 0037). The driver observes the
  view identity of each pin, read and completeness, and every type of its observation, nested
  ones included, uses `deny_unknown_fields` and a derived `PartialEq`.
- **Reuse considered:** `salsa` weighed and deferred (per-process database, experimental
  persistence); turborepo's cookie file to prove the watcher caught up for `sync`.
- **As built (IDX-09, slice 1, 2026-11-18):** the registry's core, `jfl_application::views`,
  does no I/O: each method is one transition of `views.qnt` with the model's guards (a step the
  model does not enable is a `ViewError`), generic over what a stat sees of a file (`FileSeen`:
  the stat and the racy rule) and of `HEAD` and the index, and a summary's key; generations are
  `Arc`s a pin keeps while the next publishes; the pin computes completeness through IDX-02's
  `completeness` over the request's own view, adding `PendingChanges` (cookie not back, a late
  read, dirty paths, a due rescan, a build, a moved `HEAD` or index), `NotWatched` and
  `WatcherLostEvents` (two `IncompleteReason`s added, as the mapping asked). The `views` driver
  (`jfl-conformance`) replays the model over it with the scripted world (tree, watcher, store)
  beside the driver, every observed type `deny_unknown_fields` with derived `PartialEq`; no
  model change. Two negative controls: the registered one shows the registry a store lagging by
  its last write and diverges at `publish` (`NotStored`); the second publishes each build as it
  starts and diverges at `reconcileStart` (`doc/formal-models.md`). A core with the ports inside
  was not taken: the model's steps are finer than a port call. Round 2 (review): a cookie event
  carries its cookie's stamp and only the latest queued cookie's counts (a real cookie raises
  several events); a rescan takes the view's listing, reads new paths and certifies only with
  one (file creation is not modelled: `doc/formal-models.md`, "Not modelled yet"); a module
  count `ModuleIndex::new` refuses is incomplete, never empty. `just bench-views` measures it on
  the corpus (`doc/bench/README.md`).
- **As built (IDX-09, slice 2, 2026-11-19):** `jfl_application::view_service`, the async shell
  over the ports (`SourceTree`, `RepoProbe`, `SyntaxIndexer`, `SummaryStore`, and a new
  `WallClock` port: the time read before each stat, the cookie's deadline). A request resolves its
  file's innermost worktree and opens that view before it starts (the bind hazard); a view opens
  by `statfs` (`SourceTree::filesystem`; only an allowlist of local filesystems is watched, so
  network, FUSE, overlay and unknown ones answer `NotWatched`), watch, the clock, `HEAD`'s stat
  set, the listing unioned with `tracked_java` (nested worktrees, repositories, agent worktrees and
  links left out, build output kept), then publish; its files are read and summarised four at a
  time on the ports' pool (`ServiceConfig::parallelism`), and stale cookies older than a minute
  are swept first (`SourceTree::sweep_cookies`: regular files of a cookie's exact name, never
  through a link). Hints: a `.java` file the view holds is a file event, any other path (a new
  file, a directory, `.gitignore`, a build file) a rescan, this daemon's cookie its request's
  barrier, another daemon's ignored; a `Rescan` that `degrade_the_watch()` is `watch_lost` and
  the view is watched again at once (`watch_restored`, so the next rescan lists after the watch is
  up), any other `overflow`; either loses the view's queued cookies. Every rescan takes the
  listing. **A parent never holds a nested view's file, and is never handed a hint under a nested
  root** (the slice-1 obligation, met): each view keeps the nested roots its last scan skipped and
  the views opened inside it since, and drops a hint under one; a hint for a file the view does
  not hold asks for a rescan rather than a read (it may be under a worktree just created or a
  `.gitignore`d directory); a listed rescan leaves out of the build every path outside the listing
  unioned with the tracked files (`ViewRegistry::exclude`, not a model transition: the model's
  views index fixed paths), so anything that leaked in leaves, while a tracked file deleted on
  disk stays as an absent entry; a view opened inside an open one makes the parent rescan
  (`tests/view_service.rs`: `should_keep_a_nested_worktree_file_out_of_the_parent_when_it_is_edited`,
  `should_keep_a_new_worktree_out_of_the_parent_when_it_is_created_under_it`,
  `should_keep_an_ignored_file_out_of_the_view_when_it_is_hinted_or_asked_for`,
  `should_drop_a_nested_view_s_files_from_the_parent_when_the_nested_view_opens`). A directory on
  another device than the root (a mount point) is not walked and is a gap
  (`UnlistedReason::OtherFilesystem`: `jfl-adapter-fs/tests/files.rs`), so a network mount inside a
  worktree is never trusted as watched. The cookie (`SourceTree::write_cookie`:
  `.jfl-cookie-<owner>-<stamp>` created 0600 in the view's root and removed at once, through the
  view's own watch; a file already of that name is left alone and `-<attempt>` is appended) is
  waited for with a 200 ms deadline, `cookie_lost` when it passes. The cookie file exists for the
  microseconds between its create and remove: another watcher of the worktree sees it come and
  go. The Git observation (`GitObserved`) puts `HEAD`, the
  ref it names and `packed-refs` in the registry's `head` and the index in its `index`, settled
  by the racy rule. Each generation entry carries its summary (`Summary`), so the store's cap
  evicting an entry between its summary and the publish never sticks a build; the store is the
  cache a view opens from. A file the indexer refuses or that cannot be read, and every gap of the
  listing, is `ModulePartlyIndexed`. Core changes: `Pin::complete_view` is the root
  `completeness_at` read; `ViewRegistry::forget` drops a finished request and its pin (the shell
  forgets each request it finishes). The `repo_probe` fake fails every call on request
  (`fail_with`); the `source_tree` fake answers a filesystem kind, writes or loses cookies and can
  break its watches; the contract gained `reports_a_local_filesystem` and
  `cookie_follows_earlier_changes` (a tree on the port's defaults fails both). The store's
  directories are created 0700; a read that missed a racing write re-checks under the lock before
  forgetting the entry, and a discard removes the file only while it still holds the torn bytes it
  was given (a rewrite can get the freed inode back, so the inode cannot tell). The protocol golden
  `jfl.definition.response.unwatched` words the two new reasons. The reference machine
  (`tests/views_machine.rs`, plain `proptest`, 512 cases of up to 80 steps at a fixed seed) checks
  every step's acceptance, every generation and every pin's completeness against an independent
  model, and that a complete answer is a snapshot of one disk state since the request started.
  Its generator mixes in late-read fragments (a request, writes behind its cookie, the deliveries,
  a reconcile, the pin), also a named test
  (`should_refuse_complete_when_a_reconcile_read_after_the_cookie_published_a_mix`): dropping the
  late-read rule from the registry alone fails both on the reference's completeness, and dropping
  it from the registry and the reference fails both on the snapshot check, which restates no
  rule. **Decided (IDX-09, slice 2):** a rescan
  re-stats every indexed file and lists the view; it does not narrow the work with
  `changed_since`, whose `status` alone costs more (39 ms on medium) than every stat (9 ms), so
  IDX-05's ordering obligations for it do not arise (the clock is still read before every
  snapshot). `just bench-views` measures the shell on the corpus (`doc/bench/README.md`): cookie
  round trip p50 0.026 ms, p95 0.050 ms on medium; a cold open 5.7 s with four parses at once
  (12.8 s one at a time).
- **As built (IDX-09, slice 3, 2026-11-19: the cold open's speed, plan §1.7):** profiled first
  (`just bench-views` now prints each stage of a cold open alone on 1 and 4 threads). On medium the
  parse is the floor (1.92 s on four threads); a store write cost 1.5–3 s on the way to the publish
  and did not scale across threads; the reads, hashes and store calls ran on one thread. Three
  changes: **the store is written after the publish** (`ViewService::write_back(budget)`, four
  writes in flight; a summary the indexer made is looked up in memory before the store until then,
  and an empty store is not asked), which changes no model transition, since a generation holds its
  own summaries (slice 2) and the model's `store` is them; **every port runs on the blocking pool
  with 16 files in flight** (`ServiceConfig::parallelism`: each step is a hand-off, 66 µs on this
  VM, so the pool needs more files in flight than threads); and **the open answers before the whole
  view is read**: a view of more than `ServiceConfig::open_whole` (256) files reads only the
  request's directory and publishes every other file as `Summary::Pending`, a gap under a racy
  entry, so the answer is `ModulePartlyIndexed` and no stat proves such a file fresh;
  `ViewService::settle` reads the rest as one build of shell-made file events. A request on a
  pending file reads just that file. The source bytes held by the files in flight are capped
  (`ServiceConfig::read_budget`, 32 MiB; a larger file is read alone), and so are the summaries
  waiting for the store (`ServiceConfig::unwritten_cap`, 65,536; past it a summary is not kept for
  the store). The open is the model's `init`. A pending entry is the model's entry at the listed
  version with a racy summary, plus a coverage gap the model does not contain; the guard is the
  shell's coverage rule (`count` and `indexed < files`), and atomic publish holds only when a
  declared gap counts as stored (`doc/formal-models.md`, "The open in two steps"). No transition
  is added, and `views.qnt` is unchanged (the review agreed). Tests: `tests/view_service.rs`
  (`should_answer_partly_indexed_and_then_complete_when_the_open_defers_the_rest`,
  `should_read_only_the_requested_file_when_a_request_finds_it_pending`,
  `should_settle_from_the_disk_when_a_pending_file_changes_before_settle`,
  `should_read_every_pending_file_when_sync_runs_before_settle`,
  `should_store_the_summaries_only_when_written_back`,
  `should_index_the_same_content_once_when_a_second_view_opens_before_the_write_back`,
  `should_drop_a_pending_file_from_the_count_when_it_is_deleted_before_settle`,
  `should_keep_at_most_the_cap_for_the_store_when_more_summaries_wait`); counting a pending file
  as indexed, or letting a stat prove it fresh, fails two of them each. `bounded`'s limit and the
  read budget have unit tests (removing the limit fails the first). Measured
  (`doc/bench/README.md`, medium, the other lane idle, median of three), against 5.7 s for the
  whole open before:
  - after a page-cache drop (`just bench-views medium cold`, plan §1.7's meaning of cold): first
    answer 385 ms, under the 2 s row; whole view published 2,742 ms, **over the 2.5 s row**;
  - with a warm page cache and an empty store: 194 ms and 2,207 ms;
  - small, after a drop: 133 ms and 524 ms.
  Under a neighbour's build (load 3 to 4) the parse alone takes 2.5 s. **Reuse considered:** `rayon` (in the graph through
  `jfl-bench` only) for the parse; not taken, because the ports already run their blocking work on
  the injected `BlockingPool` (fnd §4.4), so the parallelism belongs to that pool, and
  `jfl-application` holds no spawn grant; the shell bounds what it keeps in flight with its own
  small `bounded` combinator, std only (`futures`' `buffer_unordered` is not in the graph).
- **Decided (orchestrator, 2026-11-18):** not `proptest-state-machine`, whose `proptest` default
  features bring 16 crates the workspace keeps out; the reference machine is written over plain
  `proptest`, std only.
- **Left after slice 2 (IDX-09):** lifting the reftable refusal (`ReftableUnsupported`) once a
  pinned git (≥ 2.45) lets a test pin the stacks' `tables.list`, here or IDX-15; a model action
  for a pin whose cookie deadline passes (today a deadline is `cookie_lost`, which the model's
  `dropEvent` of a cookie covers; `doc/formal-models.md`, "Not modelled yet"), model first;
  `FSEventStreamFlushSync` on macOS, which `notify` does not expose (a cookie there waits for the
  stream's latency, bounded by the deadline); **the full syntax index after a page-cache drop is
  over plan §1.7's 2.5 s on medium** (2,742 ms against 2,207 ms warm; **moved to IDX-19**). About 170 ms of the
  difference is before the first answer (the cold walk, the watch, `git`); about 300 ms is
  `settle`'s reads, which a larger pool (6 or 8 threads) did not hide. The rest of the gap is the
  parse (1.9 s on four threads, against E1's 1.04 s warm for its lighter extract): a faster
  summary, or prefetching reads behind the parse, before M1 (orchestrator's decision of
  2026-11-19 stands); after slice 3, **the daemon's part of the cold open (IDX-12, LSP-02 wiring):**
  - call `settle` as soon as the request that opened a view has its answer;
  - call `write_back` in slices between requests (each write holds the service; a medium cold
    open's writes take 1.5–4.3 s on this VM, after the publish);
  - bind the open's, `settle`'s and the rescan's bulk work to one bounded blocking pool;
  - **keep a request's own stats inline by default** (decided by the orchestrator, 2026-11-19). A
    stat costs a few µs and the pool's hand-off 66 µs: on the pool a request takes 0.3 ms p50
    against 0.06 ms inline. A move onto the pool must show it does not regress the M1-gated
    request rows;
  - **never cancel `settle`, a reconcile or a request mid-flight.** A dropped future between
    `reconcile_start` and `publish` leaves the build set, and every later reconcile fails with
    `BuildActive`; `settle` holds that window for about 2 s on medium. Otherwise the build must
    be aborted (with the abort transition below, model first);
  - wire `ServiceConfig::read_budget` and `unwritten_cap` to the tier's memory budget.

  Also left: a cheaper store write (one file per entry, renamed under the store's lock, costs
  30–250 µs an entry here depending on order and what the disk did before) for IDX-08's store or
  DEC-03's large tier; the 2.5 s row under a neighbour's load (the parse alone is 1.9 s quiet,
  2.5 s at load 3 to 4) and on CI hardware (EVAL-05); an abort transition
  for a request that fails after `request_start` (it stays `Waiting`, holding no pin; model
  first); the reference machine never draws a racy stat; the large tier's summaries on disk
  rather than in each
  generation (DEC-03, IDX-11); requests served one at a time (`&mut self`; the daemon, IDX-12,
  serialises them); a hint that names a directory costs a full rescan; the backend gaps the
  shell cannot see (`notify` drops `IN_UNMOUNT` and `IN_IGNORED`; FSEvents' `RootChanged`) stay
  the fs adapter's (IDX-06's list; 2026-12-21: since DEP-07 `notify` 9 reports `IN_UNMOUNT` and
  FSEvents' root changed, and since IDX-20 both are lost watches, see obligation 3 below); placing the store's root under the daemon's 0700 state
  directory is the daemon's wiring (IDX-12; the store creates its own directories 0700).
- **Accept:**
  - [x] `conformance-replay` replays the `views` regression and generated traces green (`crates/jfl-conformance/src/views.rs`; the seven regression traces, and 10 × 30-step generated traces at each `check`'s seed; seeds 0x1 to 0x5 also run)
  - [x] the negative control fails at the expected step (`tests/replay.rs::should_diverge_at_the_reconcile_when_the_views_control_publishes_early`: step 3, `reconcileStart`)
  - [x] component tests: a request pinned to N while N+1 publishes answers wholly from N; a `sed -i`-style write seen by the stat is in the answer without `sync` (`crates/jfl-application/tests/views.rs`)
  - [x] a `proptest-state-machine` test of the registry (open, reconcile, publish, pin, `sync`) against a reference machine (ADR 0007, amended; ver §6.4), over plain `proptest` (Decided above): `crates/jfl-application/tests/views_machine.rs`
  - [x] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05): `just bench-views SIZE` (small and medium, `doc/bench/README.md`); BENCH-05 has no cases yet, and every request over the unchanged corpus came out complete
- **Obligations from the watcher (IDX-06 review), with FORMAL-03's (watch, then scan; a loss on a
  watch error; a filesystem-type check; racy mtimes):** hints are not a complete record, so a view
  answers `complete=true` only from what it scanned or stat'ed, never from the absence of a hint.
  - Watch, then scan: open a view by `watch` and then `list`; on a new directory's hint, scan it
    (the adapter has watched it by then); on any `Rescan`, rescan the view.
  - A `Rescan` whose reasons `degrade_the_watch()` (a directory that could not be watched, the
    watch ended) leaves the view unwatched in part: treat it as unwatched (restart the watch,
    rescan, and stat on every request) until a fresh watch has been established.
  - Gaps the backend does not report: `notify` ignores inotify's `IN_UNMOUNT` and `IN_IGNORED`
    (a watched directory's filesystem unmounted, a watch the kernel dropped); FSEvents never
    reports the root moved or deleted (`notify` does not ask for `RootChanged`); network and FUSE
    filesystems may deliver no events (refuse to rely on the watcher there, after a `statfs`
    filesystem-type check); and a directory created during the first walk is seen by the listing
    that follows the watch, not by a hint.
    - *2026-12-21 (DEP-07):* `notify` 9 now reports `IN_UNMOUNT` (as `Remove(Other)` at the
      directory, info `"unmount"`) and FSEvents' root moved or deleted (info `"root changed"`);
      `IN_IGNORED` is still consumed. Both are hinted, not yet a lost watch: IDX-20 maps them.
    - *2026-12-21 (IDX-20):* both are now a lost watch: the handler reports each as
      `Rescan(WatcherError(Other))`, which degrades the watch, so the view service re-watches and
      rescans. `IN_IGNORED` stays consumed by `notify`.
    - *2026-12-21 (IDX-20's review), known limitations:* FSEvents' `EventIdsWrapped` is ignored
      by `notify` (events at or below a watch's `since` are dropped), so a wrap of the global
      64-bit event-id counter could drop events unreported: practically unreachable, no card. The
      root's own `IN_DELETE_SELF` is a `Rescan(Unnamed)`, an overflow rather than a lost watch:
      safe only because a cookie written into an unwatched root never returns, so the answer is
      `cookie_lost` and incomplete. A filesystem mounted inside a watched view after its last
      listing raises no inotify event at all: **IDX-22**.
    - *2026-12-21 (IDX-22):* a change of the process's mount table at, below or above a view's
      root is now a lost watch on Linux: the watch polls `/proc/self/mountinfo` for `POLLPRI`
      before it hands out each hint (`jfl_adapter_fs::mounts`), so the view re-watches and
      rescans and its listing records the mount as another filesystem.
  - The union of the listing with the repository's tracked files (IDX-06's card), skipped
    build-output directories included.
- **Obligations from the git adapter (IDX-05 and its review):** take `RepoProbe::snapshot` before
  `changed_since`; apply `settled_before` with a wall-clock reading taken before the snapshot
  (network filesystems: cover server clock skew, or never settled); rescan on
  `ChangedFiles::everything`, an error or `unrepresentable > 0`; union the listing with
  `tracked_java`. A reftable repository is refused (`ReftableUnsupported`) until a pinned git lets
  a test pin its stat set (here or IDX-15). The `repo_probe` fake cannot yet be told to fail with
  an I/O error (ver §5): add it with the views driver.
- **Impact:** none (internal); model conformance.

#### IDX-09d: Settle a view in slices
- **Depends on:** IDX-09, IDX-12, LSP-02. **Model:** deep. **Size:** L. **Parallel with:** LSP-04.
- **Cites:** plan §4, §7.1, §1.7; ver §6; ADR 0007, ADR 0014, ADR 0031; IDX-09's "Left after slice 2"
  (`settle` holds the daemon's loop) and the LSP-02 review (a request queued behind `settle` on
  large passes `CALL_BUDGET`; SIGTERM, accepts and ticks wait).
- **Why:** `ViewService::settle` read the rest of a deferred view as one build, which the daemon's
  run loop awaited to its end: about 2 s on medium, 9 s projected on large, over the 8 s per-call
  budget there. Cancelling it was no way out: a build dropped between `reconcile_start` and
  `publish` stays set.
- **As built (2026-11-24):** model first. `views.qnt` gained `reconcilePart(view, take)`: a build
  of part of the delivered events, never while a rescan is due (a rescan is whole) and only with
  every path a waiting request needs (`needed`: each waiting request's file while the generation
  it waits for is unpublished); the rest stay delivered, so no answer is complete until a build
  takes them. Scenario `settleInSlices` (regression trace `views-settle-in-slices`, 26 steps),
  guard tests (`partLeavingOutANeededPathIsRefusedTest` and its twin, `partDuringARescanIsRefusedTest`
  and its twin), and the broken control `reconcilePartIgnoringRequests`, which violates
  `FreshAfterStat` (`partIgnoringRequestsViolatesFreshAfterStatTest`). The step picks `take` as one
  delivered path, alone or with every needed path, so the simulation takes parts while a request
  waits: with the control in `reconcilePart`'s place, 20,000 × 30 steps find its violation in
  about 1,800 samples at each of seeds 0x1 to 0x5 (with any subset, review round 1, it found
  none); Apalache's length 5 cannot reach that fault (about 10 steps), so the simulation and the
  scenario carry it. Every other committed views trace changed only by the new `take: None`
  pick. The registry's `ViewRegistry::reconcile_part` and `needed` follow the model (refusals
  `RescanDue`, `NotDirty`, `NeededNotTaken`; `tests/views.rs`); the `views` driver replays the
  action and a third control, `control_part_without_needed`, diverges at step 18 of the new trace
  through the registry's `NeededNotTaken` guard
  (`tests/replay.rs::should_diverge_at_the_part_when_the_views_control_leaves_out_a_needed_path`).
  The shell: `ViewService::settle(slice)` delivers every deferred file on its first call and then
  reads and publishes at most `slice` of them per call (`reconcilePart`, or the whole build when a
  rescan is due), returning whether any remain; a request's reconcile takes the delivered files
  that are not deferred and the files waiting requests need, never the rest
  (`should_publish_a_generation_per_slice_and_answer_between_them_when_settled_in_slices`). The
  daemon runs one slice of `SETTLE_SLICE` (512) per background step, then `write_back` in its
  slices as before (`crates/jfl-composition/tests/daemon.rs::should_answer_a_request_between_the_slices_of_a_settle_when_the_view_is_large`:
  three slices, three generations, every answer before the last incomplete). No abort transition:
  each step still runs to its end, bounded by its slice, so nothing is ever cancelled mid-build.
  **The bound holds only while no rescan is due:** a rescan is whole, so it reads every file still
  deferred in one build, in the settle's step or inline in the request that finds it due; that
  build holds the loop as long as before (IDX-09e). **A publish costs its slice, not the view**
  (review round 1: copying the whole index per slice made the settle quadratic, +8.7 to +11.6 % on
  medium with a warm store, about +30 % projected on large): generations share their untouched
  entries (`jfl_application::SharedIndex`, sorted chunks behind `Arc`s; **Reuse considered:** `im`
  and `rpds`, both MPL-2.0, outside `deny.toml`'s allowlist, and larger than the five operations
  needed), the registry's publish adjusts its counts and checks the store over the touched paths
  only (the others passed at their publish, and a store only grows), and the shell keeps the
  deferred set and the count beside the view instead of walking it.
- **Measured** (`doc/bench/README.md`, "The settle in slices", medium, 2026-11-24, a loaded VM):
the loop is held p95 299–307 ms per slice (the whole 4.1–4.3 s settle before); a request between
  slices 1.6–2.4 ms p50 in process, and a definition during the settle p50 217–268 ms over
  `jfl lsp` (each waits for its slice); SIGTERM to exit 239–354 ms; the full index within noise of
  the one build, cold and with a warm store (median 723 against 720 ms), and a slice's fixed cost
  no longer grows with the view, so large's projection is the same.
- **Left:**
  - a rescan due while deferred files remain: IDX-09e;
  - quiet-machine numbers, and large measured rather than projected;
  - the reference machine (`tests/views_machine.rs`) does not draw parts yet; the generated
    conformance traces do, rarely (14 parts in 200 traces of 30 steps at seed 0x99: a rescan,
    which refuses a part, is often due), so the committed trace and the simulation carry them;
  - `write_back` was already sliced (`WRITE_SLICE`, p95 about 130–160 ms here); a cheaper store
    write stays with IDX-08 and DEC-03.
- **Accept:**
  - [x] `views.qnt` models the part, its scenario, guard tests and broken control, and the simulation finds the control (`doc/formal-models.md`, controls); `formal-test` and `formal-freshness` green; `formal-verify views` green within `formal/models.toml`'s budget: Apalache at length 5 in 1169 s (858 s before), the simulation 185 s, 23 min in all against the 60-minute job, about 14 minutes of room at CI's doubling (`doc/formal-models.md`, Budget)
  - [x] the driver replays `views-settle-in-slices` and its control diverges at the part (`tests/replay.rs`)
  - [x] a request between slices is answered from the latest generation, incomplete until the last slice (`tests/view_service.rs`, `tests/daemon.rs`)
  - [x] measured on medium with large projected: full index, loop hold, request latency during the settle, SIGTERM to exit (`doc/bench/README.md`)
- **Impact:** while no rescan is due, the daemon answers, accepts and stops within one slice during a settle (a rescan still reads every deferred file in one build: IDX-09e); no protocol change.

#### IDX-09e: A rescan with deferred files, in slices
- **Depends on:** IDX-09d. **Model:** deep. **Size:** M. **Parallel with:** LSP-03. **Blocks:** M1's
  bench gate (LSP-06): until it lands, a settle's hold is bounded by one slice only while no
  rescan is due.
- **Cites:** plan §4, §7.1, §1.7; ver §6; ADR 0007, ADR 0014, ADR 0031; the IDX-09d review.
- **Why:** a rescan is whole (`reconcileStart`): it re-stats every entry and reads every one a stat
  cannot prove, and every deferred entry is racy, so a rescan due while a settle has files left
  reads them all in one build: about 2 s on medium, 9 s on large, in the settle's background step
  or, when a request finds the rescan due, inline in that request, past the 8 s call budget on
  large. Every trigger, each common during a settle in agent use:
  - a file created in the view during the settle: a request's part takes it, the shell finds it
    unknown to the published generation and escalates to `Event::Git`
    (`ViewService::reconcile_part`, the `escalate` branch);
  - a linked worktree's `git add` or commit (`.claude/worktrees/…`, the target layout): its `HEAD`
    and index live outside its root, so no watcher event is raised, and the next request's stat
    sets the rescan (`requestStart`) and that request performs the whole build inline;
  - a lost watch (`watchLost`, a degrading `Rescan`), and its restore;
  - an overflow (`IN_Q_OVERFLOW`, `dropEvent`: every view on the instance);
  - a `.git` hint (the main worktree's `HEAD` or index, or any non-`.java` path);
  - `sync`, whose rescan is its barrier.
- **Proposed model change (the reviewer's):** a rescan that may leave the delivered deferred files
  in `dirty`: `reconcileStart` on a rescan takes every changed path except, at its choice, paths
  that are delivered and unread (a deferred file is delivered by the settle's first slice), which
  stay `dirty` for the settle's parts. `completeAt` stays honest because `dirty` stays non-empty
  until a part takes them; `certifies` is unaffected (the scan still started with the watch up,
  and a delivered path is known changed). `sync`'s barrier then needs its rescan and every part
  after it until `dirty` holds nothing delivered before the `sync` (`SyncIsBarrier` decides
  whether `syncDone` waits for them). Model first: the scenario (a created file during a settle;
  a linked worktree's commit during a settle, with a request), a broken control (a rescan that
  drops the left paths from `dirty`, violating `CompleteIsHonest`), the driver, then the
  registry and the shell (a rescan leaves `Opened::deferred` delivered; a request's rescan then
  reads only its own and the non-deferred files). Apalache's budget is nearly spent: `views` at
  length 5 took 1169 s after IDX-09d, leaving about 14 minutes of room in the 60-minute job at
  CI's doubling (`doc/formal-models.md`, Budget), so measure first, and split
  the job or lower the simulation's share if it does not fit.
- **As built (2026-11-24):** model first, the reviewer's change. `views.qnt`'s
  `reconcileStart(view, leave)`: a rescan may leave delivered paths unread; they stay `dirty`, so
  `completeAt` stays false until a part takes them; never a path a waiting request needs
  (`needed`), and nothing without a rescan. `syncable` adds `dirty` empty and no build in
  progress, so `sync` waits for the parts that take what its rescan left (`SyncIsBarrier`
  unchanged). No invariant changed. Scenario `rescanDuringASettle` (regression trace
  `views-rescan-during-a-settle`, 24 steps): two files delivered, a commit's HEAD seen by a
  request's stat (the linked-worktree trigger), the rescan reads the request's file and leaves
  the other, the answer incomplete; the commit's `.git` event sets a second rescan that leaves
  it again; a part takes it; the next answer is complete. Guard tests and twins
  (`rescanLeavingANeededPathIsRefusedTest`, `leavingWithoutARescanIsRefusedTest`,
  `syncWaitsForTheLeftPathsTest`). Three broken controls, each found by the simulation in its
  action's place in `step` (20,000 × 30, seeds 0x1 to 0x5): `reconcileStartDroppingLeft`
  (`CompleteIsHonest`, after about 3,620 samples), `reconcileStartLeavingNeeded`
  (`FreshAfterStat`, within 30) and `syncDoneBeforeTheParts` (`SyncIsBarrier`, within 110);
  `step`'s `leave` pick includes picks holding a needed path, so the guard's fault is reached.
  `syncStart` and `syncDone` became a group of their own in `daemonStep` (`syncStep`, as rare
  as one build stimulus): a started `sync` makes a rescan due, which refuses every part, and
  with the `leave` pick IDX-09d's `reconcilePartIgnoringRequests` was found only after about
  16,000 of the 20,000 samples; now after about 1,950, so every control is found within a
  quarter of the samples (`doc/formal-models.md`, controls).
  The registry's `reconcile_start_leaving` (refusals `NotARescan`, `NotDirty`, `NeededNotTaken`)
  and `sync_done` follow; the driver replays `leave`, and a fourth control,
  `control_rescan_leaving_needed`, diverges at step 8 of the new trace
  (`tests/replay.rs::should_diverge_at_the_rescan_when_the_views_control_leaves_a_needed_path`).
  The shell: a rescan delivers the deferred files the settle has not and leaves every one the
  listing admits and no waiting request needs, unstatted and unread; `sync` still reads them
  in its rescan (`reconcile_with(whole)`: its barrier waits for them anyway, and the daemon
  does not serve `sync` yet). Pinned by `tests/view_service.rs`:
  `should_leave_the_deferred_files_to_the_settle_when_a_request_finds_a_commit`,
  `should_read_one_slice_per_step_when_a_hint_asks_for_a_rescan_during_the_settle`,
  `should_read_a_file_created_during_the_settle_and_leave_the_deferred_ones_when_it_is_asked_for`
  (each fails when the rescan leaves nothing), and `tests/views.rs`'s three new tests.
- **Measured** (`doc/bench/README.md`, "Rescans during a settle", medium, 2026-11-24, a loaded
  VM, before = origin/main): the request that finds a commit in the linked worktree took
  2.7–3.0 s before (8,775 deferred files read inline) and 92–99 ms after; a build-file hint
  2.4–3.6 s and 100–110 ms; a created file asked for 3.5–3.6 s and 97–98 ms; the longest hold
  of any step after 195–258 ms (one slice); the full index within noise. Over `jfl lsp`, the
  first definition after a commit 3.7–4.6 s before, 0.10–0.31 s after; SIGTERM to exit
  160–534 ms. Large, projected: a few hundred milliseconds for the triggering request (the
  rescan's listing and its stats, about 0.4 s at most) against about 9 s before.
- **Decided (the orchestrator, 2026-11-24): the formal job is split.** Together, `formal-verify
  views` took 1,762 s on a loaded VM, about 59 minutes at CI's estimated doubling against the
  60-minute job, so `formal.yml` would have gone red at random. It now runs one job per model and
  part (`just formal-verify <model> apalache|simulation`, xtask's `Part`), each with the 60
  minutes to itself; every bound and seed unchanged. Sized from the local times with the
  doubling (`doc/formal-models.md`, Budget): `apalache (views)` 1,565 s here, about 52 minutes
  at the doubling (about 8 minutes of room, the long pole); `simulation (views)` 212 s, about 7.
  A dispatch of `formal.yml` right after landing checks it (Left).
- **Left:**
  - a lost watch and an overflow are not driven in the bench (they set the same rescan; the
    component tests cover the path);
  - **ready follow-up** (FND-17 has landed; done in IDX-12b): a daemon-level test of a rescan during a settle in
    `tests/daemon.rs` (a commit in a linked worktree while a large view settles; every answer
    before the last slice incomplete, none waiting for the whole view); the component tests,
    the lowest level that can fail for the bound, and the bench cover it meanwhile;
  - `syncable` waits for `dirty` to empty, so in the model a stream of writes delivered after a
    `sync` started postpones it without bound (sound for `SyncIsBarrier`; the shell's whole
    build avoids it in practice); narrow it to the paths the rescan left if a liveness property
    for views ever needs it;
  - dispatch `formal.yml` once right after landing and record `apalache (views)`'s time here;
  - `sync` reads the deferred files whole: when M2's CLI serves it, answer it from the
    background steps;
  - the reference machine (`tests/views_machine.rs`) draws neither parts nor `leave`.
- **Accept:**
  - [x] the model change above with its scenario, control (found by the simulation) and driver; `formal-verify views` within the budget (green; each half in a job of its own, Budget)
  - [x] a rescan during a settle reads at most one slice of deferred files per step, and a request that finds a rescan due answers within its budget on large (`tests/view_service.rs`; the daemon test is left, above)
  - [x] measured on medium with large projected: the longest hold during a settle with each trigger above (commit, hint, created file; lost watch and overflow not drivable)
- **Impact:** the IDX-09d bound (one slice) holds with a rescan due; no protocol change.

#### IDX-10: Queries: `sym`, `def`, `hover`
- **Depends on:** IDX-09. **Model:** deep. **Size:** L. **Parallel with:** LSP-01.
- **Cites:** plan §2.1, §2.2, §2.7; ADR 0014.
- Application queries over a pinned generation: workspace and document symbols (search by
  prefix and camel-case humps, kinds), definition (lexical scope, imports, same-package and
  project types; bounded ambiguity over overloads of a proved owner type), hover (signature,
  Javadoc, declaring type and module, status line, and for declarations the reference summary once
  IDX-11 lands), each returning the envelope, each with its internal deadline returning a partial
  answer with `complete=false`.
- **Reuse considered:** `fst` (ADR 0025) for `workspace/symbol`, measured and not taken (Decided
  below); a resolver crate is SEM-01's question (DEC-04), so the syntax-only rules here are this
  crate's own, kept small and conservative; `salsa`'s memoised queries were not weighed again
  (IDX-09 deferred it): the one cache that pays is a generation's name tables.
- **Defined (IDX-10, 2026-11-19, after two reviews): the allowlist of `exact`.** The principle:
  the queries do not model Java; when syntax cannot prove a binding the answer is `possible` with
  a reason (or nothing, with the reason it is unresolved), never `exact`, since a false `exact` is
  the worst answer they can give. `jfl_application::queries` answers over the request's pinned
  generation only, and a file's text (positions in the carrier's encoding, Javadoc) is read only
  while its bytes are the ones the generation's key names; a file that moved on is left out with
  `ModuleStale`, and a target is named only with its location. **`exact` is admitted from one
  place, `queries::admit`, and only for constructs on its allowlist: the cursor on a
  declaration's own name** (no name resolution), **and a site the syntax-tree resolver proves**
  (slice 2, below: the constructs of `resolve/prove.rs`'s `ALLOWLIST`, every node around the site
  on `jfl-adapter-java`'s `scopes::KINDS`, checked against javac). Every name the scope rules
  below bind without that proof is answered `possible`, its candidate kept (`name_and_arity`, "bound by scope rules read from
  syntax, not proved"; a proved owner's overloads `overload_not_proved`, no target) and
  incomplete (`TargetUnresolved`). Two adversarial reviews with javac as the oracle found the
  rules, which re-derive Java's structure from summary ranges and a text scanner, binding wrong
  declarations with `complete=true` (the first: element keys, pattern variables, `case` labels,
  `Outer.this`, private and interface-static inheritance, overrides by parameter types as written,
  enum constant bodies, default-package qualified names, same-package and on-demand types, fixed;
  the second: anonymous classes behind a nested `new`, a `[` or a lambda block in their arguments,
  comments before element keys and `case` labels, class headers and `super(...)` resolved in the
  body's scope, a type's own name taken before an inherited member type of that name (JLS 6.4.1),
  annotations before a type-parameter clause). The rules now rank candidates; a construct joins
  the allowlist only with the syntax-tree resolver and the javac differential test of it. The scope rules (what they offer as the one candidate):
  - the cursor on a declaration's own name is that declaration;
  - a type name bound by the enclosing types and their member types (a declared member type hides
    inherited ones), the file's own top-level types, or a single-type import (one view type of
    that qualified name; none is `TargetNotIndexed`);
  - a qualified type name by its first segment through that same scope, then member types; a
    first segment that is no type in scope may be a package, and a view type of the whole name is
    then only `possible`; a default-package type is never visible from a named package;
  - a field or method name: the innermost enclosing type with a member of that name is the owner,
    then single static imports. Members are walked through supertypes that resolve as above (16
    deep; cycles, a step budget and the deadline end the walk as "outside"), leaving out what Java
    does not inherit: private members, an interface's static methods, and a package-private member
    unless every type from the owner down to it is in its package. A supertype's method counts as
    overridden only when its parameter types are proved the same (equal as written, and each a
    primitive, the same view type from both files, the same import, or one package's name under
    the same on-demand imports); otherwise both are overloads. `Object`'s, `Enum`'s and an
    annotation's implicit methods count as outside members of those names;
  - **bounded ambiguity:** with the owner proved, the method overloads of that name among the
    owner's members are listed as `possible` (`overload_not_proved`), target `ambiguous (n
    overloads)`; one applicable by arity (equal, or varargs with at least all but the last) in a
    closed hierarchy is `exact`. Never a same-name member of another type. When a type outside the
    index may add overloads, the answer says `TargetUnresolved`;
  - constructors are not inherited: `new T(…)`, `this(…)`, `super(…)` and `T::new` resolve `T`,
    then its constructors by arity; a type with none declared is its own constructor's target;
  - a receiver: `this` is the enclosing type and `Outer.this` the enclosing type it names; a bare
    name the extractor kept that no field in scope can be (Java reads a variable before a type,
    JLS 6.4.2), that no local of the member may declare, and that binds to one type is that type.
  What the rules never offer as their one candidate (always `possible`, the reason given):
  - **the file's package and its on-demand imports** (`possible`, `name_and_arity` "same package"
    or `import_unresolved` "on-demand import"): the package may hold a type the snapshot lacks (a
    `Pending` file, a gap, a generated-source root) that is the one meant, and the view does not
    tell source sets apart, so a test-only type would be offered to main code. **PROJ** (the
    project model: source sets and their visibility, generated roots) lets these steps answer
    `exact` again when the pin has no `Pending` file or gap, the file's source set sees exactly
    one candidate, and no generated root of that set is missing;
  - a site inside an anonymous class, a local class or an enum constant's body (their members are
    not in the summary), found by scanning the member's text;
  - a bare name that is an annotation's element key or a `case` label (unresolved: the element or
    the selector's constant is not given), or that a local of its member may declare: a pattern
    variable, a lambda, catch, for or resource variable, written after a type or before `->`
    (`possible`, the field as candidate);
  - any other receiver (`possible`: every member of that name, and arity, in the view,
    `receiver_type_unknown`, `method_reference` for `::`, capped at 64 with `ResultsCapped`);
  - an answer with no hit is never complete (`TargetUnresolved` when nothing else says why), and
    a workspace-symbol query over 256 bytes says `TargetUnresolved`.
  Three reasons were added to `IncompleteReason` (`TargetUnresolved`, `TargetNotIndexed`,
  `ResultsCapped`) and one to `Reason` (`SupertypeNotIndexed`, wire code `supertype_not_indexed`;
  additive, plan §6.6).
- **As built (IDX-10, 2026-11-19):** `queries::{definition, hover, document_symbols,
  workspace_symbols}` over an `Answer` (`Pinned`: the answer, `HEAD`, freshness), reading text
  through `Sources` (`ViewService::sources`, 16 reads in flight), with a `Deadline` on the
  `WallClock` (`ClockDeadline`: plan §2.7's 300 ms and 2 s, `QueryConfig`) read between files and
  reads and inside the resolution (at its first lookup and every 64 after; each lookup is a few
  binary searches); at the deadline the answer holds what was found and says `deadline`. A
  generation's name tables (every declaration by simple name, the types apart, each type's members
  by parent, the distinct names in one text for the symbol scan) are built once per generation and
  kept in `QueryCache`, which the daemon holds beside the view service. Hover is the definition's
  envelope plus the declarations it binds to (signature, Javadoc's words), the module (`:` before
  M3) and `status_line()`. Workspace symbols match equal, prefix, case-insensitive prefix, then
  camel humps (`NPE`, `NuPoEx`), best first, 100 by default (`ResultsCapped` past it);
  constructors are left out (their type is listed). Tests: `crates/jfl-application/tests/queries.rs`
  over `fixtures/java/projects/shop` (javac 21 compiles it; summaries in
  `fixtures/java/summaries/orchard/projects/`), with the review's probes as fixtures
  (`com.acme.probe`, a default-package `Map`, `shop/Discount.java`, `shop/Retry.java`): each probe
  records where javac binds the site (read with `javap -c` from the compiled fixture) and its
  answer must be `exact` on that declaration or not `exact` at all
  (`should_match_javac_or_stay_possible_when_the_review_s_probes_are_asked`, 26 probes of both
  reviews), and every declaration name and reference site of the project is asked once: only a
  declaration's own name is `exact`
  (`should_answer_exact_only_on_a_declaration_s_own_name_when_any_name_is_asked`). Goldens in
  `crates/jfl-application/tests/fixtures/queries/` (36 definitions and 2 symbol answers, rendered
  through `jfl-protocol`'s wire types by `jfl_testkit::query_golden`); unit tests of the scanner,
  the matcher and the resolver (a supertype cycle, a spent budget, a 3,000-class hostile file cut
  at the deadline, qualified names). Mutation checks, each made by hand and reverted, each failing
  a test: a supertype outside the index ignored for overloads, the anonymous-class scope, a member
  type's shadow, the field-before-type receiver rule, the cap, a silent "outside", the deadline of
  reads and of the resolution, an unknown receiver's reason, a long symbol query, private,
  interface-static and package-private inheritance, the textual override, an enum constant's body,
  element keys, `case` labels, local binders, the same-package and on-demand steps made exact
  again, default-package visibility and the first segment of a qualified name; and the gate
  (`admit` removed, or overloads let through).
  `just bench-queries SIZE` measures it (`doc/bench/README.md`): on medium a definition takes
  0.21 ms p50 and 2.3 ms p95 alone, 0.55 and 2.7 ms with its request; a symbol query 9.0 ms p50
  and 12.1 ms p95 (prefix, 100 symbols); the first query of a generation builds the tables in
  74–82 ms. Of 200 sampled definitions at reference sites on medium none is exact (by design),
  123 are possible only, 33 outside the index, 44 unresolved; the scope rules had called 46 exact
  after the first review (66 in the first version).
- **Decided (IDX-10, 2026-11-19; a narrowed mechanism, not a changed decision, per the
  orchestrator and ADR 0038):** `workspace/symbol` scans the generation's name table rather than
  an `fst` set: on spring-framework's 96k distinct names an `fst` build took 91–122 ms (plus
  the sort), against a scan of 4.5 ms; the names are rebuilt with each generation, and camel humps
  are a scan either way (plan §5.5). `fst` stays ADR 0025's choice for name sets built once and
  kept (a library JAR's, PROJ-03).
- **As built (IDX-10 slice 2, 2026-11-19, fixed after its review 2026-11-23): the syntax-tree
  resolver.** The indexer's grammar gives the queries the tree's facts about one site:
  `SyntaxIndexer::site_syntax` (a provided method answering `None`, so the testkit's canned
  indexer proves nothing), reached through `Sources::site_syntax`, and asked only for a site whose
  shape the allowlist can prove (`queries::provable`: a qualified site only behind `this.`).
  `jfl-adapter-java`'s `scopes.rs` parses the request's file (the work budget of indexing; no
  facts for a file with Unicode escapes or a syntax error, or over 1 MiB, whose parse could pass
  the deadline), finds the site's path from the unit in one descent (O(depth), at most
  `MAX_SITE_DEPTH` = 512 levels, deeper sites give no facts) and returns plain data
  (`jfl_application::SiteSyntax`): the site's form (bare name, call, `this.` name or call, type,
  annotation, `new T(…)` without a body, or other, from two explicit place lists; the qualifier
  of `X.this` and `X.super` is a type name, never a bare name, JLS 15.8.4), every node around it to
  the unit classified by `scopes::KINDS` (all 146 named kinds of the orchard grammar, each code,
  callable, field, type, body, unit or denied;
  `scopes::tests::should_classify_every_kind_once_when_the_grammar_is_read` fails when the
  grammar's kinds and the table differ) with the positions a kind is denied in (a class body
  under `new` or an enum constant, a type declared in a block, a member's initializer, a block in
  a class body, a callable outside a type body, a record's header), and whether a variable,
  parameter, pattern, lambda, catch, `for` or resource variable, local type or type parameter of
  the site's name is declared anywhere in a callable or type around it (one pre-order scan, only
  for a walk that reached the unit). The descent, the walk out and the scan are charged to the
  parse's work budget (`scopes::tests::should_walk_in_linear_steps_when_a_site_is_deep_or_its_method_is_long`
  counts steps on 60,000 parentheses and a 6,000-term concatenation); the adapter holds no clock
  (fnd §2.4), so the deadline is read before the parse and by the resolution after it.
  `queries::resolve::prove` (now `jfl-lang-java`'s `resolve/prove.rs`, IDX-17) holds the allowlist, in one place (`ALLOWLIST`: form, innermost
  frame and summary shape to a construct), checks every frame against the summary (each type a
  member of the next, the callable a member of the innermost), and implements, conservatively:
  a bare name or call and `this.` in a method's or constructor's body (the innermost type with a
  member of that name owns it, through closed hierarchies; a type whose hierarchy leaves the index
  ends the proof; the one field declared or inherited, the one overload applicable by arity);
  a simple type or annotation name in a body, a member's header or a field's header (member
  types first, inherited ones included, then the type's own name, JLS 6.4.1; the file's
  top-level types; single-type imports) and in a type's header from the type around it (JLS
  6.3, 8.1.6); `new T(…)` of a class by its one constructor applicable by arity. A field or member
  type a supertype declares hides every one of that name further up that branch, inherited or not
  (JLS 8.3, 8.5; javac's access error sends the search outward: the review's H1). A supertype's
  method is overridden only by a same-signature method of a proper subtype on the same branch of
  the walk (JLS 8.4.8.1); same-signature methods from two branches both stay, so the call is not
  exact (javac chooses by JLS 15.12.2.5, which the summary cannot prove; the third review). A file that uses
  Lombok counts as having members outside the index (`processors::generates_members`). The round-1
  inheritance rules stand. One scoping order everywhere, the JLS one (the second review's N4 and
  N5): three slice-1 goldens that pinned a candidate javac does not bind were corrected
  (`def.probe2.inherited-member-type-over-own-name` now lists `SelfBase.Self`;
  `def.probe2.type-parameter-after-annotation` and `def.probe2.member-type-parameter-after-annotation`
  offer no candidate for a type variable). **The javac differential**
  (`jfl-adapter-java/tests/definitions/main.rs`): every reference site of `projects/shop` (203,
  the reviews' probes among them, `com.acme.probe3.QualThis` the slice-2 review's) and of a corpus
  generated from a fixed seed (`tests/definitions/generator.rs`: 32 case files of anonymous classes
  in arguments, behind a nested `new`, a `[` or a lambda, in array initialisers, lambdas, local
  classes, enum constant bodies, `switch` rules, locals, pattern and `for` variables named like a
  field, comments and strings holding braces, annotations whose strings spell a name, member,
  static nested and generic classes, class headers and type-parameter bounds naming a member type,
  a member class of a library supertype whose inherited members share the outer class's names,
  private and cross-package package-private fields and member types hiding public ones (a
  superclass, an interface constant, a second top-level class, `new` of the hidden type), `X.this`
  beside a field named `X`, a record's implicit field and accessor, same-signature methods from two
  branches of a hierarchy (an abstract superclass method against an interface default, covariant
  returns across a class and an interface or two interfaces, identical abstract methods); 922
  sites) is asked through
  the view service over the real indexer, and every `exact` answer must name the declaration javac
  binds the site to. javac's bindings are recorded by `just javac-bindings write`
  (`tools/javac-bindings/JavacBindings.java`, the Compiler Tree API, attribution only, the pinned
  JDK; an implicit constructor as its class, a record's implicit accessor as its component) into
  `tests/fixtures/javac/{shop,generated}.tsv` with each file's FNV-1a digest, so the test runs in
  `check` without a JDK and fails on a stale recording; `just javac-bindings check` recompiles and
  compares, the step EVAL-07's `java-fixtures` stage takes on (its card). Floors: 49 of shop's 203
  sites and 232 of the corpus's 922 are `exact`, none wrong. Mutation checks, each made by hand
  and reverted: listed in the slice's commit. On medium, 34 of the 200 sampled reference sites are
  `exact` (small 37), 89 possible only, 33 outside, 44 unresolved (`just bench-queries`).
- **IDX-10 slice 2: the facts are read at query time, (a), not kept in the summary, (b).
  Accepted (owner, 2026-11-24), as the speed sign-off ADR 0031 requires for a regression over
  10 %: a definition at about 1.1 ms p50 and 8.0 ms p95 on medium, against slice 1's 0.21 and
  2.3 ms without the exact proof (BOOT-05).** Medians of three runs, 2026-11-23, the 4 vCPU VM: a definition takes 1.0 ms p50 and
  7.5 ms p95 alone on medium, 1.35 and 8.1 ms with its request, hover 0.94 and 8.1 ms (small 0.83
  and 6.5 / 1.18 and 6.9 / 0.75 and 6.8 ms), against slice 1's 0.21 and 2.3 ms alone and 0.55 and
  2.7 ms with its request; the slice's first version took 3.1 and 15.4 ms before the walk was made
  linear and the parse skipped for unprovable shapes. All inside the `jfl def` row of plan §1.7
  (p50 < 20, p95 < 50 ms). On medium (9,211 files with sites, one thread) a file's parse takes
  0.18 ms p50, 1.4 ms p95, 34–55 ms for the largest (316 KB). Keeping the facts would add every
  site's walk to the index, 14.2 s over medium beside 3.5 s of parsing, a store format bump and a
  new summary golden for every file. A cache of parsed trees by content key, for definitions
  repeated in one file, is the next step if the M1 definition rows need it.
- **Left after IDX-10:**
  - **the syntax-tree resolver's next constructs** (each with its frames in `scopes.rs` and
    `prove.rs`'s `ALLOWLIST`, generator cases and the differential): lambda bodies (their
    parameters already shadow), field initializers and initializer blocks, `super(...)` and
    `this(...)` (the superclass's constructors), `switch` bodies and `case` labels (an enum
    selector's constants), qualified type names and `Outer.this`, single static imports, import
    sites, a record's header and its implicit members, annotation element keys, receivers typed
    by a field's or parameter's declared type; same-package and on-demand steps with PROJ;
  - **a JDK stage** runs `just javac-bindings check` (EVAL-07's `java-fixtures`); until it lands
    the recording is checked only when a person runs the recipe;
  - a cache of the last parsed trees by `SyntaxKey`, if the M1 definition rows need it
    (definitions in one file reparse it each time): **moved to IDX-18** (done there);
  - the daemon's part (IDX-12, LSP-02): keep one `QueryCache`; resolve `HEAD` for the view;
    fill `Freshness`; map hover to `HoverResult` (the status line, the first declaration, the
    reference summary once IDX-11 lands); pin a request for `workspace/symbol`, which names no
    file (the registry's requests are per file: a request on any file of the view, or a model
    change for a view-level pin, model first);
  - **the name tables' build after each publish (named item, due before the M1 freshness and
    definition rows of plan §1.7 are gated; orchestrator, 2026-11-19):** the first query after a
    publish builds the generation's tables, 74–82 ms on medium (about 290 ms projected on large),
    more than the `jfl def` row's 50 ms p95 alone, and uninterruptible. Build them from the
    previous generation's for the files that did not change (or keep them per file and merge), and
    measure the first query after an edit in `just bench-queries`: **moved to IDX-18** (done
    there);
  - source sets and generated roots (PROJ): the same-package and on-demand steps answer `exact`
    again once the view knows them (Defined, above);
  - the large tier (DEC-03): the snapshot assumes every summary of the generation is in memory;
  - LSP-06 completes the 50 golden cases (38 here) and their LSP mapping; the multi-module
    fixtures are PROJ's; BENCH-05's real-corpus cases do not exist yet;
  - `super.` receivers and qualified receivers (`a.B.m()`) stay unknown until the resolver
    (SEM-*).
- **Accept:**
  - [x] component tests over the fixture projects for each operation, including bounded ambiguity never returning another type's member (`tests/queries.rs`: `should_list_every_overload_of_the_owner_and_no_other_type_s_when_the_overload_is_not_proved`, `should_list_inherited_overloads_and_never_another_type_s_when_a_subclass_calls_one`, and one test or more per operation)
  - [x] a deadline hit returns `complete=false` with `deadline` in `incomplete_because` (fake clock): `should_answer_incomplete_with_deadline_when_the_clock_passes_it` (`FakeWallClock::stepping`)
  - [x] envelope goldens for the cases chosen for M1's 50-case gate (started here, completed in LSP-06): 38 in `crates/jfl-application/tests/fixtures/queries/`, 26 of them the reviews' probes with javac's binding as the oracle
  - [x] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05): `just bench-queries small` and `medium` (`doc/bench/README.md`); BENCH-05 has no cases yet
  - [x] an `exact` answer beyond a declaration's own name only where javac binds the site the same, at every site of the fixture projects and the generated corpus (slice 2): `jfl-adapter-java/tests/definitions/main.rs`'s `should_match_javac_or_stay_possible_when_any_site_of_shop_is_asked` and `…_of_the_generated_corpus_is_asked`
- **Impact:** protocol (additive: the `supertype_not_indexed` reason code and three new
  `incomplete_because` wordings); fixtures (the `projects/shop` corpus and its summaries; the
  generated corpus and javac's recorded bindings); ports (`SyntaxIndexer::site_syntax` and
  `Sources::site_syntax`, provided methods); tooling (`just javac-bindings`).

#### IDX-11: Queries: `refs`, the `possible` superset, completeness
- **Depends on:** IDX-10. **Model:** deep. **Size:** L. **Parallel with:** IDX-12.
- **Cites:** plan §2.1, §2.2; ver §7.2; ADR 0014.
- References: `exact` from lexical and import evidence, `possible` as the sound superset (simple
  name and arity in every file that can see the declaring module; method references by name), each
  with its `why`; `complete` from `jfl-domain`'s completeness function over the view's index state
  (before M3, the whole worktree as one module, plan §2.1); `--exact-only` filtering; the hover
  reference summary. The completeness oracle (ver §7.2) as an integration test over every module
  of the multi-module fixture.
- **Reuse considered:** nothing maintained computes completeness; codebase-memory-mcp's CALLS vs
  USAGE edges and Code-Index-MCP's fallback flag as ideas.
- **Decided (orchestrator, IDX-02 review):** the `possible` scan on the large tier reads reference
  sites from the store through the name → file postings (plan §5.5), not from memory.
- **Decided (orchestrator, IDX-02 review):** before M3 no project model names generated-source
  roots, so `ModuleIndex`'s `missing_generated_roots` is unknown, not 0: when annotation
  processors are detected (a processor path, or a known processor's annotation in a summary) and
  the roots are unknown, report `GeneratedSourcesMissing` rather than claim `complete`.
- **As built (IDX-11, 2026-11-24):** `queries::references` (`ReferencesQuery`: the position,
  `exact_only`, `include_declaration`) over the pinned generation, sharing definition's binding
  (`bind`): the target is the declaration under the cursor, or what a use is proved bound to
  (`exact`); otherwise every site of the name is `possible` and the answer `TargetUnresolved`.
  **The superset is by name, never by proof:** every indexed summary's own reference sites of the
  target's simple name (never the IDX-08 name list), less only what Java rules out without name
  resolution (`references::compatible`: a call of a type or a field, `new` of a method, a type use
  of a method; an argument count no parameter list accepts, varargs counted; outside the file of a
  `private` target and outside the package of a package-private one, JLS 6.6.1), plus each import
  naming the target in a qualifier (`import a.Outer.Inner;`, `import static a.Type.m;`: the
  extractor keeps only an import's last segment, and the differential found javac binding the
  others). A site `resolve::prove` (IDX-10's allowlist) binds to the target is `exact`; every
  other candidate stays `possible` with its reason, a site proved bound elsewhere included, so the
  superset does not lean on the proofs; files are read and proved 16 at a time, one parse per file
  (`SyntaxIndexer::sites_syntax`). **`complete`** starts from the pin (indexed, fresh, watched, no
  pending change) and is withdrawn with a reason for: an unresolved target; `ImplicitUses` (a
  method or record component whose type's hierarchy leaves the index or has `Object`'s name, a
  parameterless or enum constructor, an annotation's `value`); `GeneratedSourcesUnknown` (a file
  uses a known annotation processor, `processors::PROCESSOR_PACKAGES`); `TargetDeclaredTwice` (the
  top-level type's qualified name declared twice: source sets not told apart; `exact` demoted);
  deadline, `ModuleStale`, `ResultsCapped` (20,000) and `PossibleLeftOut` (`exact_only`); and,
  for references and definitions alike, `SyntaxErrors` when a file of the view had a syntax error
  when summarised (the parser's recovery may lose sites): a flag of the summary
  (`SummaryParts::syntax_errors`, set by the view service from `Indexed.diagnostics`, kept by the
  store from its format 2: an older entry is a miss, never migrated). Hover
  on a declaration counts its references (`Hover::references`, `12 exact, 3 possible, complete`)
  from the scan, reading and proving only the declaration's own file. Four `IncompleteReason`s
  were added, and `SyntaxErrors` after the review (wire strings, additive). Tests: the javac
  differential of references (`jfl-adapter-java`'s `tests/definitions/references.rs`: 200
  declarations of `shop`, 184 javac sites, 66 exact; 1,208 of the generated corpus, 601 sites, 232
  exact; 183 uses of `shop`, 1,733 sites; none missing, none wrong), the completeness oracle and
  its planted defect, `shop`'s new
  `com.acme.refs` fixtures (comments, strings, a text block, method references, `this(…)`,
  `super(…)`, an enum constructor, an annotation's `value`, a record's accessor, varargs; and after
  the review `Implicit.java`: `super(…)` on an annotated superclass, a variable-arity and a
  private constructor reached by implicit `super()`, a record pattern), the
  javac oracle extended to method references (`T::new` as a constructor, as `new T(…)` is), and
  component tests of each reason in `tests/queries.rs`. Mutation checks, each made by hand and
  reverted, each failing a named test: one file ignored by the scan (the differential and the
  oracle), method references, import qualifiers, varargs arity, any proof taken as `exact`, and
  each completeness reason ignored (implicit uses, twice, processors, deadline, stale, cap).
- **Fixed after the review (IDX-11, 2026-11-24):** `super(…)` on a superclass with a type-use
  annotation (`extends @A B`) had no site (`rightmost_type_name` now reads through
  `annotated_type`, for `new` and `::new` too); a constructor a zero-argument call reaches through
  variable arity, or a private one a nested subclass's implicit `super()` calls, and a record
  component or its accessor (record patterns, JLS 14.30.2) now say `ImplicitUses`; a syntax error
  in the view withdraws `complete` (above). These implicit uses have no positioned tree, so no
  oracle sees them: `references::implicit`'s documentation names the component test of each rule.
- **Decided (orchestrator, 2026-11-24):** `processors::PROCESSOR_PACKAGES` stays as built,
  `jakarta.persistence` and `javax.inject` included: conservative and honest until PROJ knows the
  processor path (every medium answer is then incomplete). *Replaced by IDX-52 (ADR 0043, the owner,
  2026-12-23): a processor withholds `complete` for the targets it may use, not for the view.*
- **Decided (IDX-11, 2026-11-24):** the IDX-08 limit (`decode_declarations` trusts the head's
  name list) is accounted for, not resolved: references read each summary's own sites, and at the
  small and medium tier the generation holds whole summaries (`SummaryStore::get`); the large
  tier's references path must read the sites from the store too, or check the list against them,
  before it may claim `complete` (Left). The orchestrator's processor rule above is reported as
  `GeneratedSourcesUnknown` (how many files use a known processor), not `GeneratedSourcesMissing`,
  whose count of missing roots would be made up before the project model names any. Hover's
  reference summary counts unread candidates as
  `possible` rather than reading every file: reading them took 22–28 ms p50 and 84–117 ms p95 on
  medium's common names, past the `jfl hover` row; counted, 11.2 and 16.1 ms.
- **Left after IDX-11:**
  - the large tier (DEC-03): reference sites from the store through the name postings (plan
    §5.5), with the name list checked or not used;
  - the known-processor list: decided by the owner at the M1 checkpoint (ADR 0043) and built by
    IDX-52;
  - a bytecode oracle for implicit uses: compile the fixtures, read each class file's
    `invokespecial`, `invokevirtual` and `invokeinterface` targets, and require each call in
    `exact ∪ possible` of its target or the answer incomplete with a reason covering it (implicit
    `super()`, record accessors, synthetic calls are claims pinned by component tests until then);
  - hover's counts read only the declaration's own file, so a candidate file changed after the pin
    raises no `ModuleStale` there while `refs` would (LSP-03 maps hover's summary);
  - the multi-module fixture's oracle runs (PROJ-02), module visibility narrowing the scan (M3);
  - the CLI's `jfl refs` and `--exact-only` (M2), the LSP mapping of references and of hover's
    summary (LSP-02, LSP-03);
  - a `possible` site whose receiver's type syntax gives (a field's or parameter's declared type)
    could be proved by SEM-*; today only the allowlist's constructs are `exact` (3 of 39,371 sites
    for medium's common names, 46 of 169 for small's rare ones).
- **Accept:**
  - [x] the completeness oracle passes for every module and seed in the gate's budget; a planted defect (ignore one file) makes it fail: `jfl-adapter-java`'s `tests/definitions/references.rs`, `should_find_every_added_use_or_say_incomplete_when_the_oracle_adds_one_to_each_project` (48 seeded trials over each of `shop` and the generated corpus, each one module before M3) and `should_find_a_counterexample_when_the_index_ignores_the_edited_file`; the multi-module fixture is PROJ-02's
  - [x] references inside comments and strings never appear (golden cases): `tests/queries.rs`'s `refs.method.comments-and-strings` and `refs.field.text-block-and-comment` (Javadoc, line and block comments, a string, a text block)
  - [x] an unindexed or stale file makes `complete=false` with its reason (component test): `should_answer_incomplete_with_its_reason_when_a_file_is_pending_stale_or_unwatched`
  - [x] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05): `just bench-queries small` and `medium` (`doc/bench/README.md`); BENCH-05 has no cases yet
  - [x] (orchestrator) javac's references within `exact ∪ possible`, every `exact` javac's, for every declaration of the fixture projects and the generated corpus: `should_hold_every_javac_site_and_only_javac_s_as_exact_when_any_declaration_of_shop_is_asked`, `…_of_the_generated_corpus_is_asked`, `should_hold_every_javac_site_of_the_bound_declaration_when_refs_are_asked_at_a_use`
- **Impact:** protocol (additive: five `incomplete_because` wordings); cache format (the store's
  entry format 2: the syntax-error flag); fixtures (`projects/shop`'s `com.acme.refs`, its summaries, `shop.tsv` re-recorded with member references, two query goldens); ports (`SyntaxIndexer::sites_syntax`, `Sources::sites_syntax`, provided methods); tooling (`tools/javac-bindings` records method references).

#### IDX-12: Daemon and IPC: lock, socket, spawn, reconnect (daemon driver)
- **Depends on:** IDX-03, IDX-09, FORMAL-04. **Model:** deep. **Size:** L. **Parallel with:** IDX-11.
- **Cites:** plan §5.1, §5.2, §5.3, §7.2, §11; fnd §4.4; ADR 0016, ADR 0021.
- `jfl-adapter-ipc`: the state directory (created with `DirBuilderExt::mode(0o700)`; an existing
  one must be owned by the daemon's uid with mode `0700`, or the daemon refuses and names it;
  plan §5.3), the single-owner lock (std `File::try_lock`, held for life; no pid file trusted),
  Unix socket bound inside the directory (path-length limit refused with the limit named), both
  then set to `0600`, peer-uid check (Tokio `peer_cred()` on the daemon
  side; the CLI client on std `UnixStream`), JSON-RPC with LSP framing through `jfl-protocol`'s
  decoder and `lsp_server::Message`, server and client, the `endpoint` contract suite.
  `jfl-composition`: the daemon host (accept loop, per-connection state, supervision, idle exit,
  SIGTERM, `setsid` through `rustix`), the launcher (spawn on demand through `jfl-process`'s
  detached mode, a spawn lock and sccache's notify-socket readiness handshake with a bounded wait),
  a version handshake, reconnect with re-sent documents. Model first: the `daemon` conformance
  driver over the in-process host with real sockets and locks in a tempdir; negative control:
  release the lock before removing the socket.
- **Decided (orchestrator, IDX-03 review):** result payloads take the typed path, as LSP-01's card
  records (plan §5.3): the daemon writes a response's result from the typed struct to the frame
  body, and the CLI client decodes it with `codec::decode_response`, not through `Value`.
- **Decided (orchestrator, LSP-01 review):** never call `lsp_server::Message::write` or `read`, nor
  `Connection::stdio`, `connect` or `listen`: they pass each message's text to `log::debug!`, so a
  `log` bridged into `tracing` at DEBUG would log source text (fnd §5); the root `clippy.toml`
  denies them in every crate, and frames go through `jfl-protocol`. If `log` is bridged
  (`tracing-subscriber`'s default `tracing-log` feature does it), keep the `lsp_server` target below
  DEBUG. The daemon host in `jfl-composition`
  is the first to install a subscriber.
- **From FORMAL-04:** the driver's obligations are `doc/formal-models.md`'s "IDX-12's
  obligations" (the daemon section): the start order lock, unlink, bind, ready; the shutdown order
  stop accepting, unlink, release; the lock file never removed nor its descriptor inherited; a
  crash (the host's abort) that closes descriptors without the shutdown; overlays and requests
  keyed by connection; the spawn lock's second check and the bounded handshake; re-sent documents
  and request on every connection; a host the driver can step one action at a time. The
  `proptest-state-machine` test also checks `EventuallyServed`'s reduction against the host: once
  faults stop, a waiting client is served within a bounded number of steps. Decide whether the
  daemon notices its socket file removed under it (a tmp cleaner on plan §5.3's `/tmp` fallback)
  and stops; the model does not cover that yet, so it changes first (ADR 0007). From the FORMAL-04
  review: close-on-exec for every descriptor (the lock, the listener, connections, the proxy's
  spawn lock; only the notify socket is inherited) and workers that die with the daemon
  (`PR_SET_PDEATHSIG` or a pipe-close watch); deadlines on the proxy's wait for the accept, the
  handshake and each reply, an expiry treated as a reset; after locking and on every idle tick,
  the lock path still names the locked inode (device and inode), else shut down; `setsid` as the
  daemon's first act, before the lock.
- **Reuse considered:** std file locks (Rust 1.89), `rustix`, Tokio's `UnixListener`, `lsp-server`'s
  message type; sccache's spawn handshake, Biome's `lsp-proxy` and buck2's version check copied as
  designs (ADR 0021). As built: all of these; `proptest-state-machine` weighed and not taken (below);
  no daemonizing or lock crate (plan §16.3).
- **Decided (IDX-12, 2026-11-19):** the daemon notices its socket file removed under it and stops:
  on its tick it compares the file at the path with the one it bound, and shuts down as on SIGTERM
  (no proxy can reach it, and a spawned daemon fails the lock it holds, so serving on would starve
  every new client). Model first: `formal/daemon.qnt`'s fault `sweep` and daemon move
  `noticeSwept`, `OwnerReachable` allowing the swept state, the scenario `sweptSocketStops` (its
  regression trace committed), the liveness control `progressStepIgnoringSweep` and its cycle test;
  Apalache at `steps = 8` took 552 s (was 462 s), inside `formal.yml`'s budget
  (`doc/formal-models.md`, decision 8).
- **Decided (IDX-12):** the notify socket is a path, one per spawn (`<state>/n-<12 hex digits>`:
  the process's pid and its spawn count, a fixed width checked with `sock` against `sun_path` when
  the state directory's socket path is made), not an inherited descriptor: every descriptor stays
  close-on-exec, with no exception. A shared path let a notice from an earlier, abandoned spawn's
  daemon reach the next spawner (found by the driver's generated `spawnTimeout` steps). The
  proxy's waits are `poll(2)` with the time left (its socket non-blocking; the notify socket
  polled with the child's pidfd on Linux, in slices of `jfl_process::EXIT_RECHECK` elsewhere, as
  `jfl-process` waits), and a proxy refused the spawn lock blocks on it (`Flock::acquire`): no
  sleep and no socket timeout in `jfl-adapter-ipc` or the proxy.
- **Decided (owner, 2026-11-24, H1; ADR 0039):** a timed wait is a deadline on an event or a
  periodic tick, and only in `jfl-composition`'s `daemon/timer.rs` (the daemon's idle and
  lock-path tick, its handshake and write deadlines: Tokio's `interval` and `timeout`), under the
  new `timer` grant `architecture.toml` gives `jfl-composition` alone; plain sleeps and polling
  loops stay banned everywhere, and the `sleep` grant stays `jfl-testkit`'s. ADR 0039 supersedes
  ADR 0010's sleeping rule; plan §6.5 and fnd §2.4 say the same.
- **Decided (IDX-12):** a version mismatch replaces the old daemon (ADR 0021, plan §6.6): the
  daemon answers `VersionMismatch` and keeps the connection open for `jfl/stop` alone (frozen
  across majors), which it honours; the proxy sends `jfl/stop` on that connection, reads the
  answer and the connection's end, connects again and spawns its own. The proxy decides, not the
  daemon, because only the proxy knows it needs its own version: a daemon cannot tell an upgrade
  from a stale client. A proxy whose own spawn mismatches too (a broken install) gives up with
  `Incompatible` instead of looping. Pinned by
  `tests/daemon.rs::should_stop_the_daemon_of_another_major_and_start_its_own_when_a_proxy_connects`
  and `::should_serve_only_stop_when_the_handshake_announced_another_major`.
- **Decided (IDX-12 review, M1):** each connection has a writer task draining a bounded outbox
  (64 replies), each write under a 30 s deadline; an expired write or a full outbox severs the
  connection (its tasks end, its socket closes), so the loop never waits on a peer and no
  half-written frame is followed by another. Pinned by
  `tests/daemon.rs::should_keep_serving_others_and_sigterm_when_a_client_stops_reading`.
- **Decided (IDX-12):** plan §5.3's proposed `/tmp/jfl-<euid>/` fallback is not built: a socket path
  over `sun_path`'s limit is refused with the limit named (`jfl_adapter_ipc::socket`), so the
  fallback stays Proposed.
- **As built (IDX-12):** `jfl-adapter-ipc` (state directory, `Flock`, socket path, Tokio listener
  with the peer-uid check, std client with deadlines, notify datagrams, `lsp_server::Message`
  classification of frames from `jfl-protocol`'s bounded decoder); `jfl-composition::daemon` (the
  steppable host, `stepped` for the driver, the proxy, the run loop with `setsid` first, SIGTERM,
  the idle tick with the lock-path and socket-path checks, the shutdown order, `jfl/stop`, the
  `ProcessLauncher` on `jfl-process`'s detached mode, and the request seam `service::Service`, whose
  `Unwired` answers status without views and every query with an error, never `complete=true`);
  `jfl daemon` in `jfl-cli`. The state directory reaches the services through `run::run`'s
  factory, called with the checked `StateDir` once the lock is held (the summary store's place,
  IDX-09). Not wired yet: `lsp_server`'s `log` is not bridged (no subscriber is installed);
  a ranged `didChange` is LSP-02's document sync (the host keeps full-text changes).
- **Remaining (IDX-12 lands as a slice, 2026-11-19):** the `endpoint` contract suite (below; LSP-02
  needs the daemon, not the suite); the tracing subscriber the
  daemon is first to install, keeping the `lsp_server` target below DEBUG; workers that die with
  the daemon belong to the first worker (SEM-04), the daemon starts none yet. Review LOWs left: the
  proxy's `connect` has no deadline of its own (a Unix connect blocks only on a full backlog); a
  proxy that dies while awaiting leaves its `n-*` notify file; a connection's overlays are not
  bounded (plan §5.9); `Proxy::call` bounds each wait by its reply budget, not by what is left of
  the call's; the liveness control `progressStepIgnoringSweep` runs by hand only (the registry
  takes one control per model); the state directory is checked by its last component only, and
  the shutdown's unlink compares then removes (a window after a lost lock only); nothing is logged
  (refused peers, accept and write failures); `daemon.log` is neither reset to `0600` nor bounded;
  the bench can leave a daemon on an error path; the test daemon is a bin of a production crate
  (a release builds `--bin jfl` only). Fixed in the review round: a malformed request is answered
  with its id when one can be read; a failed accept pauses accepting until the next tick; a proxy
  reaps the daemons it spawned; test guards kill only unreaped children.
- **Accept:**
  - [x] `conformance-replay` green for `daemon`; the negative control fails at its step (the five regression traces and 240 generated traces at six seeds conform; the control diverges at the first shutdown step of each committed trace with one: `tests/replay.rs::should_diverge_at_the_shutdown_when_the_daemon_control_releases_first`)
  - [x] integration tests: a second daemon on the same state dir exits with a clear error; modes are `0700`/`0600` (also under a non-root uid via `setpriv`, since the sandbox runs as root); an existing state dir with mode `0755` or another owner is refused; a peer with another uid is refused; two clients racing start one daemon (`jfl-adapter-ipc/tests/endpoint.rs`, `jfl-composition/tests/daemon.rs`)
  - [x] after a daemon crash a client reconnects and the new daemon holds no overlay of a dead connection (the `daemon-crash-with-open-documents` trace on the host in process; `tests/daemon.rs::should_reconnect_to_a_new_daemon_with_its_document_when_the_daemon_crashed` with a killed process)
  - [x] a reference-machine test of the host's lock, socket and connection states, with `EventuallyServed`'s reduction (once faults stop, every waiting client is served within 60 system moves): plain `proptest`, not `proptest-state-machine`, whose default features add 16 crates against the std-only proptest of `architecture.toml` (orchestrator's decision, IDX-12) (`jfl-composition/tests/host_machine.rs`; ADR 0007, amended; ver §6.4)
  - [x] reports the metrics it affects (`just bench-daemon`, `doc/bench/README.md`); no corpus applies (none of it reads a Java file; the orchestrator to confirm this reading of the clause)
  - [x] the `endpoint` contract suite (ver §5): one suite over an in-memory duplex and `jfl-adapter-ipc`, with a deliberately broken implementation failing it (IDX-12b: `jfl_testkit::contracts::endpoint`, `crates/jfl-adapter-ipc/tests/contract.rs`)
- **Impact:** protocol (endpoint); new authority (sockets).

#### IDX-12b: Daemon and IPC follow-ups: a bounded wait for the spawn lock, the `endpoint` contract suite
- **Depends on:** IDX-12, FND-18, IDX-09e, LSP-02. **Model:** deep. **Size:** M. **Parallel with:** LSP-03.
- **Cites:** plan §5.2, §5.3, §6.5, §7.2; ver §2, §5, §6; ADR 0007, ADR 0039; `doc/formal-models.md`
  (the daemon's decisions 6 and 9, IDX-12's obligation 8); the IDX-12, LSP-02 and FND-18 reviews.
- **Why:** the items left on IDX-12 (its last Accept box, the `endpoint` suite), FND-18 (its
  follow-up: `Proxy::wait_spawn_lock` blocked in `Flock::acquire` without bound, so a suspended
  spawner, a Ctrl-Z'd `jfl` mid-spawn or any process that locks `spawn.lock`, held every proxy that
  found no daemon for ever, and `Proxy::call`'s "within `budget` in all" did not hold) and IDX-09e
  (a daemon-level test of a rescan during a settle, ready once `tests/daemon.rs` was free).
- **Decided (IDX-12b): the proxy's wait for the spawn lock is bounded, and its expiry is the
  model's refused `takeSpawnLock`** ("waits and connects again"): no model change (ADR 0007
  checked; `doc/formal-models.md` decision 6 and obligation 8 say so). Each wait lasts at most the
  call's time left and its spawn budget (a running holder's longest hold: its notify wait); an
  expired one leaves the proxy `Disconnected`, so it connects again (the holder's daemon may listen
  by now) and waits again; a call whose deadline passes while the lock is still held and no daemon
  answers fails with `LockError::Held` naming `spawn.lock`, the proxy `Disconnected` with its
  documents and request kept. `flock(2)` cannot be polled, so the wait is
  `jfl_adapter_ipc::LockWait`: a thread (the crate's `spawn` grant) blocks in it and hands the lock
  over a bounded channel, ringing a `Bell` the proxy polls with its time left (`poll(2)`; no sleep,
  no timed wait); a wait that expired is kept for the next wait of the same call only, so a call
  that keeps finding no daemon starts one such thread, and one abandoned (a daemon answered, or the
  call ended, whatever its end, `abandon` included) releases the lock as soon as its thread gets it.
  **Why the model needs no change** (re-checked after the review, which found the first version
  kept the wait past its call: a thread took the lock once its holder let go and parked it in an
  idle `jfl lsp` until its next call, refusing every other proxy and making a daemon's shutdown
  wait its 15 s and stop alone, which `Progress` forbids): now nothing is pending once a call
  ends, and within a call a thread that gets the lock holds it only until the proxy's next step,
  which follows at once (an expired wait leaves the proxy `Disconnected`, and its connect then
  either drops the wait, releasing the lock, or finds no daemon and takes it); an abandoned
  thread holds it only between its `flock` and its failed hand-over, with no wait in between. Each
  is the previous holder's release delayed by that step, an ordering the model already allows, so
  a refused `takeSpawnLock` (lock held at the expiry) and a successful one (the wait got it) are
  the only proxy moves (pinned by
  `tests/daemon.rs::should_hold_no_spawn_lock_while_idle_when_its_call_ended_on_a_held_one`, red
  on the first version). `jfl lsp` answers a call that ended on a held lock `ServerCancelled`, as
  any call that reached its deadline (`lsp::tests::should_answer_server_cancelled_when_the_call_ended_on_a_held_spawn_lock`).
  Weighed and not taken: inotify's close events on the lock file (Linux only, and
  `__fput` reports the close before it drops the flock, so a waiter can retry too early and sleep
  to its deadline) and a poll in slices (a polling loop).
- **Decided (IDX-12b): the `endpoint` contract** (ver §5) is `jfl_testkit::contracts::endpoint`:
  its own vocabulary (`jfl-testkit` may not name `jfl-adapter-ipc`), a `Connection` whose client
  and server halves the suite drives one call at a time, the server reporting each frame as a
  `Read` (the adapter's `Incoming`). Ten cases: frames in order both ways; frames of 1 MiB whole
  both ways; a body that is not a message answered with its id and the framing kept; a frame over
  the 16 MiB limit skipped and the next one read; a client body over the limit refused with
  nothing written; a clean end that stays clean; the server's close the client's end; a client
  read whose deadline passed losing nothing; a truncated frame never a clean end, then or after;
  lost framing never resynchronised on a guess. The fake is `DuplexEndpoint`, an in-memory duplex
  over `jfl-protocol`'s decoder; eleven broken carriers each fail exactly one case, every case
  failed by at least one (`truncated_frame_is_not_clean` by two). The fake shares that
  decoder with the adapter on purpose: the framing is `jfl-protocol`'s contract, pinned by its own
  property tests, so the suite checks the carrier (the socket, the reader and writer, the ends,
  the classification, which the fake does on its own with `serde_json` rather than
  `lsp_server`). The real carrier
  (`crates/jfl-adapter-ipc/tests/contract.rs`) runs the daemon side on a thread and runtime of its
  own, its reader reading ahead and its writer fed through Tokio's bounded channels (the `sync`
  feature, a dev feature of `jfl-adapter-ipc` now). The suite found a bug: `ConnReader::next`
  promised "always the same end" after an end and returned a clean end instead, so a truncated
  frame read as a clean end on the second read (fixed: the end is kept).
- **Also (the reviews' LOWs, cheap):** a spawner that died while it waited left its `n-*` notify
  socket for ever; the next holder of the spawn lock removes every one it finds
  (`StateDir::remove_notify_sockets`), and `Proxy::quit` drops its notify socket before the spawn
  lock, as `await_notice` does (and a proxy dropped without `quit` the same, its fields declared
  in that order). `daemon.log` is reset to `0600` at every spawn and emptied when it
  has grown past `daemon::LOG_CAP` (4 MiB; its daemons write only warnings and errors).
- **Version mismatch:** already pinned by `tests/daemon.rs::should_stop_the_daemon_of_another_major_and_start_its_own_when_a_proxy_connects`
  and `::should_serve_only_stop_when_the_handshake_announced_another_major` (IDX-12's card lists
  it as decided and pinned); nothing to add.
- **Reuse considered:** std's `File::lock` and `mpsc::sync_channel`, the crate's own `Bell`
  (LSP-04) and `poll(2)` helper; no lock crate (plan §16.3). The contract suite follows
  `process_runner`'s shape (a vocabulary of its own, a fake, broken carriers in its tests).
- **Speed:** no bench metric applies (ADR 0031): the proxy's wait changes only while another
  process holds the spawn lock, and the rest is tests and the spawn's housekeeping, which no
  benchmark measures.
- **Left (the cards' LOWs not taken here):**
  - the `endpoint` suite has no cancellation case (`ConnReader::next` is cancel-safe between
    frames), no read-failure end (`End::Read`, a reset), and its duplex cannot be told to fail
    (ver §5); no consumer uses it as a fake yet;
  - `daemon.log` is opened without `O_NOFOLLOW` (the `0700` state directory admits no other
    user), and its cap is checked only at a spawn, so one long-lived daemon's log can grow past it;
  - the proxy's `connect` has no deadline of its own (a Unix connect blocks only on a full
    backlog), and neither has `client::listening`, the second check;
  - a connection's overlays and the session's open documents are not bounded in number (plan
    §5.9);
  - the liveness control `progressStepIgnoringSweep` runs by hand only (the registry takes one
    control per model);
  - the state directory is checked by its last component only, and the shutdown's unlink compares
    then removes (a window after a lost lock only);
  - nothing is logged through a subscriber (refused peers, accept and write failures): the tracing
    subscriber, with `lsp_server`'s `log` kept below DEBUG, is still to come;
  - the bench can leave a daemon on an error path; the test daemon is a bin of a production crate
    (a release builds `--bin jfl` only);
  - LSP-02's left items on the views (`settle`'s reads, `head_commit` inline, hover) are the views'
    and LSP-03's, not the daemon's.
- **Accept:**
  - [x] a call that ended on a held spawn lock leaves its idle proxy holding nothing once the holder lets go (`tests/daemon.rs::should_hold_no_spawn_lock_while_idle_when_its_call_ended_on_a_held_one`; red on the first version, which kept the wait); `jfl lsp` answers it `ServerCancelled` (`lsp::tests::should_answer_server_cancelled_when_the_call_ended_on_a_held_spawn_lock`)
  - [x] a held spawn lock ends a call at its deadline with `LockError::Held` naming `spawn.lock`, spawning nothing, the proxy `Disconnected`; before IDX-12b the call never returned (`tests/daemon.rs::should_end_the_call_at_its_deadline_naming_the_spawn_lock_when_its_holder_never_lets_go`, red on the old proxy at its 20 s guard)
  - [x] a holder that lets go during the wait wakes it at once (a spawn budget past the call's, so a missed wake would end the call): the proxy spawns and is served (`::should_spawn_and_serve_when_the_holder_of_the_spawn_lock_lets_go_during_the_wait`, the release after `/proc/locks` lists the proxy's thread blocked); the hand-over and an abandoned wait's release, its thread first seen blocked in `flock` (`jfl-adapter-ipc`'s `lock::tests`)
  - [x] the `endpoint` contract suite over the in-memory duplex and `jfl-adapter-ipc`, each of eleven broken carriers failing exactly one case, every case covered (`jfl-testkit`'s `contracts::endpoint::tests`, `crates/jfl-adapter-ipc/tests/contract.rs`; the old `ConnReader::next` fails `truncated_frame_is_not_clean`)
  - [x] a rescan during a settle at daemon level, forced every time: the test daemon (`src/bin/jfl-composition-test-daemon.rs`, never shipped) holds the views' background work while `<state>/test-hold-settle` exists, so a commit in a linked worktree with all three slices left is answered at exactly the open's generation plus one (the rescan's), from the new `HEAD`, incomplete; with the marker removed the view is complete only after the three slices' generations (one more when the commit's own `.git` event sets a second rescan, which leaves the files again: its timing is the watcher's, so that count is not asserted; 3 runs in 50 under load had it), every answer before incomplete (`tests/daemon.rs::should_leave_the_deferred_files_to_the_slices_when_a_commit_in_a_linked_worktree_comes_during_the_settle`; with the rescan reading the deferred files again it fails, answered complete at once)
  - [x] a dead spawner's notify socket removed by the next spawn; `daemon.log` reset to `0600` and emptied past its cap, kept under it (`tests/daemon.rs`, three tests)
  - [x] the affected tests repeated under load, 4 CPU hogs, each test binary as one process (tests as threads): `tests/daemon.rs` whole (29 tests) 50 runs, no failure, after a first 50 whose 3 failures were the rescan test's exact final generation (the commit's `.git` event's extra rescan, now not asserted); the `endpoint` contract on the socket 50 runs and `jfl-adapter-ipc`'s `lock::tests` 50 runs, no failure; `just check` green
- **Impact:** `jfl-adapter-ipc` (`LockWait`; `ConnReader::next` keeps its end;
  `StateDir::remove_notify_sockets`; dev-dependencies `jfl-testkit` and Tokio's `sync`);
  `jfl-composition` (the proxy's bounded wait for the spawn lock, dropped at every call's end; the
  notify sweep, the notify socket released before the spawn lock; `daemon.log`'s mode and cap;
  `jfl lsp`'s `ServerCancelled` for a held lock; the test daemon's settle hold); `jfl-testkit` (`contracts::endpoint`); `architecture.toml` (the
  dev feature); tests; plan §5.2; `doc/formal-models.md`.

#### IDX-16: Other JVM languages' sources make answers incomplete
- **Depends on:** IDX-11. **Model:** deep. **Size:** M. **Parallel with:** FND-18.
- **Cites:** plan §1.4, §2.1, §4.2; ADR 0014, ADR 0031. Approved by the owner, 2026-11-24.
- **Why:** Gradle repositories mix Java with Kotlin, Groovy or Scala, which call Java declarations
  and declare what Java names bind to. The syntax index reads only `.java` (plan §1.4), and
  references, definitions and hover answered `complete=true` while a Kotlin file of the view used
  the target: `jfl-application`'s `tests/queries.rs::should_answer_incomplete_when_a_kotlin_file_of_the_view_may_use_the_target`
  failed on 73f88eb (`Tally.post(int)`'s references complete with `Ledger.kt` calling it).
- **Done:** one allowlist registry, `jfl_application::source_tree::source_kind` over
  `OTHER_JVM_EXTENSIONS` (`.kt`, `.kts`, `.groovy`, `.gvy`, `.gy`, `.gsh`, `.scala`, `.sc`,
  `.clj`, `.cljc`, `.xtend`, `.jsp`, `.jspf`, `.jspx`, `.tag`, `.tagx`, `.aj`, `.bsh`, `.gsp`,
  `.jte`, `.kte`, ASCII case ignored, each with its reason; `.cljs`, `.py`, `.rb`, `.js`, `.xml`,
  reflective templates (`.ftl`, `.vm`, Thymeleaf) and string references left out with theirs) and
  `BUILD_SCRIPT_SUFFIXES` (`.gradle`, `.gradle.kts`). The fs adapter's walk and the testkit fake
  record such files by name under the `.java` exclusion rules (`Listing::other`, no stat, no
  read, never against the file cap), and the git adapter's `ls-files` names them too
  (`TRACKED_PATHSPECS`), so a tracked file under a `.gitignore`d or build-output directory is
  unioned in as `.java` files are. The view service keeps the last scan's `OtherSources` and
  hands it to each request. `OtherLanguageSources { files }`, worded
  `N files in other JVM languages not indexed` (IDX-27 dropped "JVM"), is added by references
  (files that can see the target's file), workspace symbols (any in the view), and definition and
  hover (files that can see the request's file) unless the binding is proved exact; a proved
  binding keeps `complete` except when an AspectJ file can see the request's file (inter-type declarations and
  `declare parents` add members and supertypes to Java classes). Build scripts and `buildSrc`'s
  sources count only for a file in build logic (under `buildSrc`, or below a directory other
  than the root holding a settings file). Hints for those names are no longer dropped
  (`hint_excluded`): a file created or removed rescans; an edit of a counted file that still
  exists costs one stat, not a rescan.
- **Decided here:** build scripts are scoped to build logic, not counted for every target (every
  Gradle repository would otherwise never answer complete); other-language sources in an
  included build count for every target (an included build can substitute a library the main
  build uses), those under `buildSrc` only for build logic. A proved-exact definition keeps
  `complete` beside every language but AspectJ (the orchestrator's decision, 2026-11-24, on the
  review's reading of the prover). **Known limitation until M3:** the build-logic rule is by
  directory; build logic that compiles sources from elsewhere (`buildSrc` with
  `srcDir("../src/main/java")`, an included build whose source directories lie outside it,
  `buildscript { classpath files(...) }` naming a project's output), and an included build
  without its own settings file (Gradle 8 refuses one), are not seen, so a build script's use of
  such a declaration is not counted (plan §2.1).
- **Cost seen:** `.jsp` in test resources counts like any source: fineract's one
  (`integration-tests/src/test/resources/image-text-wrong-content.jsp`) withdraws `complete`
  from all of its answers.
- **Follow-ups:** workspace symbols do not withdraw `complete` for `SyntaxErrors` (a gap older
  than this card; a card of its own); re-measure the common-name references on a quiet machine,
  runs interleaved with main's, before M1's bench gate takes them as a baseline. A `.kt` or
  `.groovy` writer into a watched, `.gitignore`d directory (a code generator's output not beside
  a build file) now costs a rescan per file, as `.java` already did.
- **Kotlin as an indexed language** is a DEC-02 question, not this card's.
- **Reuse considered:** none needed: a name allowlist over the existing walk (`ignore`) and the
  existing `ls-files` call.
- **Accept:**
  - [x] the bug confirmed by a failing test first (`tests/queries.rs::should_answer_incomplete_when_a_kotlin_file_of_the_view_may_use_the_target`, red on 73f88eb)
  - [x] one registry of extensions with a reason each (`source_tree::tests::should_classify_a_file_by_its_extension_when_a_listing_meets_it`); the `source_tree` contract suite's `counts_other_jvm_sources` for the fake and the fs adapter, failed by `HidesOtherSources`; the `repo_probe` contract suite's `tracked_lists_other_jvm_sources` for the fake and the git adapter, failed by `NoTrackedOthers`; the union (`tests/view_service.rs::should_count_a_tracked_other_language_file_when_the_listing_cannot_see_it`)
  - [x] the reason's wording and its protocol golden first (`jfl.references.response.other-languages`; `envelope::tests::should_word_each_query_reason_when_a_query_cannot_prove_its_answer`)
  - [x] component tests for references, hover's counts and workspace symbols (`tests/queries.rs`), for definitions proved and not proved, with Kotlin and with an aspect (`should_keep_a_proved_definition_complete_when_only_kotlin_can_see_it`, `should_withdraw_complete_from_a_proved_definition_when_an_aspect_can_see_it`), build logic's scope (`jfl-adapter-java`'s `tests/definitions/references.rs::should_count_build_scripts_and_build_src_only_for_build_logic_when_a_view_has_them`), and the count kept current by hints (`tests/view_service.rs::should_count_other_language_files_again_when_one_is_created_or_removed`)
  - [x] `just bench-views medium` before and after (`doc/bench/README.md`): no change past this VM's noise; spring-framework counts 436 such files (396 `.kt`, 17 `.groovy`, 13 `.aj`, 6 `.bsh`, 4 `.jsp`; its 34 `.gradle` scripts are build logic's) and every one of its 100 references answers says `436 files in other JVM languages not indexed`; junit-framework (small) counts 164 (154 `.kt`, 6 `.jte`, 4 `.groovy`; 79 `.gradle.kts` scripts scoped), and its 79 references answers that were complete are not
- **Impact:** protocol (an additive `incomplete_because` reason); completeness of references, definition, hover and workspace symbols; the `source_tree` and `repo_probe` contract suites.

#### IDX-17: The language seam: a registry, an indexer per language, language-tagged summaries
- **Depends on:** IDX-16. **Model:** deep. **Size:** L. **Parallel with:** —.
- **Cites:** plan §5, §6.1, §6.3, §6.4; fnd §2, §6; ADR 0014, ADR 0031. Approved by the owner,
  2026-11-24 ("option 2"), on the Go and Python research's section 6 (its prerequisite: generalise
  the Java-shaped summary vocabulary and move the Java resolution rules out of
  `jfl-application`).
- **Why:** Java was assumed throughout: the listing matched `.java` in four places, the
  `SyntaxIndexer` port had one implementation and no language, and a summary did not say what
  it was a summary of. Adding Go, Kotlin or Python should mean a new adapter and resolver, not
  edits across the core. No second language is added here, and behaviour does not change.
- **Done (slice 1, this card's commit):**
  - **The registry:** `jfl_application::languages` is the one place that maps a file name to a
    language: `INDEXED_LANGUAGES` (`Language::Java` with `.java`, matched case-sensitively as
    `javac` does) beside IDX-16's `OTHER_JVM_EXTENSIONS` and `BUILD_SCRIPT_SUFFIXES`, which moved
    there from `source_tree` (re-exported, so their paths still work). `source_kind` gives
    `SourceKind::Indexed(Language)` for an indexed file. The fs adapter's walk, the testkit's fake
    tree, the git adapter's `ls-files` parsers, the hint filter and the view service ask the
    registry (`indexed_language`, `indexed_language_of_bytes` for names that are not UTF-8,
    `is_indexed_file_name`); `JAVA_EXTENSION` and `is_java_file_name` are gone, and the git
    adapter's `TRACKED_PATHSPECS` test checks the registry's indexed extensions too. A static
    table rather than one injected by composition: the listing, the pathspecs, the hints and the
    view service classify names with no port between them, and one `const` keeps them in
    agreement by construction (the module's documentation says why, and when injection would pay).
  - **An indexer per language:** `SyntaxIndexer::language()` names the language an indexer reads;
    the view service and the queries reach the set through the new `SyntaxIndexers` port, whose
    calls name the file's language (`key_inputs`, `index`, `site_syntax`, `sites_syntax`). Every
    single `SyntaxIndexer` is the set of its one language (a blanket impl), and a language with no
    indexer is refused (`SyntaxIndexError::NoIndexer`, a gap), never read as another.
    `jfl-composition::languages` names each language's adapter (`Indexers`, `indexers(pool)`).
    The daemon's `Views` builds its engine from it, and so does the syntax diagnostics pass
    (`daemon/diagnostics.rs`, as `Indexers<()>`); no other place builds a `JavaIndexer`. A second language there replaces `Indexers` by
    a struct with one indexer per language whose methods `match` on the language. Generic, not
    `dyn`: the port's `impl Future` methods would need a box per parse otherwise.
  - **Language-tagged summaries:** `jfl_domain::Language` (an enum with a stable code and a name;
    an enum so that every exhaustive `match` lists what a new language must decide), and
    `SummaryParts::language`, `FileSummary::language()`; `SummaryBuilder::new(language)` and no
    `Default` on the summary types, so no summary is Java by omission. `FileText` carries the
    language too, which routes the scope facts. The store's entry format is 3 (the language's
    code in the head; a format-2 store is discarded whole on open, never migrated, fnd §6). The
    summariser version and every `SyntaxKey` are unchanged; the API digest does not read the
    language (a file's language follows from its name, which no two summaries of one key differ
    in).
  - **Goldens:** the 71 summary goldens under `fixtures/java/summaries/` gain one line,
    `"language": "java"`, and nothing else; `fixtures.lock` moves with them.
- **Decided (owner, 2026-12-21, option (a)):** where the Java resolution rules go in slice 2.
  The owner followed the recommendation; plan §5.6, §6.1, §6.2, §6.3, §6.4, fnd §2.1 and DEC-04's
  and SEM-01's cards now say so (slice 2 below), and DEC-04 keeps the SCIP baseline question.
  The question as it was put: **this conflicted with the plan:** plan §5.6, plan §6.1, fnd §2.1 and DEC-04's card all say that
  a resolver of our own is the pure crate `jfl-resolve`, named by DEC-04, an owner decision.
  Today's resolver awaits the async `Sources` and `Deadline` ports of `jfl-application`, which a
  pure crate may not name (plan §6.3). The two options:
  - **(a) `jfl-lang-java`, with the adapter role and no grants:** it depends on `jfl-domain` and
    `jfl-application` only, implements a per-language resolver port that `jfl-application` owns,
    and is wired by composition beside the indexer. The resolver moves as it is.
    - The architecture checker stays as it is, since the adapter role already exists. A new crate
      role would instead be a gate change: the roles in `architecture.toml` and the role list of
      `jfl-architecture`'s policy.
    - It adds a row to plan §6.1 and §6.3, with its `members`, `architecture.toml`, `deny.toml`
      and `clippy.toml` entries.
    - The owner must supersede plan §5.6's `jfl-resolve` wording.
    - It keeps the JLS rules apart from the tree-sitter grammar, so the javac differential runs
      without the C build.
  - **(b) the pure `jfl-resolve`,** as the plan foresees (`#![no_std]`, fnd §2.3). The resolver
    must first be restructured off the async `Sources` and `Deadline` ports, onto a snapshot the
    caller fills, and the port's vocabulary goes into `jfl-domain`. This is heavier than a move,
    but it matches the plan and the no_std discipline.

  Putting the rules into `jfl-adapter-java` was weighed and set aside: it would tie the JLS rules
  to the C grammar and its build. Slice 2 starts only once the owner has chosen.
- **Decided (the owner, 2026-12-21): option (a).** Java's lookup rules go to a new
  `jfl-lang-java` crate in slice 2, with the adapter role and no grants, as (a) describes; the
  crate is not built yet. Plan §5.6's `jfl-resolve` wording is superseded by slice 2's commit,
  with the plan rows and the crate's entries.
- **Audit: the summary vocabulary (`jfl-domain`).** Language-neutral already: a declaration's
  name, range and name range, its container (`parent`), its header text (`signature`), the
  string arena, reference sites by name, range and arity, `syntax_errors`, `Declarations` and the
  name postings. Java-shaped: `DeclKind`'s eleven kinds; `Modifiers` (Java's fourteen and
  `varargs`); `Import`'s `is_static`, `on_demand` and `module` (JEP 511); `package` as a dotted
  name; `params` erased by Java's rules (`erase_parameter_type`); `supertypes` and `permits`
  (`extends`/`implements`/`permits`); `annotations`; `javadoc`; `RefShape`'s `New`, `MethodRef`
  and `Annotation`; `SymbolId`'s text form (`pkg.Type$Nested#member(params)`, `<init>`, `$`
  quoting); the API digest's reading of all of these. **The split** (planned for slice 3; moved
  to IDX-23 on 2026-12-21): a neutral
  declaration (kind as a neutral category plus the language's own kind code, name, ranges,
  container, signature) and a per-language extension table keyed by `DeclId` (for Java:
  modifiers, parameters, supertypes, permits, annotations, Javadoc), with imports and the package
  in the same extension; the symbol text form becomes per language. A format bump again (a
  cache), goldens changed only by renames.
- **Audit: `jfl-protocol` and the LSP mapping.** No message carries a language, and none needs
  one yet. Java-shaped, each additive to fix and none trivial enough for this card (each is a
  protocol minor and a golden): `SymbolKind`'s variants mirror `DeclKind` (a Go `func` or
  `struct`, a Python `def` needs new variants; `Other` keeps old readers safe); `SymbolFilter`'s
  `class`/`method`/`field` grouping; `DiagnosticSource::Javac`; `Reason::NoClasspath` and its
  wording, and `method_ref`; IDX-16's reason wording ("files in other JVM languages not
  indexed"). These items are carded as IDX-27 (2026-12-21). The LSP adapter ignores `didOpen`'s
  `languageId`. ~~The daemon's syntax diagnostics parse every open document with the Java
  indexer whatever its name; that coordinator is not routed here.~~ Routed by the registry in
  slice 3 (2026-12-21; see "Done (slice 3)"). There is no `.lsp.json` yet (LSP-05).
- **Done (slice 2, option (a)):**
  - **The port:** `jfl_application::resolver`'s `NameResolver` (one language's rules: `facts`,
    `provable`, `resolve_site`, `prove`, `reach`, `may_use`, `implicit_uses`, `receiver_is_this`,
    `identifiers`, `documentation`) and the `NameResolvers` set (one resolver is the set of its
    one language, as with the indexers). It is synchronous and object-safe, since a resolver awaits
    nothing. The `QueryCache` holds the set as `Arc<dyn NameResolvers>` (`QueryCache::new(resolvers)`),
    so no query's signature names a language, and the tables are built with what each file's
    language decides about it (`FileFacts`: members it may lack, a source generator).
  - **The neutral vocabulary** stays in `jfl_application::queries::snapshot`: the name tables
    (`Snapshot`, its update), `Hit`, `Outcome`, `Unproved`, `Cursor` and `Lookup` (one query's
    budget of 20,000 lookups and its deadline, read every 64). The generic queries, the envelope,
    `admit` (the allowlist of `exact`) and every completeness rule that is not Java's read only
    these.
  - **`jfl-lang-java`** (adapter, no grants; `jfl-domain` and `jfl-application` only):
    `resolve.rs`, `resolve/prove.rs` and `scan.rs` moved as they were. The member walks and the
    budget moved from the old `Resolver` to `Lookup`. Also moved: `PROCESSOR_PACKAGES` and the
    Lombok rule (as `facts`), the shape filter `provable`, and the references rules `compatible`,
    `implicit` and `package_private` (as `may_use`, `implicit_uses` and `reach`). `JavaResolver`
    implements the port. Composition's `languages::resolvers()` wires it beside `indexers`, and
    the daemon, the benches and the tests build their cache from it.
  - **Tests moved with what they pin**, every test name kept: the scope and proof unit tests
    moved to `jfl-lang-java`; the tables' unit tests (update ≡ fresh build, declared twice) stayed
    in `jfl-application`. `jfl-application`'s `tests/queries.rs` and its query goldens moved to
    `jfl-lang-java/tests/` (they pin the Java rules). The javac differential
    (`tests/definitions/`, with `tests/fixtures/javac/`) moved from `jfl-adapter-java` to
    `jfl-composition`, the one crate that sees both the indexer and the resolver; adapters never
    name each other. `just javac-bindings` writes there now. Every fixture is byte-identical:
    `fixtures.lock` moved only paths, and `fixtures/java/README.md` changed its paths.
  - **The `name_resolver` contract suite** (`jfl_testkit::contracts::name_resolver`, ver §5) runs
    against the testkit's `ByNameResolver` and against `JavaResolver` (`jfl-lang-java`'s
    `tests/contract.rs`). Its ten cases run over the shop project's tables:
    - a binding names only declarations of the site's name;
    - what a resolver binds, a references scan for that target keeps;
    - the cap on an unknown receiver's candidates;
    - determinism;
    - identifiers found by their text;
    - a proof over canned syntax names a declaration of the site's name, is deterministic, and
      a references scan keeps it (Java's test also asserts that Java proves some sites, so the
      case does not pass by proving nothing);
    - a spent budget claims nothing a full one does not;
    - an unseen target may be used implicitly;
    - facts depend on the summary alone.

    Its tests run nine broken implementations, each failing its case and no other. The fake's
    facts are `FileFacts::UNKNOWN`, as its documentation says.
  - **The port's trust boundary is written down** (`resolver`'s module documentation). `prove`,
    `reach`, `may_use`, `implicit_uses` and `facts` are trusted, and it says what checks each.
    `admit` now drops a proof that is not a declaration of the tables declaring the site's name
    (`queries::tests::should_not_answer_exact_when_a_resolver_proves_a_declaration_of_another_name`,
    written first and failing before the guard). For Java nothing changes: the goldens, the
    javac differential and the bench's exact counts are as before.
  - **Renames, no change of behaviour:** `RepoProbe::tracked_java` became `tracked_indexed`
    (`tracked_indexed_blocking` in the git adapter), the git adapter's `java_names` became
    `indexed_names`, and `Listing`'s documentation was reworded.
  - **Not moved: `SiteSyntax`, `SiteForm`, `Around`.** `jfl-adapter-java` produces them and
    `jfl-lang-java` reads them. Two adapters never name each other, so this vocabulary stays where
    both see it: `jfl-application`'s `syntax_indexer`, or `jfl-domain`. (IDX-24 decided:
    `jfl-application`'s `scope_facts`, language-tagged.)
- **Remains after slice 2 (2026-12-21: split, as "a card of its own" was too large for one
  commit):** slice 3, below, takes the diagnostics coordinator's routing and the benches'
  allocator, the two items that change no store format, existing golden or summary. The rest became cards of their
  own: the vocabulary split (IDX-23), the scope facts' home and the references query's reading of
  imports (IDX-24), and the language-neutral tests of `admit`, `other_languages` and
  `definition_others` (IDX-25). The protocol audit's items, which had no card, are IDX-27.
- **Accept (slice 2):**
  - [x] the port and its set route a language to its resolver
    (`resolver::tests::should_route_a_language_to_its_resolver_when_one_resolver_is_the_set`), and
    every indexed language has one wired (`jfl-composition`'s
    `languages::tests::should_wire_a_resolver_for_every_indexed_language_when_built`)
  - [x] `jfl-lang-java` is an adapter with no grants whose only edges are `jfl-domain` and
    `jfl-application` (`architecture.toml`, plan §6.3, `just check-only architecture`)
  - [x] the contract suite passes for the fake and for Java, and fails each broken implementation
    (`contracts::name_resolver::tests`, `jfl-lang-java`'s `tests/contract.rs`)
  - [x] behaviour unchanged: every test of the base commit runs under its own name. There are
    eight new tests: the port's routing, the composition wiring, the suite's two (fake and
    broken implementations), Java's two contract tests, and `admit`'s guard with its control.
    Goldens and fixtures are byte-identical, and the javac differential, `just javac-bindings
    check` and the conformance replay are as before
  - [x] speed and answers as before (`just bench-queries small`, 2026-12-21, on the session's
    4-vCPU sandbox, not a fixed runner; load average 1.6 to 2.4, from the other lane). Method:
    six runs of each binary, interleaved (base, new, base, new, ...). The new binary is this
    commit's. Both binaries were on mimalloc (see below); the base one was the bench at 59ce1ac
    with one added line in `main`,
    `std::hint::black_box(jfl_composition::daemon::stop_running as fn(&Path, Duration) -> bool)`,
    so it links composition's `#[global_allocator]`. That was a throwaway worktree, since
    removed. Every run gave the same answers: definitions 37 exact, 32 outside the index, 88
    possible only, 43 unresolved; references common 3 exact / 9915 possible, rare 46 exact /
    123 possible. Per-run p50s in run order, and the median:

    | Metric | Base runs (median) | New runs (median) |
    |:--|:--|:--|
    | definition alone (ms) | 0.894, 0.874, 1.028, 1.223, 1.131, 1.170 (1.079) | 0.859, 1.210, 1.182, 0.979, 1.090, 0.965 (1.034) |
    | request and definition (ms) | 1.293, 1.185, 1.653, 1.742, 1.591, 1.560 (1.575) | 1.170, 1.810, 1.729, 1.351, 1.508, 1.357 (1.433) |
    | hover (ms) | 0.252, 0.223, 0.257, 0.336, 0.331, 0.259 (0.258) | 0.229, 0.331, 0.367, 0.259, 0.287, 0.218 (0.273) |
    | after an edit, definition alone (ms) | 1.033, 0.816, 1.435, 1.100, 1.144, 1.074 (1.087) | 1.019, 1.372, 1.334, 1.169, 1.117, 1.093 (1.143) |
    | workspace symbols prefix (ms) | 3.219, 3.690, 3.465, 3.538, 2.872, 2.965 (3.342) | 2.794, 3.060, 2.926, 3.265, 3.912, 3.116 (3.088) |
    | references common (ms) | 4.056, 5.093, 7.286, 8.212, 6.002, 6.188 (6.095) | 4.769, 6.863, 5.175, 7.618, 6.770, 5.709 (6.239) |
    | references rare (ms) | 1.054, 1.741, 1.585, 1.900, 1.396, 1.143 (1.490) | 1.015, 1.272, 1.342, 1.279, 1.494, 1.595 (1.310) |
    | first query of the generation (ms) | 8.7, 8.2, 11.7, 11.9, 13.7, 12.3 (11.8) | 7.8, 12.3, 14.0, 9.6, 11.9, 8.7 (10.75) |
    | VmHWM after the open (MiB) | 39.9, 40.6, 39.8, 39.8, 41.5, 40.4 (40.1) | 38.7, 40.7, 40.3, 41.4, 39.4, 41.7 (40.5) |
    | VmHWM at the end (MiB) | 105.1, 106.8, 100.2, 104.7, 104.0, 104.2 (104.5) | 101.1, 101.1, 101.1, 100.7, 100.1, 100.4 (100.9) |

    The ranges of the two arms overlap on every metric, and the medians move both ways (from
    -12% for references rare to +6% for hover). These runs report; they never
    gate (ADR 0031). An earlier set of three pairs, before `admit`'s guard, gave the same
    answers and the same picture.

    **The allocator.** The bench now links composition's code, because it calls
    `languages::resolvers()`, and with it composition's global allocator (mimalloc). Before this
    change it ran on the system allocator: its old binary has no `_mi_` symbol, against 175 in
    the new one. So a raw run against the base commit shows about 11 MiB more after the open
    and 17 MiB more at the end. That is the allocator, not the port. The benches that still run
    on the system allocator were listed under the remains; slice 3 moved them to mimalloc and
    re-measured them.
- **Done (slice 3):**
  - **The syntax diagnostics route by language.** The daemon's worker
    (`jfl-composition`'s `daemon/diagnostics.rs`, `Work::compile`) classifies each open document
    by its name with the registry (`jfl_application::languages::indexed_language`, as a listing
    does), never by `didOpen`'s `languageId`, which a client may omit or spell its own way. It
    parses the text with that language's indexer through composition's new
    `languages::index_blocking`, a `match` on the `Language`, so a second language fails to
    compile until it has an arm. A document that no indexed language reads (a `.kt` file, a
    `README`) is no longer parsed as Java. Its one publication is an information remark at its
    start, code `not-indexed`: "this file is in no indexed language; its syntax was not checked".
    Not the empty set, which a client shows as a clean file (plan §2.1's honesty applied to a
    push), and not Java's errors, which are wrong. The coordinator, its epochs and what is
    published when are unchanged: every job is still answered, so `formal/diagnostics.qnt` and
    its driver do not move. Golden first: `fixtures/lsp/diagnostics-unindexed-language.jsonl`
    (named in `jfl-cli`'s `tests/lsp_transcripts.rs`). It also sends a `.kt` file labelled
    `languageId: "java"` and a `.java` file labelled `"kotlin"`, which pins "never the
    `languageId`" end to end: the first gets the remark, the second Java's error. Then
    `diagnostics::tests::should_not_parse_a_document_as_java_when_no_indexed_language_reads_its_name`
    and `languages::tests::should_index_by_the_language_when_the_blocking_form_is_called`.
    Before this slice the worker parsed that Kotlin text as Java, where `package demo` without
    its semicolon is already an error.
  - **Every `jfl-composition` bench runs on the daemon's allocator.** `diagnostics` and
    `syntax` build their indexer with composition's `languages::indexers(())`, and `diagnostics`
    times the routed `languages::index_blocking`, the call the daemon's worker makes. `store` and
    `views` name nothing of composition, so each has `use jfl_composition as _;` for the
    allocator alone (`store`'s indexer stays its own, since it reads the grammar's id before
    building it). Each binary had no `_mi_` symbol before and has 187 now
    (`nm <bench> | grep -c _mi_`); `lib.rs`'s documentation says so.
  - **Re-measured, small corpus** (junit-framework, 1,813 files; 2026-12-21, the session's
    4-vCPU sandbox, not a fixed runner; load average 2.4 to 3.3, from the other lane). Six runs
    of each binary, interleaved base, new, base, new. The base binaries are the four benches at
    82fec7f, on the system allocator; the new ones are this commit's, on mimalloc. Every run gave
    the same answers: 1,813 diagnostics published, 1,813 of 1,813 store entries read back equal,
    the same encoded and summary bytes, and 9,065 of 9,065 requests complete. Per-run values in
    run order, and the median:

    `diagnostics`:

    | Metric | Base (system allocator) runs (median) | New (mimalloc) runs (median) |
    |:--|:--|:--|
    | edit p50 ms | 0.263, 0.196, 0.199, 0.202, 0.281, 0.207 (0.2045) | 0.206, 0.177, 0.183, 0.191, 0.19, 0.222 (0.1905) |
    | edit p95 ms | 2.115, 1.703, 1.732, 1.746, 2.349, 1.636 (1.739) | 1.969, 1.567, 1.549, 1.616, 1.643, 2.083 (1.6295) |
    | coordinator p50 us | 6.8, 4.7, 4.8, 5.1, 6.5, 5 (5.05) | 1, 0.9, 0.9, 0.9, 0.9, 1.1 (0.9) |
    | largest file ms | 14.6, 9.2, 10.2, 10.2, 12.8, 9.9 (10.2) | 11.6, 9.4, 9.2, 13.5, 9.9, 9.7 (9.8) |

    `store`:

    | Metric | Base (system allocator) runs (median) | New (mimalloc) runs (median) |
    |:--|:--|:--|
    | full write 1t ms | 66, 66, 69, 68, 63, 64 (66) | 78, 67, 80, 68, 61, 58 (67.5) |
    | full write 4t ms | 41, 49, 44, 50, 36, 56 (46.5) | 47, 45, 42, 47, 51, 47 (47) |
    | open ms | 3, 5, 5, 5, 6, 6 (5) | 5, 4, 3, 5, 4, 4 (4) |
    | whole view ms | 9, 14, 9, 14, 11, 10 (10.5) | 12, 12, 8, 13, 12, 12 (12) |
    | decl+postings ms | 14, 19, 16, 20, 22, 17 (18) | 16, 15, 12, 21, 16, 14 (15.5) |
    | lookup ns | 130, 136, 132, 207, 203, 131 (134) | 179, 127, 132, 205, 135, 210 (157) |
    | refs String ms | 5.8, 7, 6.7, 10.9, 8.7, 12.9 (7.85) | 7.1, 8, 5.5, 11, 6.7, 9.2 (7.55) |
    | VmHWM MiB | 45.9, 46.5, 44, 47.1, 46.6, 45.9 (46.2) | 62.8, 56.5, 61.7, 58.9, 59.5, 59.6 (59.55) |

    `syntax`:

    | Metric | Base (system allocator) runs (median) | New (mimalloc) runs (median) |
    |:--|:--|:--|
    | wall 1t ms | 878, 913, 808, 957, 830, 824 (854) | 874, 759, 776, 827, 793, 747 (784.5) |
    | wall 4t ms | 437, 417, 275, 325, 317, 345 (335) | 353, 270, 283, 272, 261, 265 (271) |
    | p50 1t ms | 0.215, 0.232, 0.194, 0.222, 0.194, 0.195 (0.205) | 0.192, 0.172, 0.176, 0.186, 0.173, 0.169 (0.1745) |
    | p95 1t ms | 1.654, 1.854, 1.569, 1.948, 1.615, 1.603 (1.6345) | 1.764, 1.519, 1.576, 1.706, 1.673, 1.488 (1.6245) |
    | VmHWM MiB | 23.8, 23.9, 23.8, 23.8, 24.2, 24.1 (23.85) | 43.7, 35.6, 44.4, 47.7, 46.9, 47.2 (45.65) |

    `views`:

    | Metric | Base (system allocator) runs (median) | New (mimalloc) runs (median) |
    |:--|:--|:--|
    | stat all ms | 1.8, 2.1, 1.8, 1.9, 1.9, 1.8 (1.85) | 1.6, 1.9, 2.2, 1.8, 1.5, 1.6 (1.7) |
    | open ms | 0.2, 0.2, 0.18, 0.21, 0.2, 0.19 (0.2) | 0.11, 0.13, 0.16, 0.11, 0.1, 0.11 (0.11) |
    | request p50 us | 0.68, 0.7, 0.69, 1.08, 0.68, 0.69 (0.69) | 0.73, 0.69, 0.86, 0.68, 0.67, 0.69 (0.69) |
    | request p95 us | 2.06, 2.17, 2.11, 2.67, 1.97, 2.05 (2.085) | 2.32, 2.42, 2.93, 2.25, 2.12, 2.17 (2.285) |
    | reconcile ms | 0.01, 0.01, 0.01, 0.02, 0.01, 0.01 (0.01) | 0.01, 0.01, 0.01, 0.01, 0.01, 0.01 (0.01) |
    | rescan ms | 2.3, 2.6, 2.3, 2.8, 2.3, 2.3 (2.3) | 2.1, 2.6, 2.4, 2.1, 2, 2.2 (2.15) |

    What moves is the allocator. The syntax pass is about 8 % faster on one thread and 19 % on
    four (median wall time), with the per-file p50 15 % lower, and the diagnostics edit's p50
    7 % lower. The coordinator's own cycle, all small allocations, drops from about 5 µs to
    under 1 µs, and the view registry's open from 0.20 to 0.11 ms. Resident memory rises: the
    syntax bench's VmHWM goes from 24 to 46 MiB and the store bench's from 46 to 60 MiB, as
    IDX-19 found on a cold index. The store's timings and the registry's request path overlap
    between the arms. These are the benches' new baselines; they report and never gate
    (ADR 0031). The routing itself costs one suffix match per compile, inside the noise.
- **Accept (slice 3):**
  - [x] a document is checked by its own language's indexer, and one no indexed language reads
    is not parsed but answered with the `not-indexed` remark
    (`diagnostics::tests::should_not_parse_a_document_as_java_when_no_indexed_language_reads_its_name`,
    `fixtures/lsp/diagnostics-unindexed-language.jsonl`)
  - [x] the blocking form routes by language
    (`languages::tests::should_index_by_the_language_when_the_blocking_form_is_called`)
  - [x] every `.java` transcript, golden and diagnostics test as before
  - [x] every `jfl-composition` bench links mimalloc (187 `_mi_` symbols in each), re-measured
    against the base above
- **Reuse considered:** none needed: a table over the existing name checks, and a generic port
  over the existing adapter.
- **Accept:**
  - [x] one registry maps a name to its language, and no extension belongs to two rules
    (`languages::tests::should_classify_a_file_by_its_extension_when_a_listing_meets_it`,
    `languages::tests::should_give_each_extension_one_rule_when_the_registry_is_read`); the git
    pathspecs follow it (`jfl-adapter-git`'s `tests::should_name_every_extension_of_the_registry_when_tracked_files_are_asked_for`)
  - [x] a file reaches its language's indexer, and every registered language has one wired
    (`syntax_indexer::tests::should_route_a_file_to_its_language_when_one_indexer_is_the_set`,
    `jfl-composition`'s `languages::tests::should_wire_an_indexer_for_every_indexed_language_when_built`)
  - [x] summaries carry their language through the store and the goldens
    (`language::tests::should_round_trip_every_language_when_its_code_or_name_is_read_back`, the
    store codec's round trip at format 3 and its refusal of an unknown language
    (`codec::tests::should_refuse_an_entry_when_its_language_code_is_unknown`), the `syntax_indexer` contract suite's
    `summarises_the_golden_corpus` over the tagged goldens)
  - [x] behaviour unchanged: every other test, golden and transcript as on IDX-16's commit,
    `just javac-bindings check` clean
  - [x] `just bench-views` and `just bench-queries`, small and medium, before and after: no change past
    this VM's noise (4 vCPU, 15 GB, Linux; 2026-11-24; three interleaved before/after pairs on
    c2a2167 and this commit, the machine under a load of 4 to 6.5 from the other lane, so ranges
    across runs): small, warm-store whole view 144–158 ms before, 137–171 ms after; definition
    p50 0.96–1.03 ms before, 0.83–0.91 ms after; references, common names, p50 6.3–8.7 ms before,
    7.3–8.9 ms after. Medium, warm-store whole view 586–877 ms before, 586–976 ms after;
    definition p50 1.08–1.27 ms before, 1.06–1.24 ms after; hover p50 1.05–1.15 ms before,
    1.03–1.25 ms after; references, common names, p50 27–31 ms before, 23–34 ms after; workspace
    symbols prefix p50 9.5–12.7 ms before, 10.0–10.6 ms after. Every answer count is identical
    (definitions' exact/possible/unresolved split, 39371 and 9915 possible references). The
    request path adds one extension lookup per file read; re-measure on a quiet machine before
    M1's bench gate takes these as a baseline (**moved to IDX-19**)
- **Impact:** the `SyntaxIndexer` port (a `language()` method, the `SyntaxIndexers` set); the
  summary store's format (3); the summary goldens' format (a `language` line); no protocol or
  `--json` change. Slices 1 and 2 change no answer. Slice 3 changes what an LSP client receives
  for an open document in no indexed language: one information diagnostic, `not-indexed`, where
  it used to get Java's syntax errors (`fixtures/lsp/diagnostics-unindexed-language.jsonl`). It
  also moves the `diagnostics`, `store`, `syntax` and `views` benches' baselines to mimalloc.

#### IDX-18: Name tables per edit and parsed trees for the queries; the cold index profiled
- **Depends on:** IDX-09e, IDX-10, IDX-17. **Model:** deep. **Size:** L. **Parallel with:** LSP-03.
- **Cites:** plan §1.7, §4, §5.5; ADR 0007, ADR 0014, ADR 0031; gathered from IDX-09's "Left after
  slice 2" (the cold full index over 2.5 s), IDX-10's "Left after IDX-10" (the name tables'
  build after each publish; a cache of parsed trees) and IDX-17's last criterion (re-measure on a
  quiet machine before the bench gate takes a baseline).
- **Why:** LSP-06 makes plan §1.7 a blocking gate. Three known gaps stood against its rows on
  medium: the full syntax index after a page-cache drop (2.74 s against 2.5 s); the first query
  after each publish, which rebuilt the generation's name tables (74–82 ms on medium, about
  260–290 ms projected on large, against the `jfl def` row's 50 ms p95 and the freshness row's
  100 ms); and the definition's parse of the request's file on every definition and hover
  (about 1 ms p50 and 8 ms p95 on medium, the same file parsed again for each site).
- **Done (this card's commit):**
  - **The name tables from the previous generation's** (`QueryCache`, `resolve::Snapshot::update`).
    The snapshot of a new generation is made from the previous one when no query holds it: a merge
    of the two path-ordered file lists moves every unchanged entry (same path and key), removes
    the changed and deleted files' declarations from the names they touch, renumbers the kept
    files' hits only when a file was added or removed before them (in place otherwise), and
    merges the new files' declarations in, each name's list kept in path order. Past half the
    files changed, or half the name slots empty, it builds afresh. The table holds each name once
    with its declarations and its type declarations (the two hash maps and the copied scan table
    became one map to a slot), so an update never moves another name, and a scan's order is the
    slots' (it was a hash map's, which no answer depends on). No model change: a snapshot is a
    cache over one pinned generation, and every answer still reads only that generation; nothing
    of views or generations changed. Pinned by `resolve::tests::should_answer_as_a_fresh_build_when_a_snapshot_is_updated`
    (a property: 256 worlds of up to 24 files, edits, creations and deletions; every lookup
    equal to a fresh build's), `should_update_in_place_when_one_file_of_many_changes`,
    `should_build_afresh_when_most_files_change`,
    `should_move_a_file_s_declarations_when_it_is_renamed_with_the_same_key` (`git mv`),
    `should_update_at_half_and_build_afresh_when_one_more_file_changes` (five of ten update, six
    rebuild), `should_build_afresh_when_half_the_name_slots_are_empty`, and
    `tests/queries.rs::should_answer_as_a_fresh_cache_when_the_tables_are_made_from_the_previous_generation`
    (definitions, references and symbols across a copied, a deleted, a rewritten and a restored
    file, equal to a fresh cache's; four updates). Mutants checked by hand, each failing a test:
    no renumbering, no removal, a merge out of order, a changed file kept by path alone, the
    per-file parent table not made again, the syntax-error count not adjusted.
  - **A cache of parsed trees** (`jfl-adapter-java`'s `trees`): the indexer keeps the last
    `TREE_CACHE_FILES` (16; 64 since PREC-11) trees of at most `TREE_CACHE_BYTES` (1 MiB) of text, least recently
    asked let go first, keyed by the text itself (the port hands the indexer a text, not a key; a
    changed file is another text). A kept tree gives a fresh parse's facts, the work budget
    included: the parse's units are charged again before each walk. Definition, hover and
    references go through it. Pinned by `trees::tests` (cached facts equal to fresh ones over
    escapes and syntax errors too; one parse for equal texts; the bounds and the eviction order;
    a zero bound keeps nothing) and `scopes::tests::should_prove_nothing_when_the_parse_kept_with_a_tree_spent_the_budget`;
    the javac differential of `tests/definitions/main.rs` now runs through it.
  - **`just bench-queries`** gained the first query after an edit, on a scratch repository of the
    checkout's files under cargo's scratch directory, never the pinned corpus (ten files, each
    rewritten and put back; updates and fresh builds counted apart), definitions repeated in one
    file (twenty files, ten sites each, two passes), the process's RSS, and `--memory` (what the
    name tables and a full tree cache add). The scratch repository costs 3.3–7.0 s to make and
    3.5–3.9 s to settle on medium, outside the timed rows.
- **Profiled, not closed: the cold full index** (carried by IDX-19, which has the profile). On
  this VM under its neighbours the cold whole view measured 2.8–3.1 s before and after alike (the
  indexing path is unchanged), so 2.74 s against 2.5 s cannot be told apart here.
- **Measured** (`doc/bench/README.md`, "The speed gaps before M1's bench gate", 2026-11-25, the
  4 vCPU VM, load 1.4 to 2.2; before = 47f1fce's library with the same bench, alternated,
  medians of three, p50 / p95 on medium): the first query after an edit, definition alone,
  104 / 137 ms before and 2.7 / 7.0 ms after (small 13.9 / 27.7 and 1.3 / 6.8), every one of
  them an update; with its request (the reconcile and publish) 110 / 160 and 5.5 / 48 ms; hover
  at a site just asked 1.49 / 10.9 and 0.43 / 2.4 ms; one file's sites asked again 0.55 / 3.2
  and 0.21 / 1.5 ms; random definitions 1.52 / 11.5 and 1.39 / 9.0 ms; references and symbols
  within noise (an earlier loaded series had symbols prefix 10.9 → 13.4 ms p95, this one
  13.9 → 12.5); every definition tally unchanged. Memory: the name tables 20.2 MiB on medium
  (20.5 before); a full tree cache of medium's largest files about 14 MiB, linear in the 1 MiB
  text bound in the worst case.
- **Left:**
  - **the cold full index on medium: IDX-19** (orchestrator, 2026-11-25), which blocks LSP-06;
  - the name tables' memory (about 20 MiB on medium, unchanged by this card; about 75 MiB
    projected on large against the 250 MB syntax tier): the map's boxed keys duplicate the scan
    table's text;
  - concurrent first queries on a new generation (an editor's hover, highlight and code lens
    after one edit) each miss while one updates, and build afresh; every answer is correct and
    it is no worse than before, but a single flight per view would keep the update's cost under
    concurrency;
  - the end-to-end rows through `jfl lsp` (`just bench jfl-lsp`) were not re-run; LSP-06 takes
    them on its runner.
- **Accept:**
  - [x] the first query after a publish makes the new generation's tables from the previous ones, touching only the changed files, with answers equal to a fresh build's (the tests above)
  - [x] a bounded cache of parsed trees serves repeated sites of one file with the facts of a fresh parse (the tests above), its memory measured and bounded
  - [x] the cold full index profiled, with the breakdown; closing it is IDX-19's
  - [x] behaviour unchanged: every other test, golden and transcript as on IDX-17's commit; `just javac-bindings check` clean
  - [x] measured before and after, small and medium, median of three, machine, date and load named (`doc/bench/README.md`)
- **Impact:** none on the protocol, `--json` or LSP; `JavaIndexer::new` keeps the trees
  (`JavaIndexer::with_trees` sets the bounds); `QueryCache::updates`; memory: at most 16 trees of
  1 MiB of text more in the daemon.

#### IDX-19: Cold index to plan §1.7
- **Depends on:** IDX-18. **Model:** deep. **Size:** M. **Parallel with:** LSP-03. **Blocks:**
  LSP-06's bench gate (orchestrator, 2026-11-25).
- **Cites:** plan §1.7, §4, §7.1; ADR 0007, ADR 0031; IDX-09's slice 3 and IDX-18's profile.
- **Why:** the full syntax index of medium after a page-cache drop measured 2,742 ms against
  plan §1.7's 2.5 s (IDX-09, slice 3, a quiet VM), 2,207 ms with a warm page cache. The parse
  and summary alone take 1.92 s on four threads; about 0.5 s goes to the cold reads.
- **The profile so far** (IDX-18, `doc/bench/README.md`, medium, per cold open, load 3.6 to 4.7):
  8.7 s of user and 3.2 s of system CPU across the pool, against 6.4–6.7 s of user time for the
  parse and summary alone on one thread; about 63k voluntary and 30k involuntary context
  switches (near seven a file); about 103 MiB read from the disk. Thin LTO with one codegen unit
  gave nothing (the parse is tree-sitter's C). A pool of 6 or 8 threads gave 2.60–2.82 s, within
  noise (IDX-09).
- **Candidates, each measured before it is kept:**
  - **fewer pool hand-offs per file:** the stat, the read and the parse are three round trips
    (66 µs each on this VM) and the hash runs on the polling thread; a combined stat and read on
    the fs port (`SourceTree`) is a port change, with its contract suite and fake;
  - **read ahead of the parse:** start the reads of the next files while the pool parses, within
    `ServiceConfig::read_budget`;
  - **the listing's stat reused for a deferred file in `settle`** (about 50 ms): it changes which
    stat proves a read fresh, so views.qnt and its driver first (ADR 0007);
  - then the extraction's own share (about a third of the instructions, IDX-07's callgrind
    table): the cursor walk, declarations, reference sites, interning.
- **Measure** on a quiet machine or EVAL-05's runner: the sandbox VM under a neighbour cannot
  tell 2.74 s from 2.5 s (IDX-18 measured 2.8–3.1 s before and after an unchanged path). Median
  of three cold opens (`just bench-views medium cold`), warm and first answer beside; large
  projected.
- **Reuse considered:** the kernel's own read-ahead (`posix_fadvise`, through `rustix`, already a
  dependency) rather than reader threads of our own; `ignore`'s parallel walker, which the listing
  already uses, for the watch's directory walk; mimalloc (MIT, Microsoft's, maintained, vendored C
  built with `cc`) against jemalloc (measured the same through `LD_PRELOAD`; `tikv-jemallocator`
  carries BSD-2-Clause C from an upstream archived in 2025) and glibc's `malloc` with tunables (set
  only by the environment).
- **Done** (2026-11-25; `doc/bench/README.md`, "The cold full index (IDX-19)", has the profile and
  every measurement):
  - **the profile:** per cold open of medium, 370 ms to the first answer (0.1 s user, 0.23 s
    system, waits on the disk: the watch's one-thread walk of 2,800 directories, then the
    listing's `lstat`s) and a 2.45 s settle (7.3–7.9 s user, 0.8–1.0 s system, 36k voluntary and
    20k involuntary switches, 71 MiB read); IDX-18's 3.2 s of system CPU was mostly the
    write-back after the publish, outside the row. The CPUs idled while a pool thread waited on a
    cold read; `malloc` and `free` were about 6 % of the instructions (callgrind, glibc).
  - **kept, each measured alone against the one before it:** a prefetch of each settle slice's
    files and the next slice's (`SourceTree::prefetch`, a hint: `posix_fadvise(WILLNEED)` in
    `jfl-adapter-fs`, nothing in the fake; −150 to −220 ms); mimalloc as the global allocator in
    `jfl-composition`, `override` and `no_thp`, on Linux only (−90 to −240 ms; the settle's user
    CPU 7.3 → 6.4 s; about 25 MiB more RSS after one cold open of medium, less over a longer run);
    the watch's directory walk on `ignore`'s parallel walker, with `FsConfig::walk_threads` as the
    listing (−110 to −120 ms, the first answer about 370 → 255 ms).
  - **mimalloc is Linux-only** (review, 2026-11-25): every measurement was made on Linux, and on
    macOS `override` would replace the default malloc zone with nothing testing it before landing
    (`macos.yml` runs nightly). macOS keeps its system allocator; it can opt in after a `macos.yml`
    run on a branch that enables it.
  - **the prefetch and `read_budget`:** the budget bounds the bytes the process holds between a
    read and the end of its parse; a prefetch holds none. It asks the kernel to fill the page cache
    (reclaimable, outside the process's RSS), and nothing consumes its result, so the budget does
    not govern it. It is bounded on our side: at most two slices of files (1,024 in the daemon) a
    settle step, and each over at most the read limit (`MAX_SOURCE_BYTES` + 4, the length passed
    to `posix_fadvise`), never the whole of a larger file.
  - **measured and not kept:** one hand-off for the stat and the read (a `stat_then_read` port
    call, with the read budget held from before the stat: 10 % fewer switches, no change in time,
    so the port keeps its two calls); 32 files in flight; slices of 4,096; mimalloc's transparent
    huge pages (50–70 MiB more for no speed). Not taken: the listing's stat reused in `settle`
    (model first): the hand-off it would save measured nothing above.
  - **result:** medium after a page-cache drop, four pool threads, median of nine alternated
    opens: **2,800 ms before, 2,289 ms after** (2,192–2,413); the first answer 372 → 273 ms;
    small 525 → 440 ms; warm store's whole view 713–790 → 519–573 ms; rescan 116 → 90 ms. The VM
    was as quiet as this sandbox gets (the other lanes idle; load 1.7–2.5, the bench's own, and
    0.1–0.2 s of steal an open); EVAL-05's runner confirms.
  - **no model change:** the prefetch reads nothing the service uses and proves nothing fresh;
    every watch is still added before `watch` returns, so watch-then-list holds.
- **Large, projected (not measured):** the elasticsearch corpus is not fetched in this sandbox.
  By E1's medium-to-large ratio (1.42 → 8.7 s cold, 6.1×, about the bytes' 6.2×) medium's
  2,289 ms projects to about 14 s against the large row's 13 s; by files (3.6×) to about 8.4 s.
  The parse scales with bytes, so the large row is open and likely over: EVAL-05 and LSP-06 measure
  it.
- **Measured since on the bench runner** (LSP-06, run 51006859317): medium 2,289 ms, within; large
  13,446 ms, over, its page cache mostly warm; from a cold one 13,896 ms (run 51015828328). IDX-33 has it.
- **Left:** the large row (above); the extraction's share (the cursor walk, declarations and reference sites, a third of
  the instructions); the watch's inotify registrations, one round trip to `notify`'s thread each
  (about 100 ms on medium); the `jfl lsp` end-to-end rows, LSP-06's.
- **Accept:**
  - [x] the full syntax index of medium after a page-cache drop within plan §1.7's 2.5 s on four cores, median of three on a quiet machine or EVAL-05's runner (`doc/bench/README.md`): 2,289 ms, median of nine on this VM with the other lanes idle; EVAL-05's runner to confirm
  - [x] every change measured alone, before and after; none that does not pay is kept
  - [x] a change to which stat proves a read fresh goes through views.qnt first (ADR 0007): none was made
  - [x] behaviour unchanged: every test, golden and transcript
- **Impact:** speed; a new product dependency (`mimalloc`, the process's allocator on Linux, plan §16.2)
  and about 25 MiB more RSS after a cold open of medium; `SourceTree::prefetch` added to the
  port with a no-op default (the contract's `prefetch_is_only_a_hint`).

#### IDX-33: The cold index of the large tier within plan §1.7, with headroom
- **Depends on:** IDX-19. **Model:** deep. **Size:** M. **Parallel with:** any that leaves the syntax
  adapter and `ViewService::settle` alone.
- **Cites:** plan §1.7, §4, §5.5; ver §10; ADR 0007, ADR 0031; IDX-19's profile.
- **Why:** on the bench runner the full index of large took 13,377, 13,446 and 13,742 ms against 13 s, with
  most of its sources still in the page cache (run 51006859317, `doc/bench/README.md`, "M1's rows"); in the sandbox
  11,847 ms, one of three over. Medium is within 2.5 s by 8 % on the runner (13 % in the sandbox),
  less than the 10 % a single change may cost under `bench-gate`, which does not judge this row at all.
- **Profile first, on large.** What is known from that run: 0.55 to 0.73 s to the first answer, then a settle of
  about 48 s of CPU in 12.8 s, 94 % of four CPUs. So it is the CPU's work and not waiting: reads,
  hand-offs and slices have at most the other 6 % to give. IDX-19's callgrind over medium files gave the
  parse 67 % of the instructions, the cursor walk 12 %, `malloc` 6 %, declarations 4 %, reference sites 3 %;
  whether large has the same shape is the first question (its CPU per file is 1.8 times medium's).
- **Candidates, each measured alone before it is kept:** the C flags tree-sitter and the grammar are built
  with, and profile-guided optimisation of them; fewer node visits in the cursor walk (subtrees that hold no
  declaration or reference); the outliers of the slowest slices (0.42 s against a median of 0.17).
- **The budget is not this card's to change.** If the profile shows no way under it, say so with the numbers: the
  owner decides. Whether this row holds up M1 is the owner's too, as IDX-29's is.
- **Reuse considered:** at intake: tree-sitter's own releases since the pin, before any change of ours to a parse.
  None (2026-12-22): 0.27.3 and the grammar's 0.5.25 are the newest.
- **Before** (run 51015828328, a cold cache at last): large 13,625, 13,896 and 13,937 ms; medium 2,305, 2,244
  and 2,277 ms. The disk costs large about 0.45 s. 10 % under the budget is 11.7 s, about 16 % less than today.
- **Done** (2026-12-22; `doc/bench/README.md`, "The cold index of the large tier (IDX-33)", has the profile and each
  measurement): large has medium's shape; tree-sitter's parse is 70 % of the instructions and its lexer 30 %. Five
  changes of the extraction take **7.2 % off large's instructions and 6.6 % off medium's**, with every summary
  and diagnostic of the three corpora unchanged. That projects to about 13.0 s on the runner: at the
  budget. The 10 % under was this card's own proposal, not plan §1.7's, and **no safe change of our code reaches it**: what
  is left to us is spread thin (nothing but the walk's steps over 3 %), and no compiler flag helped.
- **Measured and not taken** (projections for large on the runner from instructions, over what is done):
  1. profile-guided optimisation of the two C libraries in the release build: about 12 s. The release and the bench
     would build the C twice with a training run between, tied to one compiler, and `cargo install` would not have it;
  2. an ASCII exit in the grammar's generated lexer (`set_contains`, 6 lines of a header): about 12.3 s;
  3. both: about 11.4 s.
- **Decided** (the orchestrator, 2026-12-22, on an advisor's recommendation, as the owner asked): **nothing changes in how tree-sitter or the grammar
  is built before M1.** The row is judged on the reference machine, which has no run yet. The lexer's fix goes upstream:
  tree-sitter's issue 6139 is open on the same cost, the patch and the numbers are prepared, and sending them is the owner's, in
  their own words (the project takes no text or pull request from an agent). Profile-guided optimisation is timed at
  REL-06. If the row is still over on the reference machine, the fallback is a fork of the grammar with that fix alone, pinned by
  its full SHA, with a committed differential test against the released grammar and a trigger for its removal: the
  first release that has the fix.
- **Moved to IDX-40, then IDX-45:** large's first answer takes 0.85 to 1.11 s, on a little over one CPU, before the settle begins.
- **On the runner** (2026-12-22, three cold opens a run, whole view in ms; first answers and the runs before in `doc/bench/README.md`). By processor, never mixed:
  - **Xeon 6975P-C:** large 12,923, 12,940, 12,997 (69c0ab9), 13,071, 12,933, 12,994 (7662c13), 12,906, 12,926, 12,921 and 12,658, 12,775, 12,759
    (3681912); medium 2,039 to 2,197. Before this card 13,896 at the median, so −7 %, as projected.
  - **Xeon 6973P-C:** large 13,155, 13,364, 13,723, over; medium 2,157, 2,157, 2,235 (7662c13).
  - **EPYC 9V45:** large 12,575, 13,004, 12,952; medium 1,827, 1,994, 2,009 (69c0ab9).
  - **EPYC 9V74:** large 16,435, 16,674, 16,017 and medium 3,584, 2,642, 2,869, both over (7662c13).
  - **EPYC 7763:** five runs (three on 69c0ab9, two on 3681912): large 20,073 to 21,059 and medium 3,181 to 3,459, both over.
- **Remains:** (owner) the reference machine's run, which alone decides the rows, and sending the fix upstream.
- **Accept:**
  - [x] the profile of a cold large open by part, in `doc/bench/README.md`, before any change
  - [ ] `just bench-views large cold` and `medium cold` on the bench runner (`job` `cold-index`), the cache cold (the settle's "MiB read"): medium's three opens within its budget and large's recorded beside its own: run and recorded; medium is over on the EPYC 7763 and 9V74, so not met
  - [ ] (owner) both rows within budget on the reference machine
  - [x] every change measured alone, before and after; none that does not pay is kept (done); `bench-gate` green (at the push: run 51060224772)
  - [x] behaviour unchanged: every test, golden and transcript
- **Impact:** speed.

#### IDX-40: Index while the first answer is still being made
- **Depends on:** IDX-33, LSP-10. **Model:** deep. **Size:** M. **Parallel with:** any that leaves `ViewService`'s open and
  settle and the fs adapter's walks alone.
- **Cites:** plan §1.7, §4, §7.1; ADR 0007, ADR 0031; IDX-33's rows and profile.
- **Why:** on the bench runner large's first answer takes 0.85 to 1.11 s on a little over one CPU (the watch's walk, the
  listing, `git`), and only then does the settle start and fill all four (run 51015828328). Those
  seconds are in the cold row, which is at its 13 s budget after IDX-33. An advisor's estimate, not measured: 0.5 to
  0.7 s off large.
- **What:** start the settle's work (reads, parses and summaries of files already listed) while the listing and the first answer
  still run. The first question is where the first answer's time goes on large, part by part. What a file was read
  against must stay what proves it fresh: the watch before the listing, the stat before the read.
- **Model first** (ADR 0007) if it changes when a generation is published or which stat proves a read fresh: `views.qnt`, its
  scenarios and the driver before the Rust code. A summary made early and published by the settle as today may need none; say which.
- **Closed: measured, not taken** (2026-12-22, the orchestrator's decision on the numbers; it blocks nothing). Only the profile and
  prototypes were made; no code of it is kept.
  - **Why:** early indexing took about 0.12 s off large's first answer in a prototype, under the 0.3 s this card was to stop
    at, and 0.004 s off medium's. What it would save the whole view was worked out, not seen: the first 1,000 files hold 6.3 of 334 MB,
    about 0.23 s over the runner's four CPUs. The whole view's time showed no change either way (spread tens of percent).
  - **The first answer's largest part was the watch:** a call to `notify`'s thread for each directory, 0.4 to 0.5 s of 0.7 to 0.9 s on
    large. Registered in batches, large's first answer went from 1,332 to 870 ms in the same prototype, and early indexing on top
    made it slower (1,036 ms): it takes the CPUs the first answer needs. IDX-45 has the batches.
  - The tables are in `doc/bench/README.md`, "The first answer of a cold open (IDX-40)".
- **Reuse considered:** at intake: the pool, `SourceTree::prefetch` and the settle's own slices, before any new queue.
- **Accept:**
  - [x] where large's first answer spends its time, by part, in `doc/bench/README.md`, before any change
  - [ ] (not taken) the summaries, diagnostics and final generation are the same as without it (test, and over the corpora)
  - [ ] (not taken) the first answer is not slower, on medium and large, alternated before and after
  - [ ] (not taken) large's and medium's cold rows on the bench runner (`job` `cold-index`), before and after
  - [ ] (not taken) behaviour unchanged: every test, golden and transcript; `complete=true` still never wrong while files are read early
- **Impact:** speed.

#### IDX-45: Register a view's inotify watches in batches
- **Depends on:** IDX-40 (the profile), IDX-42. **Model:** deep. **Size:** S. **Parallel with:** any that leaves the fs adapter's
  watch alone.
- **Cites:** plan §1.7, §4.3; ADR 0007, ADR 0014, ADR 0037; IDX-40's profile; IDX-09's obligations 1 to 3 (`doc/formal-models.md`).
- **Why:** a view opens with one inotify watch per directory (15,221 on large), each a call answered by `notify`'s
  thread: the largest part of the first answer. Agents open many worktrees.
- **What:** `Watcher::update_paths` with 256 directories a call (`crates/jfl-adapter-fs/src/watch.rs`, `register`). `complete=true` rests on
  every directory a listing admits being watched or named as not, so what counts as watched stays exact when a
  batch fails.
- **As built (2026-12-22):**
  - **A failed batch says nothing.** Whatever its error names, each of its directories is registered again by itself and only
    that answer counts. Registering one twice changes nothing. So the watch limit, a directory gone, unreadable or replaced
    between the walk and its registration, and an error that names no directory are all one path, and it is the one from before.
  - **The order holds**, read from `notify` 9.0.0's source and written at `register`: the reply comes after the last registration;
    parents are registered first; events that came meanwhile are handed on in the kernel's order before any later one.
  - **256 a call:** 16 and more all take about the same time, and the longest call grows with the size (13 ms at 256, 24 ms at
    1,024, 204 ms for the whole tree at once), during which that thread hands on no event.
  - **No transition of `views.qnt` changes** (`doc/formal-models.md`, obligation 1).
  - **macOS:** nothing changes. One recursive stream covers a view's root; `register` never runs. Naming directories
    there would take a root of the process's budget (21 at the usual limit) for each.
- **Measured and not taken:** directories made later. A deep `mkdir -p` is one start and so is batched already; hundreds side by side are one
  call each, as before. Watching those starts together first and walking below them after was no more than 10 % faster (3,000
  directories: 101 ms for 110), within the spread, for a second path through `settle`.
- **Not tried:** `git ls-files` (70 to 95 ms on large) while the watch is being set up. It reads Git's index before the watch is up, so
  `views.qnt` must first show that a change of the index between that read and the watch is still noticed (the model
  opens a view watched and scanned in one step).
- **After its review:** the contract suite, with a deaf watch, no longer waits 20 s for each case, so the test runner reports the cases instead of
  killing the test; what one take costs under nonstop churn is IDX-47.
- **Reuse considered:** `notify`'s own batch call; no new dependency.
- **Accept:**
  - [x] exactly what the backend watches counts as covered when a batch fails part-way, also when the error names nothing
    (`crates/jfl-adapter-fs/tests/watch.rs`, `batches::`), and eight planted defects are each caught
  - [x] the watch contract suite, the mount tests and both long runs of the change fuzzer: nothing wrong
  - [x] the first answer on large and medium, one worktree and several, alternated with main (`doc/bench/README.md`)
  - [x] large's and medium's cold rows on the bench runner (`job` `cold-index`), before and after (`doc/bench/README.md`). First answer, medians: large
    on the Xeon 6975P-C 995 → 739 and 727 ms (parent 51170255992; 51180839447, 51182956591), on the EPYC 7763 about 1,790 → 1,427 and 1,506 (before on
    69c0ab9, eleven commits earlier; 51181418175, 51182192552). **Medium's gain is not clear from a cold cache:** 201 and 197 ms against 271 on the
    parent but 199 on 69c0ab9. The review shows it on a warm one: 189 → 122 ms, faster in 40 of 40 rounds. The whole view does not move
- **Impact:** speed: large's first answer.

#### IDX-20: A watched filesystem unmounted, or the FSEvents root changed, is a lost watch
- **Depends on:** DEP-07 (`notify` 9 delivers both signals), IDX-09 (the views driver and its
  lost-watch path). **Model:** standard. **Size:** S. **Parallel with:** IDX-21.
- **Cites:** plan §4.3; IDX-09's obligation 3; `doc/formal-models.md` (the views model's item 4:
  `IN_UNMOUNT` and `RootChanged` are lost watches); ADR 0007.
- **Why:** a filesystem mounted inside a worktree and then unmounted drops every inotify watch on
  it, but `watch.rs`'s handler only hints `Changed(mnt)`: the view stays watched and certain, a
  later edit under `mnt/` raises no event, and an answer can be `complete=true` and wrong. Not a
  regression (`notify` 8 dropped `IN_UNMOUNT` entirely), and now closable. On macOS the root
  moved or deleted (info `"root changed"`) is today a `Rescan(Unnamed)`, an overflow for every
  view: safe, but the tree at the root's path is no longer the one watched (the stream, made
  with `kFSEventStreamCreateFlagWatchRoot`, stays on the path), so mapping it to a lost watch is
  the conservative reading.
- In `Handler::handle_event` (`crates/jfl-adapter-fs/src/watch.rs`), an event whose
  `info()` is `"unmount"` (Linux, `Remove(Other)`) or `"root changed"` (macOS) pushes
  `RescanReason::WatcherError(..)` (a kind that `degrades_the_watch`) instead of a path hint, so
  the view service degrades the view, records `watch_lost`, re-watches and rescans, and the view
  is certain again only after a full scan that started with the new watch up (the model's item 4).
  Match the info strings `notify` 9.0 sets (`inotify.rs` `unmount_event`, `fsevent.rs`'s
  `ROOT_CHANGED`) as named constants, each with its source line.
- **Views model:** none to change: it already has both as lost watches, and the driver's
  `watch_lost` stimulus covers them; say so in the commit (ADR 0007).
- **Reuse considered:** `notify` 9's own signals (the event `info` it sets) rather than a
  `statfs` or `/proc/self/mountinfo` probe of our own; the view service's existing lost-watch path
  (`watch_lost`, re-watch, rescan) rather than a new one.
- **Accept:**
  - [x] `watch::tests::should_hint_the_directory_when_its_filesystem_is_unmounted` flipped: the
    unmount is a `Rescan` whose reasons `degrade_the_watch()`, and adds no pending directory
    (renamed for its outcome: `watch::tests::should_lose_the_watch_when_a_watched_filesystem_is_unmounted`;
    the info strings are `UNMOUNT_INFO` and `ROOT_CHANGED_INFO`, each citing `notify` 9.0.0's
    source line; `should_hint_the_directory_when_a_removal_carries_another_info` keeps FSEvents'
    `"mount"` a path hint, since the root's stream stays up)
  - [x] `should_report_a_rescan_when_the_root_is_moved_or_deleted` flipped the same way for
    `"root changed"` (`watch::tests::should_lose_the_watch_when_the_root_is_moved_or_deleted`: the
    move and the deletion fold into one lost watch, no pending directory)
  - [x] a view-service component test: a watched view whose watch reports the loss answers
    `complete=false` until the re-watch and its rescan publish, then `complete=true`
    (`crates/jfl-application/tests/view_service.rs::should_answer_incomplete_until_the_rewatch_and_its_rescan_publish_when_the_watch_is_lost`:
    the loss reported as `WatcherError(Other)` through the fake's new `lose_watches`, the first
    re-watch refused, so the request in between answers `NotWatched`; the next re-watches, its
    rescan publishes a file created after the loss, and the view is watched and certain)
  - [x] the conformance replay green, unchanged (`just check`; no model, scenario or driver
    change: `formal/views.qnt` already has both signals as lost watches, item 4, and the driver's
    `watchLost` stimulus is the path they now take)
  - [x] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects:
    `just bench-fs small` (the walk and a watch's start, the adapter's only bench): watch start
    median 32.35 ms (801 watched directories), list with stat 13.2 ms (1 thread) and 7.0 ms (4);
    the change adds one `info` comparison per event and touches no request path, so no metric
    moves
- **Impact:** behaviour (a lost watch where a hint was); none on the protocol.

#### IDX-22: A filesystem mounted inside a watched view is seen on Linux
- **Depends on:** IDX-20 (the lost-watch mapping). **Blocks:** M1 (LSP-06): M1 does not ship a
  known `complete=true` hole (orchestrator, 2026-12-21). **Model:** deep. **Size:** M.
  **Parallel with:** IDX-21.
- **Cites:** plan §4.3; IDX-09's obligation 3; `doc/formal-models.md` (the views model's item 4);
  ADR 0007, ADR 0014.
- **Why:** inotify has no mount event, and a watch on a mount-point directory stays on the
  inode hidden beneath the new mount (`crates/jfl-adapter-fs/src/walk.rs`, `watched_dirs`, and
  `watch.rs`'s module docs on what is and is not reported). A filesystem mounted inside a watched
  view after its last listing raises nothing: the rescan that would record
  `UnlistedReason::OtherFilesystem` never runs, the view stays certain, the root's cookie still
  returns, and edits inside the mount raise no event. An answer can be `complete=true` over files
  the index does not hold. Found in IDX-20's review; older than IDX-20, which makes it slightly
  easier to reach (unmount, a lost watch, re-watch, certain, remount). macOS is not affected:
  FSEvents' `"mount"` hint rescans.
- **Model first (ADR 0007):** add a mount-table change to item 4 of the views model in
  `doc/formal-models.md` (as a rescan or a lost watch, decided here with the reason), then to
  `formal/views.qnt`, its scenarios and the conformance driver, before the Rust code.
- The fix the review suggests: watch `/proc/self/mountinfo`, which wakes `poll`/`epoll` with
  `POLLPRI`/`EPOLLPRI` when the process's mount table changes, and treat a change under a view's
  root as a rescan or a lost watch of that view. Weigh where the descriptor lives (the fs adapter,
  next to the inotify instance, through `notify`'s thread or a poll of our own) against fnd §2.4's
  grants (no new thread without one), and that a mount namespace change outside any view costs
  nothing but a read of the table.
- **Reuse considered:** `notify` has no mount-table watch; `/proc/self/mountinfo`'s documented
  `POLLPRI` signal (proc(5)) and rustix's `event::poll` (the fs adapter already depends on rustix; its `event` feature is
  new there, already used by `jfl-adapter-ipc` and `jfl-process`) rather than a
  crate of its own or a periodic `statfs` probe (a probe has no sync point, so it cannot certify a
  view); the view service's existing rescan and lost-watch paths rather than a new one.
- **Accept:**
  - [x] the views model, its scenarios and the driver carry the mount-table change first; the
    conformance replay green, with a negative control that misses the remount. Decided: a
    mount-table change is a **lost watch**, not a rescan (`doc/formal-models.md`, item 4: the
    watches beneath a new mount stay on the directories it hides, so one rescan would miss every
    later edit in it). `formal/views.qnt`: `watcher.mountChanged`, `mountChange` (a silent new
    version), `mountNoticed` (a lost watch), `deliver` waits for the notice; the scenario
    `remountInsideAView` (12 steps, trace `views-remount-inside-a-view`) and five tests
    (`deliveryWaitsForTheMountNoticeTest` a `.fail()`); the model's control
    `deliverIgnoringMounts` (`missedRemountViolatesCompleteIsHonestTest`, found by the
    simulation at each seed 0x1 to 0x5); the driver's fifth control, `MountsOnlyAtOpen`,
    diverges at step 9 (`crates/jfl-conformance/tests/replay.rs::should_diverge_at_the_mount_notice_when_the_views_control_misses_the_remount`).
  - [x] a real-adapter test of a tmpfs mounted inside a watched view after its listing (mounting
    needs root, which the sandbox has and CI does not: decide how CI runs it, never a
    skipped-but-green check): the next answer is incomplete
    (`ModulePartlyIndexed` for the other filesystem), never `complete=true`:
    `crates/jfl-composition/tests/mounts.rs::should_answer_incomplete_naming_the_other_filesystem_when_a_tmpfs_is_mounted_inside_the_view_after_its_listing`,
    with the watch's own order (`should_hand_out_a_lost_watch_before_a_later_write_when_a_tmpfs_is_mounted_under_the_root`,
    `should_hand_out_the_lost_watch_once_when_next_is_dropped_during_its_mount_read` for a
    `next` dropped during its read on a gated pool,
    `..._when_an_ancestor_of_the_root_is_mounted_over`, `..._when_a_mount_under_the_root_is_unmounted`;
    a mount beside the root keeps the watch). With the table's signal disabled, the four that
    rest on it fail (the unmount one passes: `IN_UNMOUNT` reports it too). **How CI runs it
    (decided 2026-12-21, on the advisor's recommendation through the orchestrator):** in a user
    and mount namespace, not as root: `just mount-tests` lints the target and runs it under
    `unshare --user --map-root-user --mount`, and `ci.yml`'s `mounts` job, inside `required`,
    runs that recipe after `sudo sysctl -w kernel.apparmor_restrict_unprivileged_userns=0`
    (Ubuntu 24.04's AppArmor refuses an unprivileged user namespace otherwise), a setup line
    `ARCH-ci-lockstep` allows in that job only
    (`tools/jfl-architecture/tests/ci_lockstep.rs::should_fail_lockstep_when_the_user_namespace_sysctl_runs_outside_the_mounts_job`).
    Why: the tests need `CAP_SYS_ADMIN` only over their own mounts, which a namespace gives
    without root on the runner or a laptop, and the mounts die with it. Evidence: `just
    mount-tests` green (7/7) as root, and the test binary green unprivileged
    (`setpriv --reuid=65534 --regid=65534 --clear-groups unshare -Urm <binary>`); the first CI
    run of the `mounts` job confirms the runner.
  - [x] the unmount, re-watch, remount sequence answers incomplete after the remount:
    `should_answer_incomplete_after_the_remount_when_a_mount_is_unmounted_rewatched_and_mounted_again`,
    in the same target and job.
  - [x] runs on the bench corpus (small at least) and reports the metrics it affects (the watch's
    start, `just bench-fs small`): junit-framework, 1813 files, 801 watched directories, 4 CPUs
    with the other lane building (load 3.5 to 5): `watch_start` median 37.2 and 37.4 ms against
    20.3 and 36.5 ms for `origin/main` in alternating runs (5 samples each: no difference above
    the noise; IDX-20 had 32.35 ms); the listing, which IDX-22 does not touch, 10.3 ms with stat
    on 1 thread, 7.7 ms on 4. Not measured: the poll per hint (one zero-timeout `poll(2)`) and
    the read and parse of a container host's table, which runs only on the kernel's signal: on
    the blocking pool from `next`, but inline from `try_next`, which the daemon's view service
    called on its runtime thread (as it did `settle`), bounded at 16 MiB: **IDX-28** (done: both
    on the pool). Apalache's half of `formal-verify views` grew from 1565 s to 2279 s,
    within `formal.yml`'s 60 minutes at the runner's measured 0.60 to 1.02 of local time
    (`doc/formal-models.md`, views, Budget).
- **Impact:** behaviour (a mount inside a view seen where it was not); possibly authority (a
  descriptor polled by the fs adapter); none on the protocol.

#### IDX-21: Raise the daemon's soft `RLIMIT_NOFILE` on macOS
- **Depends on:** DEP-07 (the FSEvents root budget), IDX-12 (the daemon's start). **Blocks:**
  M1 (LSP-06). **Model:** standard. **Size:** S. **Parallel with:** IDX-20.
- **Cites:** plan §5.9 (the known limit), §6.5; fnd §2.4, §5; ADR 0006 (targets).
- **Why:** `notify` 9 gives a process `floor(soft RLIMIT_NOFILE / 12)` FSEvents roots, 21 at
  macOS's default soft limit of 256. One daemon per user serves every repository's worktrees, so
  the 21 are shared across repositories, and the daemon's own descriptors (stores, sockets) come
  out of the same 256. A view past the budget opens unwatched (`NotWatched`, honest but never
  complete); agent fan-out can pass it.
- At daemon start (`crates/jfl-composition/src/daemon/mod.rs`, `serve`, before `run::run`), a
  `#[cfg(target_os = "macos")]` item reads `rustix::process::getrlimit(Resource::Nofile)` and sets
  the soft limit to `min(hard, OPEN_MAX = 10240, kern.maxfilesperproc)` (macOS refuses values above
  `OPEN_MAX` when hard is unlimited): about 853 roots. `kern.maxfilesperproc` has no safe binding
  (rustix has no `sysctl`; `sysctlbyname` through `libc` is `unsafe`), and XNU answers `EINVAL`
  above it, so an `EINVAL` halves the value and tries again while it still raises the limit
  (IDX-21's commit). A refusal is logged with a fixed
  `snake_case` `tracing` event (for example `nofile_limit_not_raised`, the errno and the limits in
  fields) and the daemon goes on at the old limit, never fails to start. `jfl-composition` already
  has rustix's `process` feature.
- **Children:** decide whether `jfl-process` restores the inherited soft limit for its children
  (git, javac, Gradle) or lets them inherit the raised one, and pin the choice with a test; the
  JVMs may rely on their own `-XX:+MaxFDLimit`.
- **Authority:** add the line to plan §6.5's table and fnd §2.4 (process resource limits:
  `jfl-composition`'s daemon start only), and the clippy list or architecture-test row that keeps
  `setrlimit` there.
- **Reuse considered:** `rustix::process::{getrlimit, setrlimit}` (already a dependency) rather
  than `libc` or the `rlimit` crate; `notify`'s own budget rather than a cap of our own; asking
  the user to raise `ulimit -n` (rejected: one daemon serves every client, and the launcher's
  environment is not the user's shell).
- **Done** (2026-12-21, this card's commit):
  - `jfl-composition`'s `daemon/limits.rs`: `raise_open_files`, a `#[cfg(target_os = "macos")]`
    item over getrlimit and setrlimit (its `#[cfg(not(target_os = "macos"))]` twin keeps the
    limit), and the pure decision `raise` (`#[cfg(any(target_os = "macos", test))]`) over given
    limits and a setter; `raise_at_start` writes a refusal to the daemon's log (its stderr) as
    `WARN nofile_limit_not_raised errno=… soft=… hard=… tried=…`, itself from the library
    (no tracing subscriber is installed yet; unlike `run::Warning`, which `run` returns for its
    caller to write). `daemon::serve` and the test daemon call it first.
    Type-checked and linted for `aarch64-apple-darwin` (clippy `--all-targets`, the C of the
    build scripts stubbed: no macOS SDK in the sandbox).
  - **Children inherit the raised limit** (decided here): `jfl-process` neither restores nor
    changes it. A restore needs code between `fork` and `exec` (`pre_exec`, `unsafe`, forbidden)
    or a `prlimit(2)` after the start (Linux only, racing the child's opens), and `posix_spawn`
    has no resource-limit attribute; git and `javac` use few descriptors and `poll` rather than
    `select`, and the JVMs raise their own (`-XX:+MaxFDLimit`, on by default on macOS).
  - **Authority:** a new grant, `rlimit` (rustix's `setrlimit`, the process's own limits),
    `jfl-composition`'s daemon start (`daemon/limits.rs`) and the crate's tests that set their own
    process's limit, by review; rustix's `prlimit` (another process's limits) is in no grant,
    denied everywhere: root `clippy.toml`'s sections, the
    generated lists, `architecture.toml`'s `[grants]`, `jfl-architecture`'s `GRANTS`, the
    generator (`scripts/clippy-lists.sh`, its gate pin moved), plan §6.5's row, fnd §2.4.
  - No model change (ADR 0007): the raise happens before `run::run`, so no state of
    `daemon.qnt` (lock, socket, spawn, reconnect) moves, and `views.qnt` already has a refused
    watch as `NotWatched`; the raise only makes it rarer. No bench: the query and index paths
    are untouched (one syscall at the start).
- **Accept:**
  - [x] on macOS the daemon's soft limit is raised at start, and a refusal is logged and survived
    (a test of the `#[cfg]` item's decision over given limits, pure): `daemon::limits::tests`
    (raised to `OPEN_MAX` under an unlimited hard limit and to the hard one below it, nothing
    asked at the target, halved on `EINVAL`, a refusal kept with its log line)
  - [x] `macos.yml` opens more than 21 views in one daemon and each is watched (`complete=true`):
    `tests/daemon.rs::should_watch_every_view_when_one_daemon_started_at_macos_s_default_limit_opens_24`
    (`#[cfg(target_os = "macos")]`, its soft limit at most 256 before the spawn) is in the
    platform tests; it passed on `macos-15` (run 50873095514, on 473f9a9, 2026-12-21). It shows 24
    roots; the "about 853" of plan §5.9 stays computed
  - [ ] the first `macos.yml` run also shows that test failing with the raise disabled (by hand:
    `limits::raise_at_start` removed from the test daemon), so the 24 views prove the raise and
    not a limit raised elsewhere (std or the runtime); recorded here with the run. No test-daemon
    knob skips the raise today, and a `status` field for the limit would change the protocol
  - [x] the children's limit is decided and pinned by a test: inherited,
    `tests/limits.rs::should_give_a_child_the_parent_s_soft_limit_when_jfl_process_starts_it`
    (every platform)
  - [x] plan §6.5, fnd §2.4 and the architecture policy name the grant; plan §5.9's known limit
    is removed (§5.9 now states the raise and what is left: a view past the raised budget is
    still `NotWatched`)
- **Impact:** process-wide configuration on macOS; authority (a new process-limit grant).

#### IDX-23: The summary vocabulary split: a neutral declaration and a per-language extension table
- **Depends on:** IDX-17, LSP-06 (it opens the memory lane, right after M1: BOOT-08), IDX-24. IDX-24 first: once the references query stops reading
  `Import`'s Java flags, those flags can move into Java's extension without two lanes editing the
  same fields. **Model:** deep. **Size:** L. **Parallel with:** IDX-25, and PREC-01 and PREC-02 (no other card of lane PREC: both
  edit the resolver's reading of declarations).
- **Cites:** plan §5.5, §6.1, §6.3; fnd §6 (persistent state, format versions); ver §4
  (goldens); ADR 0014, ADR 0031.
- **Why:** IDX-17's audit of `jfl-domain`'s summary found it Java-shaped: `DeclKind`'s eleven
  kinds, `Modifiers` (Java's fourteen and `varargs`), `Import`'s `is_static`, `on_demand` and
  `module`, `package` as a dotted name, `params` erased by Java's rules, `supertypes`, `permits`,
  `annotations`, `javadoc`, `RefShape`'s `New`, `MethodRef` and `Annotation`, and `SymbolId`'s
  text form (`pkg.Type$Nested#member(params)`). A second language would have to fit Java's
  fields or leave them empty.
- **Scope:** a neutral declaration (a neutral category plus the language's own kind code, the
  name, ranges, container and signature) and a per-language extension table keyed by `DeclId`
  (for Java: modifiers, parameters, supertypes, permits, annotations, Javadoc), with the imports
  and the package in the same extension; `SymbolId`'s text form per language; the API digest
  reading the extension. The store's format is bumped (a cache, fnd §6), and goldens change only
  by renames.
- **From IDX-29's review and the advice after it:**
  - the `SyntaxKey` tells languages apart only by the grammar crate's name, a convention nothing
    enforces: two languages read by one grammar crate would share a key, on disk and in memory. Add the
    `Language` to the key, or a test over the wired indexers that each names its own grammar;
  - decided (the owner, 2026-12-22): the compact in-memory layout, IDX-36, is done together with this card, so
    that the store's format is bumped once. Design the two layouts as one; keep them two commits.
- **Reuse considered:** to be weighed at intake (a tagged union per language versus a side table;
  the store's existing codec).
- **Accept:**
  - [ ] the neutral declaration names no Java concept, and Java's extension carries what the
    summary carried (round trip of every summary golden, renamed only)
  - [ ] the store's format is bumped and an old store is refused and rebuilt
  - [ ] answers, the javac differential and the query goldens as before; `just bench-store small`
    and `just bench-syntax small` re-measured
- **Impact:** the store's format (a cache); summary goldens renamed.

#### IDX-24: The scope facts' home and the references query's reading of imports
- **Depends on:** IDX-17. **Blocks:** IDX-23 (the same `Import` fields). **Model:** deep.
  **Size:** M. **Parallel with:** IDX-25.
- **Cites:** plan §5.6, §6.3; ADR 0014.
- **Why:** after IDX-17's slice 2, two Java readings stay in shared code. The scope facts
  (`SiteSyntax`, `SiteForm`, `Around`, produced by `jfl-adapter-java` and read by
  `jfl-lang-java`) live in `jfl-application`'s `syntax_indexer`, in Java's shape. The references
  query reads imports as Java does: a type named by an import's qualifiers, and the `module` flag
  (JEP 511).
- **Scope:** decide the scope facts' home: `jfl-domain`, or a neutral form with a per-language
  payload that the language's resolver reads; move the references query's import reading behind
  `NameResolver`. Adapters never name each other, so the vocabulary stays where both see it.
- **Reuse considered:** none needed: this moves existing rules behind the existing
  `NameResolver` port.
- **Decided (2026-12-21, this card's commit): the scope facts' home** is `jfl-application`'s new
  `scope_facts` module: a language-tagged `SiteSyntax` (`#[non_exhaustive]`, one variant per
  language) whose payload is the language's own (`scope_facts::java`: `JavaSiteSyntax`,
  `SiteForm`, `Around`, moved as they were from `syntax_indexer`). Java's indexer writes it
  (`jfl-adapter-java` tags its facts at the port), Java's resolver reads it (`prove` and
  `in_type_header` take the Java payload and prove nothing from another language's), and the
  queries carry it unopened. Not `jfl-domain`: IDX-23 makes that vocabulary language-neutral, and
  Java's frames would be the first thing it had to move out again. Not a neutral frame
  vocabulary either: one language cannot show what is common, so a second language's resolver
  promotes what it shares. `#[non_exhaustive]` makes every reader outside the crate say what it
  does with another language's facts already.
- **Done (2026-12-21, this card's commit):**
  - **The port grows three methods** (`resolver`'s module documentation, trust boundary
    updated): `in_type_header` (trusted: the implementations query's chain edge, formerly its own
    reading of `Around`), `imports_naming` (trusted: the references scan's import candidates,
    formerly its reading of `Import::module` and the segments) and `imports_type` (only an order:
    LSP-07's proximity, formerly its reading of `module`, `on_demand` and `is_static`). The
    references query asks the resolver of each file's language; a file with no resolver has no
    import read, which is sound because its facts are `FileFacts::UNKNOWN` (references then say
    `GeneratedSourcesUnknown`). With no resolver the implementations query places no header site,
    which proves as little as before (every such site's proof was `None`).
  - **Java's rules moved as they were:** `jfl-lang-java`'s `references::imports_naming` and
    `imports_type`, and `in_type_header` in its `lib.rs`, each with a unit test of the rule's
    edges (a module import names nothing; `import static p.*;` does not import the package's
    types; a header is the first frame that is not code).
  - **The contract suite** has three more cases, run against the fake and Java, each with a broken
    implementation that fails it and no other: `places_no_body_site_in_a_header` (over the canned
    syntax, now built per language), `names_a_type_where_an_import_names_it` (an import of a type's
    qualified name names it, and nothing but imports is named) and
    `ranks_the_importers_of_a_type`; an import of something inside the type (`import a.Outer.Inner`,
    `import static a.Type.m`) must name it too, so a reading of only the last segment fails. The
    fake reads imports by name, flags ignored (a superset). A file with no resolver is counted as
    using a generator
    (`queries::tests::should_count_a_file_as_using_a_generator_when_its_language_has_no_resolver`).
- **Accept:**
  - [x] no query of `jfl-application` reads an import's Java flags or a Java scope fact directly
    (`grep -rn '\.is_static\|\.on_demand\|\.module\b\|Around\|SiteForm'
    crates/jfl-application/src/queries` finds only the canned syntax two unit tests hand a lying
    resolver)
  - [x] the `name_resolver` contract suite covers the moved rules, against the fake and Java
    (`contracts::name_resolver::tests`, `jfl-lang-java`'s `tests/contract.rs`)
  - [x] answers, goldens and `just bench-queries small` as before: no golden or fixture changed,
    every answer count and size of the bench identical (junit-framework, 1813 files; definition
    37 exact, 88 possible only; references 3 and 46 exact, 9915 and 123 possible; proximity
    groups as before). Timings, settled in review by 8 interleaved pairs of the parent's and
    this commit's bench binaries, order alternating, on the 4-CPU Linux sandbox shared with
    another lane: p50 median (range), and the median of each pair's change (range).
    - per-file resolver lookup (load 3.1-4.2): references, common names 4.91 (4.58-5.78) →
      5.43 (4.31-7.38) ms, +9.2 % (-14..+46); rare 1.18 → 1.17 ms, -5.3 % (-19..+52);
      implementations, types 3.52 → 3.58 ms, +6.1 % (-25..+70); workspace symbols (code
      unchanged, a control) 3.25 → 3.16 ms, -5.1 % (-17..+35).
    - the committed scan, which looks the import reader up once per run of files of one language
      (load 1.8-2.6): references, common names 5.11 (4.39-6.32) → 4.94 (4.11-5.13) ms,
      -6.3 % (-30..+16); rare 1.36 → 1.30 ms, -5.6 % (-22..+19); implementations, types
      3.74 → 3.72 ms, +3.1 % (-24..+58); control 3.21 → 2.98 ms, -9.3 % (-24..+29).
    No change beyond the spread. The scan adds one call through the port per file scanned and
    per header site, no allocation on a file without a matching import
- **Impact:** none observable; the port grows.

#### IDX-25: Language-neutral tests of `admit`, `other_languages` and `definition_others`
- **Depends on:** IDX-17. **Model:** standard. **Size:** M. **Parallel with:** IDX-23, IDX-24.
- **Cites:** ver §2 (the lowest level that can fail), §5 (contract suites).
- **Why:** these rules are the core's, not Java's, but their tests sit in `jfl-lang-java`'s
  `tests/queries.rs`, over Java, since slice 2 moved the file whole. Porting them back over a fake
  in `jfl-application` needs that file's view-service harness (about 300 lines) and a fake
  indexer that gives syntax trees; the testkit's fake cannot serve `jfl-application`'s own unit
  tests, because the testkit links its own copy of the crate.
- **Reuse considered:** none needed: tests only. They reuse `jfl-lang-java`'s view-service
  harness and the testkit fakes' shape.
- **Accept:**
  - [ ] the tests of `admit`'s allowlist, `other_languages` and `definition_others` run in
    `jfl-application` over a fake resolver and indexer, every test name kept
  - [ ] `jfl-lang-java` keeps only the tests that pin Java's rules
- **Impact:** tests only.

#### IDX-27: The protocol's Java-shaped vocabulary made language-neutral
- **Depends on:** IDX-17. **Model:** standard. **Size:** M. **Parallel with:** IDX-23, IDX-24,
  IDX-25.
- **Cites:** plan §2.1, §2.4, §6.6 (additive protocol changes); ver §4 (goldens); ADR 0014.
- **Why:** IDX-17's audit of `jfl-protocol` and the LSP mapping found no message that carries a
  language, but several shaped by Java:
  - `SymbolKind`'s variants mirror `DeclKind`, so a Go `func` or `struct`, or a Python `def`,
    needs new variants; `Other` keeps old readers safe.
  - `SymbolFilter`'s `class`/`method`/`field` grouping.
  - `DiagnosticSource::Javac`.
  - `Reason::NoClasspath` and its wording, and `method_ref`.
  - IDX-16's reason wording ("files in other JVM languages not indexed").

  Each fix is additive, and each is a protocol minor and a golden.
- **Scope:** a neutral form for each item, or a recorded reason to keep it, added under plan
  §6.6's rule (old readers stay correct; new variants fall back to `Other`). Golden first for
  every message, `--json` output and LSP mapping it touches.
- **Done, item by item.** The test for each was whether a second language would be answered
  wrongly, or could not be added later without breaking a peer; no vocabulary was added for a
  language nobody indexes.
  - **Changed: the reason wording of IDX-16** is `N files in other languages not indexed`. "Other
    JVM languages" would be false for a target that is not Java. The files counted are as
    before, not every file that is not Java: those of `OTHER_JVM_EXTENSIONS` (Kotlin, Groovy,
    Scala, Clojure, Xtend, JSP, AspectJ, BeanShell, GSP and jte) and, for build logic, Gradle build
    scripts, where they can see the target; `.py`, `.js` and `.xml` never. `incomplete_because` is
    text, so no reader breaks.
  - **Changed: `SymbolFilter::Class` is `SymbolFilter::Type`**, read from `type` as well as `class`
    and written `class`. It always meant every type, and Go has no classes. This is the one
    closed enum of the audit (a daemon refuses a value it does not know), so a daemon must learn a
    spelling before anyone writes it, which is what makes it worth a minor now. A carrier may write
    `type` only to a daemon of protocol 1.1 or newer. The proxy drops the daemon's version after
    the handshake (`proxy.rs`), which is harmless while `class` is always written; whoever first
    writes a newer value must keep it. `method` and `field` stay: they
    are documented as groups (what is called, what holds a value), and a Go `func` or a Python
    `def` falls into the first.
  - **Kept: `SymbolKind`.** LSP's own set, weighed first, has numbers for what is missing
    (`Function` 12, `Struct` 23, `Module` 2), so a language that needs one adds a variant and its
    number in one additive step, and an older reader reads `other`. Nothing could emit such a
    variant today. The Java-only kinds (`record`, `annotation`, `record_component`,
    `annotation_element`) are true of the declarations they name, and folding them into a neutral
    kind would lose detail and rename wire values (a major).
  - **Kept: `DiagnosticSource::Javac`.** It names the tool that spoke, which is what LSP's `source`
    is for; "compiler" would tell a reader less. Another compiler is another variant, read as
    `other` before its minor.
  - **Kept: `Reason::NoClasspath`** (`no_classpath`, "no classpath known"). It is Java's own fact, and
    no query emits it yet. The code is an open string on the wire (an unknown one is kept as sent),
    so another language adds its own reason; renaming this one would be a major for no gain.
  - **Kept: `method_reference`** ("method reference, matched by name"). A method named as a value is
    not only Java's (Go's method values, Python's bound methods), and the words hold for them.
    `RefShape::MethodRef`, behind it, is IDX-23's.
  - **Versions:** `PROTOCOL_VERSION` is 1.1. `SCHEMA_VERSION` stays 1.0: no result gained or lost a
    member, and a reason's words are not schema (plan §6.6), so the `--json` goldens keep their
    version line.
- **For IDX-13:** two notes on its card (open enums in the JSON Schema; `--kind type`).
- **Reuse considered:** LSP's own `SymbolKind` set (the mapping's target) before inventing
  categories.
- **Accept:**
  - [x] each item is neutral, or is kept with its reason written in the card (above; the fallbacks
    the kept ones rely on:
    `tests/compat.rs::should_fall_back_when_a_newer_minor_names_another_language_s_kind_source_or_reason`)
  - [x] the protocol minor is bumped, and an old reader's golden still decodes
    (`should_decode_the_messages_of_protocol_1_0_when_this_build_speaks_a_newer_minor`, over the
    1.0 goldens kept as `tests/fixtures/compat/*.minor-0.json`;
    `should_read_the_type_filter_and_write_class_when_types_are_asked_for`)
  - [x] the LSP transcripts and `--json` goldens move only where a wording changed, each change
    named in the commit (`jfl.references.response.other-languages`; no LSP transcript moved; the
    handshake, status and version-mismatch goldens move by the protocol's minor)
  - [x] peers of different minors work over the socket, both ways (`jfl-composition`'s
    `tests/daemon.rs::should_serve_a_proxy_of_an_older_and_of_a_newer_minor_when_the_major_is_the_daemon_s`)
- **Impact:** protocol (an additive minor); LSP and `--json` goldens.

#### IDX-28: A watch's `try_next` off the daemon's runtime thread
- **Depends on:** IDX-22. **Model:** standard. **Size:** S. **Parallel with:** IDX-23, IDX-24,
  IDX-25, IDX-27.
- **Cites:** fnd §4.4 rule 3 (no blocking in async), fnd §2.4; plan §1.7 (the freshness target);
  `Hints::try_next`'s own doc ("call it off the async runtime").
- **Why:** IDX-22's round-2 review: the view service takes its hints with `try_next` from async
  code that runs on the daemon's current-thread runtime (`ViewService::drain` at the start of
  each request, `wait_cookie` before it falls back to `next`), so `FsWatch::try_next`'s
  blocking work runs on the runtime thread: `settle` (a walk and `inotify_add_watch` of each
  new directory, since IDX-06) and, from IDX-22, the read and parse of `/proc/self/mountinfo`
  (at most 16 MiB, only when the zero-timeout poll signalled a change; it may wait behind a
  mount in progress). `next` already runs both on the blocking pool. Correctness is
  unaffected; a large settle or a container host's mount churn holds the runtime thread meanwhile
  (its readers, writers and timers; the daemon answers one request at a time, so that request
  and the queued ones wait for the settle either way).
- **Scope:** move that work off the runtime thread (for example `drain` and `wait_cookie` taking
  hints through a pool-backed path, or `try_next` returning "work pending" so the caller runs it
  on the pool), keeping the order IDX-22 relies on: a hint is checked against the mount table
  after it is taken and before it is handed out, and a dropped future loses no hint (`held`).
  Or, if the cost is shown to be negligible, record a reasoned exception to fnd §4.4 rule 3
  (the owner's to accept).
- **Reuse considered:** the watch's existing `next` path and the injected `BlockingPool`
  (`next` already runs `settle` and the mount read there) rather than a thread of the adapter's
  own (no `spawn` grant) or a second watch API.
- **Accept:**
  - [x] move `try_next`'s blocking work (`settle` and the mount read) off the daemon's runtime
    thread, or record a reasoned fnd §4.4 exception. Moved, no exception: `Hints::next_ready`,
    the async `try_next` (a required method: only a watch that never blocks answers with
    `try_next`), which the view service's `drain` now takes with (`wait_cookie` takes with
    `next` alone, under the cookie's deadline); `FsWatch` runs `next` and `next_ready` through one
    loop that hands `settle` and the mount read to its `BlockingPool`, leaving only the take and
    the zero-timeout poll on the caller's thread. The order is IDX-22's (the check after the
    take, before the hand-out); a dropped future keeps the hint in `held` and, new, the taken
    directories in `settling`, watched before any later take (before, a `next` dropped during its
    settle could hand out a new directory's hint before the pool had watched it). No model
    change (ADR 0007): only where the blocking work runs moved, not the order of take, check and
    hand-out. From the review: the view service keeps the hints it took until each is applied,
    so a request future dropped in `drain`'s take loop (new here) or inside `apply` (older, the
    stat of `other_unchanged`) loses none; before, either drop could leave a later answer
    `complete=true` over a stale file (unreachable in the daemon, which never drops a request:
    `request`, `sync` and `settle` now say so). No model change for that either: the model has
    no cancellation, and a hint applied again after a drop delivers the same idempotent events in
    the same order. The `source_tree` contract suite runs its hint cases through `try_next` and
    `next_ready`.
  - [x] a test pins that the view service's hint path runs no `settle` or mount read on the
    runtime thread: `crates/jfl-application/tests/view_service.rs::should_take_every_hint_without_a_blocking_take_when_a_request_drains_and_waits_for_its_cookie`
    (a watch whose `try_next` panics; fails with `drain` on `try_next`), the drops
    `should_answer_fresh_or_incomplete_when_a_request_is_dropped_while_it_takes_hints` and
    `..._while_it_applies_a_hint` (each fails with that window open), with the watch's own
    `crates/jfl-adapter-fs/tests/watch.rs::should_watch_a_new_directory_on_the_pool_before_its_hint_when_next_ready_is_dropped_during_the_settle`
    and `crates/jfl-composition/tests/mounts.rs::should_read_the_mount_table_on_the_pool_when_next_ready_takes_a_hint_after_a_mount`,
    on `jfl_testkit::exec::GatedPool` (moved there from the mount tests).
  - [x] the IDX-22 mount tests and the `source_tree` contract suite stay green: `just
    mount-tests` 8/8 (IDX-22's seven and the new one).
- *2026-12-22, a race in the contract suite:* `watch_reports_queue_full` failed in CI with "5 path
  hints from a queue of 4". It bounded the path hints seen before the overflow by the queue's
  capacity, but a backend's thread pushes while the case takes and each take frees a slot; a reader
  that keeps up is handed every path and no overflow comes. The race is older than this task;
  running each hint case twice made it likelier. The case now asserts what the port promises, that
  every path is hinted or a `QueueFull` rescan comes, and scripted deliveries force the race
  (`contracts::source_tree::tests::Interleaved`, through the whole suite: no other case shared the
  assumption). The strict bound is pinned where nothing is taken meanwhile:
  `hints::tests::should_hold_exactly_its_capacity_of_paths_when_nothing_is_taken`, and the fake.
- **Impact:** performance: the runtime thread (readers, writers, timers) no longer blocks on a
  settle or a mount-table read; the request being answered, and those queued behind it, still
  wait for it, since the daemon answers one at a time. The gain is not measured: the benches
  exercise no large settle or mount table on the request path, and their before/after
  differences were noise. None on the protocol.

#### IDX-29: Summaries shared in memory between worktrees
- **Depends on:** IDX-18. **Model:** deep. **Size:** M. **Parallel with:** any.
- **Cites:** plan §1.7, §4.6, §5.4, §5.5; ADR 0031.
- **Why:** LSP-06 measured an extra worktree at the same commit at 90 MiB (94 MB) on medium, against
  50 MB, and 474 MiB (497 MB) on large, where ten took the daemon to 5.2 GiB (5.6 GB); one large view
  peaks at 587 MiB (616 MB), against the syntax tier's 250 MB. The store shares summaries by content on disk, but `SummaryStore::get`
  decodes a new `FileSummary` for each view, and each view has its own name tables (54 and 20 MiB
  on medium, `doc/bench/README.md`).
- Profile first (what one large view holds beyond its summaries and tables), then share: one decoded
  summary per key while any view holds it; the name tables of a view as a difference from
  another's, if the summaries alone do not reach the row.
- **Reuse considered:** `std::sync::Weak` in a map by `SyntaxKey` rather than a cache crate: the views
  are the owners, so there is nothing to evict.
- **Done** (2026-12-22; `doc/bench/README.md`, "Memory, part by part", has the profile and every
  measurement):
  - `jfl_application::SharedSummaries`: a map from `SyntaxKey` to `Weak<FileSummary>`, asked before the
    store. An extra medium worktree costs 21 MiB (90 before), a large one about 98 (476 before).
  - **Exact blocks** (the review's finding): a summary's parts are copied into blocks of their own size
    when it is built or read back. Shrunk with `into_boxed_slice` they kept up to half of each block
    unused, since mimalloc shrinks nothing by less than half: 100 MiB on large, 18 on medium. The name tables' two
    grown lists are sized too (7 MiB on large). Pinned by
    `jfl-domain`'s `summary::tests::should_copy_every_part_when_a_summary_is_built_or_read_back`, by the
    blocks' addresses, not by a resident set. No measurable cost to the cold index.
  - **No model change** (ADR 0007): what a generation holds, when it is published and what a request
    pins are the same; an entry's summary is another `Arc` of an equal value under an equal key, and
    `formal/views.qnt` knows a summary only by its key.
  - **The service has no operation that closes a view**: a view lives until the daemon stops. The test
    frees a summary by removing its file from each view in turn. IDX-30 is the card.
  - Noted by the review, older than this card: blanking the grammar's name, its version or the
    summariser's version in the view service's key fails no `jfl-application` test. Inside one daemon they
    are constant per language, so the risk is the store's across an upgrade.
- **The large tier's 250 MB (238 MiB): over, waived for M1.** One large view stands at 499 MiB, so **the row is
  still over**; plan §1.7 is unchanged. The owner approved M1 with it open on 2026-12-22 (BOOT-08), as a fast
  follow-up right after M1 in this order (savings computed from the corpus, not built): step 1 is IDX-23 with
  IDX-36, step 2 IDX-37, step 3 IDX-38.

  | Step | Saves on large | Costs |
  |:--|--:|:--|
  | 1. Compact layouts in memory (`ReferenceSite` 16 → about 8 to 10 bytes, `Declaration` 80 → about 48 to 56) and one block per summary, done with IDX-23's format bump | about 60 to 80 MiB, and up to about 25 of size-class rounding | the summary's layout and the store's format, which IDX-23 changes anyway |
  | 2. Flat name tables: one sorted arena and offset arrays in place of a boxed key, a slot and two lists per name | about 60 MiB | an edit's in-place update (IDX-18) needs an overlay beside the flat table; size M |
  | 3. Only if still over: reference sites on disk (plan §5.5's large tier, never built in the view service), declarations and postings in memory | about 80 MiB after step 1 (107 without it) | references, implementations and a hover's or definition's site read summaries from the store per query; `complete=true` must survive an evicted or unreadable entry (index it again, or say so); size L |

  By this arithmetic steps 1 and 2 leave about 335 to 355 MiB and step 3 about 255 to 275, so all three
  may still miss 238 (the E1 figure of 153 MB held declarations and imports only). **If the row is still missed
  after all three, the owner decides then.** **Not done** (the same approval): another allocator (glibc's `malloc` would save
  54 MiB and cost the cold index 90 to 240 ms on medium), and one string table for all summaries (up to 45 MiB,
  but a summary would no longer be one self-contained value per key).
- **Accept:**
  - [x] two views at one commit hold one summary per key (`tests/view_service.rs::should_hold_one_summary_per_key_when_two_views_hold_the_same_content`), and what only one view held is freed when it lets go (`should_free_a_summary_when_the_last_view_holding_it_lets_go`; views do not close, above)
  - [x] `just bench jfl-worktrees medium`: `rss_per_worktree/10` under 50 MB (47.7 MiB, the unit it reports): 21.4, 20.9 and 21.3 MiB
  - [x] the large tier's RSS explained part by part, and within 250 MB or put to the owner: explained, **not within** (499 MiB), put to the owner, who waived it for M1 (2026-12-22)
- **Impact:** speed (memory).

#### IDX-30: A deleted worktree's view is closed and freed
- **Depends on:** IDX-29. **Blocks:** LSP-06. **Model:** deep. **Size:** M. **Parallel with:** any that leaves
  `views.rs` and `view_service.rs` alone.
- **Cites:** plan §1.7, §4.1, §4.2, §5.9, §7.1; ADR 0007, ADR 0014, ADR 0037; IDX-29's review.
- **Why:** nothing ever removes a view. IDX-29's review opened a nested worktree, deleted it with its `.git`,
  and asked the parent and settled: the deleted view kept its entries, its own summary stayed alive, and
  every `drain` still visits its watch. Agents create and delete worktrees all day, so a long-lived
  daemon grows by about 21 MiB on medium and 98 MiB on large for each. Older than IDX-29.
- **Scope:**
  - **model first** (ADR 0007): a close transition in `formal/views.qnt`, its scenarios, invariants and
    control, and the `views` driver, before the Rust code;
  - the trigger: the view's root is gone, seen at a lost watch or on a tick; perhaps an idle view or a cap
    on open views too (weighed at intake; a number is a budget, measured); **never while a request
    pins a generation of the view**, and never on a root that only could not be read;
  - everything the view owns goes: its watch, the cookies waited for, the hints taken and not applied, its deferred
    files, its entry in `ViewService::views` and in the registry, the daemon's `Views::opened`, and its
    `QueryCache` snapshot (which holds summaries); the parent's list of nested roots stays right;
  - a worktree made again at the same path opens afresh, from generation 1, with nothing of the old one.
  - **a root moved away and another directory put at its path** (LSP-10's review): the view stays
    incomplete, at about 200 ms a request, for as long as it is asked. The trigger is "the root is no
    longer the directory that was watched" (its device and inode), not only "the root is gone";
- **Reuse considered:** the registry's own transitions and the watch's `RescanReason`s for a root gone, rather
  than a timer of the service's own; `SharedSummaries` frees by itself once the holders are gone.
- **Accept:**
  - [x] the model's close transition, its scenarios and the conformance driver, landed before or with the
    code: `turnRoot` and `turnView` of `formal/views.qnt`, `NoStaleView`, `views-worktree-made-again`,
    `views-worktree-replaced`, three broken controls in the model and two in the driver
  - [x] a view whose root is deleted is closed: its own summaries are freed and those another view holds
    are kept: `crates/jfl-application/tests/view_service.rs::should_free_a_deleted_view_when_nothing_asks_for_it`,
    and with no request after it in a real daemon
    `crates/jfl-composition/tests/daemon.rs::should_free_a_deleted_worktree_when_no_request_follows`
  - [x] a view pinned by a request is not closed until the request finishes:
    `should_keep_a_deleted_view_open_when_a_request_has_it_pinned`
  - [x] a worktree recreated at the same path answers from its new content, never from the old view:
    `should_open_afresh_when_a_worktree_is_made_again_at_its_path`, at any step of a running request or
    cold index `should_answer_honestly_and_then_afresh_when_a_worktree_is_made_again_at_any_step_of_a_request`,
    and in a real daemon
    `should_answer_each_worktree_from_its_own_content_when_they_come_and_go_at_one_path`
  - [x] the daemon's RSS after N create, open and delete cycles is flat: measured on medium, before and
    after: 20.7 MiB kept per cycle before; after, between 131 and 142 MiB over 30 cycles (`doc/bench/README.md`)
- **As built (2026-12-22):**
  - **The trigger is a look at the root** (`SourceTree::root_seen`, `crates/jfl-application/src/root.rs`):
    one or two `lstat`s, on the run loop's existing tick (2 s) for every open view and before each
    request for its own. The tick sends one job for all of them and a later tick takes what it saw; the
    loop never waits for it and no second one starts. A deleted view is freed within about 4 s; with a
    slow filesystem among the views within two whole looks (23.9 s in the second review, 50 views at
    100 ms a call); while a mount hangs, keeping one of the pool's four threads, only by a request.
    Not the watch's events alone: a deletion is raised only once no process stands in the directory, a
    parent moved away raises nothing, and nobody takes a view's hints while nobody asks.
    The watch does say when its root went (it is a lost watch now, no longer an unnamed change).
  - **Gone is proven.** The root is gone when the mount it was on is still there and shows no directory,
    another one (device, inode and birth time: ext4 reuses the inode at once) or one without a
    `.git`. Unmounted, refused, failed or silent, the view stays. Another filesystem showing a worktree there
    is a lost watch: the view takes the directory there now and reads it again.
  - **Where no birth time is kept** (ext4 and ext2 with 128-byte inodes) a directory made again may look the
    same, stats of its files included. Its deletion was heard, so the watch is lost, and the rescan
    after one there trusts no stat.
  - A root moved away and replaced is closed and opened by the next request, complete at once; so is one
    whose `.git` names another repository.
  - **No cap and no idle close** (plan §5.9): what remains open is what exists and was asked about.
  - A view in use is refused, not queued: the daemon answers one request at a time, so nothing is in
    use on a tick.
  - The parent learns of a nested root's going from its own stat of that `.git` (LSP-10); a close tells it
    nothing.
  - **No cookie into a worktree being deleted:** a file made between a deleting tool's last listing and its
    `rmdir` fails the deletion with "Directory not empty". `write_cookie` looks for the root's `.git`
    first, which is gone by then. `git worktree remove --force` of a three-file worktree under constant
    requests failed 27 times in 500 without the look and 0 in 750 with it (2026-12-22; 0 in 600 in the second
    review). `rm -r` without `-f` can still fail (4 of 200): it lists a cookie that jfl then removes.
  - **Noted:** under plain `cargo test` the last unmount of a mount test can find the mount busy (3 of 40
    runs), probably held by another test's child; `just mount-tests` runs one process a test (0 of 60).
- **Impact:** memory of a long-lived daemon; `formal/views.qnt` gains two transitions; one `lstat` or two
  beside each request's resolve.

#### IDX-31: A stat audit for changes no event told of
- **Depends on:** LSP-10, LSP-06 (after M1). **Model:** deep. **Size:** S. **Parallel with:** any.
- **Cites:** plan §4.3, §1.7; ADR 0014, ADR 0037, ADR 0041; `doc/formal-models.md` ("Not modelled yet").
- **Why:** a change ADR 0041 does not cover (a hard link made after the last stat) stands behind
  `complete=true` until something causes a rescan, which on a quiet view may be never.
- When a request finds the view's last full pass older than an age, start a stat of every held file
  and ignore file against the generation. A file that changed with no event makes the view uncertain:
  a rescan, and a WARNING once per view, since it means an assumption failed. The request that starts
  it does not wait. **Started by a request, never by an idle timer:** a daemon nobody asks does nothing.
- It shortens how long a missed change stands. It proves nothing about one request, so it changes no
  rule of `complete`; say so where it is documented. The view turning uncertain is the model's `watchLost`
  or overflow; check at intake whether the model needs more.
- **Reuse considered:** `ViewService::stat_all`, which a rescan already runs over every file, and the
  settle's slices, so the loop is never held for the whole view.
- **Accept:**
  - [ ] a file changed through a link made after the open is found within one audit (test), and the view is uncertain until its rescan publishes
  - [ ] a view that is not asked is not audited (test), and an unchanged view publishes nothing
  - [ ] the age and the cost on medium and large, measured; definition p50 unchanged
- **Impact:** ADR 0041's second limit is bounded in time.

#### IDX-44: A hung mount stops only the requests on it
- **Depends on:** IDX-30, LSP-06 (after M1). **Model:** deep. **Size:** M. **Parallel with:** any that leaves
  `daemon/run.rs`, `daemon/views.rs` and `view_service.rs` alone.
- **Cites:** plan §2.7, §4.1, §5.2, §7.1, §7.2; fnd §4.4; ADR 0007, ADR 0014, ADR 0016.
- **Why:** one request on a worktree whose mount never answers (a dead NFS, SMB or sshfs server) stops the
  daemon for every repository. IDX-30's second review measured it with a FUSE mount, the same on main
  before IDX-30 (d5a1d30) and after: after one hover there, another client's asks on a healthy
  repository all fail at their 8 s deadline, the main thread is in state D, and SIGTERM does nothing
  until the mount fails. IDX-30 took only the tick's look off the loop.
- **Not only the daemon:** `jfl lsp`'s main loop stats a document's file when the client opens or changes it
  (LSP-16), so a document on a hung mount stops its own session.
- **Step 1, no blocking path call on the loop.** They go to the blocking pool, bounded so that hung ones
  cannot take all its threads: `canonical` before a query, `OpenDocuments::new` (every open document),
  `overlay_differs`, and `resolve_blocking` and `head_commit` after the answer, all reached from
  `daemon/views.rs`. By itself this frees nobody: `daemon/run.rs` awaits each request (`handle`) and
  each background step (`step.await`: a settle on a mount that starts to hang, with nobody asking) in
  its `select!` arm, and the service takes `&mut self`.
- **Step 2, the loop can let go of what it awaits:** SIGTERM raced against both (the smaller half, landable
  alone), then a deadline that drops a request or a step. **A dropped request needs a rule for its
  registration:** today it stays waiting in the registry, its view `InUse` for good, so the view is
  never closed and refuses requests once its directory is replaced. `ViewService::request` claims
  nothing about a drop beyond the hints it took (fnd §4.4 rule 2), so each await of it, of `sync` and
  of `settle` is shown safe to drop.
- **Model first:** `formal/views.qnt`, a waiting request (or `sync`) abandoned at any step, after which its
  view can be closed and no pin or cookie of it is left, with the registry's transition and the views
  driver. `formal/daemon.qnt` only if a dropped request is answered otherwise than with an error, or
  the shutdown's order changes; decide at intake.
- **Reuse considered:** `timer::within` and the `BlockingPool` port; IDX-30's `ViewService::close_gone` as the
  shape of one job out at a time; `given::SmallPool` of its tests, a pool a hung root uses up.
- **Accept:**
  - [ ] with a request out on a hung root, requests on another repository are answered as before (test over a bounded pool; the FUSE case measured before and after)
  - [ ] SIGTERM ends the daemon within a second meanwhile, and during a settle on a mount that hangs (test)
  - [ ] repeated requests on the hung root leave threads for the others (test), and are answered with an error
  - [ ] a dropped request leaves its view closable, and later answers right (the model, the driver, a test at each await)
  - [ ] definition and hover p50 on medium unchanged
- **Impact:** the daemon's availability with network mounts; `formal/views.qnt` gains a transition.

#### IDX-32: The change fuzzer as a seeded test of the daemon
- **Depends on:** LSP-10, IDX-39. **Blocks:** LSP-06. **Model:** standard. **Size:** M. **Parallel with:** any.
- **Cites:** ver §3, §7, §8; plan §4; ADR 0014, ADR 0041.
- **Why:** LSP-10's review wrote it: random bursts of changes on a small tree, each asked about at once
  through symbols or references, the answer compared with the admission rules read off the disk. It
  found wrong or stuck answers in all 24 seeds of the first round's code and none in 213 of the second's,
  where scripted scenarios had each needed someone to think of the case.
- Its operations: writes, removes, moves in, out and within, `.git` made and removed, build files, ignore
  files plain, linked and hard-linked, symbolic links, files linked before the view reads them,
  index changes, same-size edits with the mtime put back; with, as a second mode, another thread
  creating and moving directories during the requests.
- Into the repository as a test over a real daemon beside `m1_gate.rs`: fixed seeds and a bounded number
  of steps in `check`, a longer run with a printed seed as a recipe; a failure prints its seed and its last
  steps. The oracle (`truth_of`) reads the disk and shares no code with the product. **No operation ADR
  0041 leaves uncovered.**
- **Reuse considered:** `proptest` for the generation and the shrinking (in the workspace): not used. A
  fixed seed has to mean the same plan after a dependency moves, and dropping runs of changes needs far
  fewer daemons than shrinking each value. `m1_gate.rs`'s client: a small copy, since a module both
  targets include leaves unused code in one of them.
- **As built (2026-12-22):** `crates/jfl-composition/tests/change_fuzzer/`, ver §7.4. 24 kinds of change; beyond
  the list above, whole linked worktrees made, ended four ways and asked about, sources and directories
  swapped for a link and back (IDX-39), and commits.
  - **Fixed seeds:** 1, 2, 3 and 45 quiet, 1 and 2 with the second thread, 60 bursts each: 11 to 19 s on
    4 CPUs beside other builds; 102 runs, six at a time (load average 22 to 37, 20 to 44 s each), none failed.
  - **Long runs:** 50 seeds of 150 bursts, quiet (224 s, 7,500 complete answers) and with the second thread
    (778 s, 34,252): none wrong, none stuck.
  - **Switched off once, a constant in `changes.rs` each, and on since:** a `.gitignore` that is a link
    (IDX-41) and asking a worktree made again at a path another had (`ASK_PATHS_USED_AGAIN`, IDX-30). The
    plans stay the same.
- **Accept:**
  - [x] the fixed seeds pass in `check` within a budget stated here (20 s on 4 CPUs), and the recipe runs at least 50 seeds of 150 bursts
  - [x] three planted defects of LSP-10 (an uncovered directory not asked, links kept in the hint filter, the unheard stats skipped) each fail it: seeds 45, 2 and 1 of the fixed ones, five runs of five
  - [x] a wrong answer and one that never becomes complete are told apart, and both fail
- **Impact:** none on the product.

#### IDX-39: Nothing behind a symbolic link is in a view
- **Depends on:** LSP-10. **Blocks:** IDX-32. **Model:** deep. **Size:** S. **Parallel with:** any.
- **Cites:** plan §4.3, §11; ADR 0014, ADR 0041.
- **Why:** IDX-32's fuzzer found answers that named text outside the worktree, or never became complete.
  A scan adds the tracked files the walk left out and dropped those behind a link by the links the walk
  met, and the walk enters no ignored directory:
  1. a tracked directory in an ignored one, replaced by a link out of the worktree: symbols and
     references named the file behind it under `complete=true`, on a fresh view and on an open one;
  2. a tracked file that is itself a link there: incomplete for ever, and its sites read through the link;
  3. found while fixing them, with nothing ignored: a **listed** file replaced by a link under an open
     view. Its event is a file event, whose read followed the link: `complete=true` again.
- **The rule:** a path is in the view only if no component of it below the root is a symbolic link, however
  the path was found.
- **As built (2026-12-22):** in the `SourceTree` port, not in the scan: `read`, `stat` and `prefetch` find
  nothing behind a link, in the call that opens the path (`crates/jfl-adapter-fs/src/beneath.rs`), so no
  change fits between a check and the read. A path behind a link is then a tracked file that is not on the
  disk, which the view service already had right: no entry, nothing incomplete, and the stat before each pin
  that sees it come back (`Links::Refuse`).
  - **Other ways in, checked:** a request on a path through a link is bound by its canonical path; a
    path with mode 120000 or 160000 in the index is judged by what is on the disk; a nested root's `.git`
    is asked of real directories only, and may itself be a link; build files are asked for by name and
    never read.
  - **Weighed:** an `lstat` of each component in `scan` (a race with the read, a stat per directory, and
    case 3 left open).
- **Open:**
  - A `.gitignore` that is a link is still followed (LSP-10), where Git from 2.32 ignores it: IDX-41.
  - A tracked file of another JVM language behind a link, or deleted, still withdraws `complete` (IDX-16
    counts the index's paths and stats none): never wrong. IDX-34 is where it matters.
- **Reuse considered:** `rustix` (in the crate): `openat2` and `O_NOFOLLOW_ANY`. `cap-std`, which confines
  paths to a directory, follows links that stay inside it.
- **Accept:**
  - [x] cases 1 to 3 on a real daemon, fresh and open, and the real file or directory back in
    (`m1_gate.rs::should_leave_out_what_is_behind_a_link_when_one_replaces_a_tracked_directory`,
    `m1_gate.rs::should_answer_complete_without_it_when_a_tracked_file_is_a_link`)
  - [x] the port's contract, with an implementation that follows links failing it
    (`contracts::source_tree`: `reaches_nothing_through_a_link`)
  - [x] the view service settles where no watch hears
    (`tests/view_service.rs::should_leave_a_tracked_file_out_and_stay_complete_when_a_link_takes_its_place`)
  - [x] no stat more per listed file; `jfl-instructions small`: `walk` 39.95 M before and after, `open`
    8.360 G before, 8.356 G after; `jfl-lsp small`: `definition/p50` 0.62 and 0.80 ms before, 0.66 and
    0.80 ms after (two runs each, a loaded machine). One stat before a pin: 1.0 µs before, 1.6 µs after
- **Impact:** `complete=true` no longer names text outside the worktree; no source file outside one is
  read for a view.

#### IDX-41: A `.gitignore` that is a symbolic link hides nothing Git shows
- **Depends on:** IDX-39. **Blocks:** LSP-06. **Model:** deep. **Size:** S. **Parallel with:** any.
- **Cites:** plan §2.1, §4.2, §4.3; ADR 0014, ADR 0041; LSP-10; IDX-39's review.
- **Why:** Git from 2.32 does not follow a `.gitignore` that is a symbolic link; the walk does. An
  untracked file that only such a link hides is a file Git shows, and symbols and references leave it
  out under `complete=true` (reproduced by the review). A tracked file is safe: the index adds it.
- **Scope:** match Git and do not follow it, without a second parser of ignore rules. A Git older than
  2.32 does follow it: what is answered has to be sound for both. `.git/info/exclude` as Git treats it.
  LSP-10's tests and its stat set pin the present behaviour and change with it.
- **As built (2026-12-22):** no rule is read through a `.gitignore` that is a link, at the walk.
  - `ignore`'s walk follows such a link and has no option against it, so the walk no longer lets it read
    ignore files: `crates/jfl-adapter-fs/src/rules.rs` reads each one once, as the walk enters its
    directory, and applies them in Git's order with `ignore`'s own parser and matcher. A link is refused by the
    call that opens the file, so nothing behind it is opened (a FIFO never returned, `/dev/zero` took all
    memory: the review). It is one walk for every tree, with or without a link. The first version walked a tree
    with a link twice; the crate still opened the link in the first walk.
  - **Untrusted input** (plan §11): a rule file is read up to 256 KiB (the corpus's longest is 2.2 KiB) and
    only when it is a regular file, `info/exclude`, `.git` and `commondir` too. The crate read them without a
    bound. One Git would read and jfl does not could re-include a file (`!Kept.java`), so below it nothing
    is hidden: the listing holds more, never less.
  - **Memory:** a matcher takes some 500 times its file. Rules are dropped once nothing below their directory
    is left to walk, and a walk holds those of at most 512 KiB of files at a time; the next file is one jfl
    does not read. Peak of one listing, before IDX-41 and after: 12 directories with a 256 KiB file each 616 and
    272 MB, 200 with 20 KB each 69 and 89 MB. The daemon warns of such files
    once per view (`ignore_rules_unknown`), and a log that cannot be written fails nothing.
  - **Cost:** none measured. `jfl-instructions small`: `walk` 39.96 M for 39.95 M, `open` 7.762 G for 7.768 G. Wall
    time of a listing of medium, 4 threads, warm, 490 runs each, interleaved: median 29.3 ms for 29.4 ms, best
    23.5 for 23.9. A thread keeps the rules of the directory it is in: no name takes a lock, and a
    directory only when it or one around it, below the root, has rules of its own.
  - **An older Git.** It follows the link. What the link hides is then in the view beside what Git shows,
    which is sound; what it re-includes (`!Kept.java`) is missing, which is not. So a view with such a link
    asks `git version` once per daemon, and below 2.32, or when Git does not say, the links are gaps and
    no answer is complete.
  - **`.git/info/exclude`:** every Git follows it when it is a link, as jfl did: unchanged. Its stat follows
    the link too, so a change of what it leads to is seen.
  - **What it changed of LSP-10:** a linked ignore file is no longer in the stat set, since what it leads to
    decides nothing, and `Links::Follow` is gone. A `.gitignore` with a second name or a mount of its own
    stays. The tests that pinned the link as followed now pin the reverse.
- **For IDX-32:** the change fuzzer makes such links from here on; its oracle takes no rules from one.
- **Reuse considered:** the `ignore` crate: its walker, parser and matcher are used; its walk's rule reading
  cannot be told to skip one file, and its `IncrementalIgnore` follows links too. `git ls-files --others` unioned into
  the listing: a walk by Git per rescan, and the exclusion rules of plan §4.2 to apply to it again.
- **Accept:**
  - [x] an untracked file only a linked `.gitignore` hides is in the answer, or the answer is incomplete,
    fresh and on an open view, through a real daemon
    (`m1_gate.rs::should_answer_with_a_change_no_directory_watch_hears_or_say_incomplete_when_asked_right_after`),
    and with an older Git (`tests/view_service.rs::should_never_claim_complete_when_git_follows_a_linked_ignore_file`)
  - [x] a link that takes a real `.gitignore`'s place, and the reverse, is heard (the same test, and
    `tests/view_service.rs::should_hold_what_only_a_linked_ignore_file_hides_when_git_does_not_follow_it`)
  - [x] the listing is the installed Git's, `.git/info/exclude` as a link included, in a main and a linked
    worktree (`crates/jfl-adapter-fs/tests/ignores.rs`)
  - [x] nothing behind such a link is opened, and no rule file blocks the walk or is read without a bound (the
    same file)
- **Impact:** `complete=true` no longer leaves out a file Git shows.

#### IDX-42: A line of a `.gitignore` means what it means to Git
- **Depends on:** IDX-41. **Blocks:** LSP-06. **Model:** deep. **Size:** S. **Parallel with:** any.
- **Cites:** plan §2.1, §4.2, §11; ADR 0014; IDX-41's review.
- **Why:** `ignore` expands braces and Git does not: `{A,B}.java` or `*.{log,java}` in a `.gitignore` hides files
  Git shows, and symbols and references leave them out under `complete=true` (reproduced by the review).
  `!a/***/A.java`, a class that does not close and a `\` at the end lose files too. All were there before IDX-41.
- **Scope:** match Git, rather than a gap for every tree with such a line. No walk by Git per rescan.
- **As built (2026-12-22):** `crates/jfl-adapter-fs/src/pattern.rs` reads each line by the rules of Git's `dir.c` and
  `wildmatch.c` and writes it again as a glob `ignore` reads the same way: literals escaped, classes spelled
  as the bytes they match, `***` as `**` between slashes and as `*` elsewhere, a pattern that matches nothing in
  Git left out. The matching stays `ignore`'s, on every tree: there is no second path for odd lines.
  - A line no glob is known for (part of a character outside ASCII in a class, `lib**//x`) hides nothing, and
    when it starts with `!` nothing is hidden below its directory: the listing holds more, never less.
  - **One pattern changed its meaning in Git 2.52** (the only such change that lasted from 2.32 to 2.56.1, by a diff of
    `dir.c`, `wildmatch.c` and `ctype.c`; found by CI, whose Git is 2.56.1): stars right after a plain name, `lib**/x`, were
    `lib` and then `**/x`, and are `lib*/x` since (the slash escaped or not). The old way matches all that the new one does. So a line that
    hides is read the new way and a `!` line the old way, whichever Git is installed: a file on which they
    differ is listed, more than one of them shows. No version is asked for.
  - **Git 2.34.0 alone is not followed** (IDX-43): there a pattern with a `/` at its end is tried on files too when
    the directory they are in matches, so `!a/**/` shows files that every other Git hides. 2.34.1 took it back
    as a regression. With that one release such a file is missing from a complete answer.
  - **Differential against Git 2.43.0 and 2.56.1**, the same trees with such runs of stars often among the
    pieces: 5,700 trees, 3,900 of them of odd pieces, hide no file that either Git shows.
  - **Differential against Git 2.43.0**, random trees of 25 directories, each with its own
    rules, half of them a `!` line over a broad rule: 6,400 trees, 3,400 of them of odd pieces. None hides a
    file Git shows; on small, medium and large the listing is what it was.
  - **Cost:** none measured: `walk` on `jfl-instructions small` 40.05 M for 39.96 M, `open` 7.762 G as before; a
    listing of medium 30.7 ms for 30.8 (median of 420, 4 threads).
- **Left:** `core.ignoreCase`, Git's default on macOS, is not read. A line that hides more there only shows more
  here, but `!keep.java` shows `Keep.java` again in Git and not here: IDX-43.
- **Reuse considered:** escaping only the braces for `ignore`: leaves `***`, classes and escapes wrong.
  `gix-glob`, a port of `wildmatch`: new dependencies, and each pattern tried in turn for each path. `git ls-files --others`: IDX-41.
- **Accept:**
  - [x] 50 odd lines, each as what hides and as what shows again, list what the installed Git lists, 2.43.0 or
    2.56.1, but for named files of five lines, on which the two differ and which are listed
    (`crates/jfl-adapter-fs/tests/ignores.rs::should_list_what_git_lists_when_a_line_is_read_otherwise_by_other_globs`,
    `..._hide_only_what_every_git_hides_when_stars_follow_a_name`)
  - [x] no file Git shows is hidden by lines made of any three pieces of a pattern (the same file)
  - [x] the differential shows nothing hidden, the odd patterns included
  - [x] both long runs of the change fuzzer, linked ignore files in them: nothing wrong, nothing stuck
- **Impact:** `complete=true` no longer leaves out a file Git shows because of how a pattern is written.

#### IDX-43: Ignore rules compare names as `core.ignoreCase` says
- **Depends on:** IDX-42. **Blocks:** LSP-06. **Model:** deep. **Size:** S. **Parallel with:** any.
- **Cites:** plan §2.1, §4.2, §4.3, §11; ADR 0014; IDX-42's "Left".
- **Why:** `git init` sets `core.ignoreCase` where the filesystem ignores case, so on nearly every Mac. Git then
  shows `Keep.java` again for `!keep.java`; jfl compared case and left it out under `complete=true`.
- **Scope:** as Git does with the setting on, and exactly as before without it. Tests on Linux with the setting
  forced; no case-insensitive filesystem in the tests.
- **As built (2026-12-22):**
  - **Matching** (`crates/jfl-adapter-fs/src/pattern.rs`): `ignore`'s matcher without case, and the lines read by
    `wildmatch`'s rules for it, odd ones included: `\A` and `[A]` match nothing, `[!A]` anything. Only ASCII
    letters are folded, as in Git. `.GIT` is then Git's own directory too.
  - **The setting** is `git config --type=bool --get core.ignoreCase` in the worktree, and unlike every other Git command
    of the daemon it reads the user's and the system's configuration: Git obeys them, and `git config` runs
    nothing they name. Set nowhere is off, as Git has it. The daemon inherits `XDG_CONFIG_HOME` for it.
  - **When Git does not say** (a failure, a value that is no boolean) neither way is safe: each hides a file the
    other shows (`*.java` and `!keep.java`; `keep.java` alone). The view has a gap, no answer is complete, and Git is
    asked again at the next request.
    A `git config` that hangs is waited for once in each request.
  - **Under an open view:** the repository's `config` and `config.worktree` are stat'ed with `HEAD` before each pin. When
    one of the three moved, Git is asked again, and only another answer makes a rescan: a branch that gets an
    upstream costs one `git config`, not a listing. `HEAD` counts because `includeIf "onbranch:…"` makes a checkout
    change the setting while no configuration file moves (the review reproduced a wrong complete).
  - **Case elsewhere, by reading.** Fixed: a file renamed in its case alone, whose old name the index keeps, was in
    the view under both names, every declaration in it twice (the same inode and one name proves it is one
    file); the end of a `Pom.xml`, which macOS finds as `pom.xml`, was not hinted, so the `build/` beside it stayed out.
  - **Every Git from 2.32 treats the setting alike:** off when unset, read as a boolean, and used in the same places
    (`fspathcmp`, `fnmatch_icase_mem`, the lookups in the index), by the sources of 2.32 to 2.56.1.
  - **Differential against Git 2.32.0, 2.39.0, 2.43.0 and 2.56.1**: 1,500 random trees with the setting on and 1,500
    without, 900 of each of odd pieces, hide no file any of the four shows.
  - **Cost:** without the setting none in the walk (`walk` on `jfl-instructions small` 40.08 M for 40.05 M, `open`
    7.762 G as before) and one `git config`, 2 ms, when a view opens. With it a listing of medium took 49.5 ms for
    47.2 (small 13.9 for 12.9, large 199 for 193; median, 4 threads, a busy machine) and holds the same files.
    Twelve 256 KiB ignore files take 311 MB at the peak for 277.
- **Left:**
  - Nothing of this ran on macOS or on a filesystem that ignores case.
  - A change of the setting in the user's or the system's file, or in a file the repository's includes, is seen
    when the repository's own `config` or `HEAD` next moves or the view opens again.
  - `GIT_CONFIG_GLOBAL`, `GIT_CONFIG_SYSTEM`, `GIT_CONFIG_COUNT` and their like, exported in the user's shell,
    steer the Git they run and not the daemon's.
  - A request that spells its file in another case than the disk names a file the view does not hold.
  - `Build/` beside a `pom.xml` and `.Claude/Worktrees` are not left out by name: more is listed, never less.
  - Names outside ASCII on macOS. APFS ignores their case too, which Git's rules do not. And it finds a name in either
    Unicode form, while Git there reads each name composed (`core.precomposeUnicode`) before its rules see it and jfl
    compares the bytes of the disk: a file can be in the view twice, or be missing from a complete answer. Older than
    this card: IDX-46.
- **Reuse considered:** `GitignoreBuilder::case_insensitive` is what matches. Reading `.git/config` here: includes,
  conditions and precedence are Git's own; one spawn per view is cheaper than being wrong.
- **Accept:**
  - [x] 34 lines that depend on case and IDX-42's odd ones list what the installed Git lists, the setting on and
    off (`crates/jfl-adapter-fs/tests/ignores.rs::should_list_what_git_lists_when_the_repository_ignores_case`)
  - [x] through the daemon, each answer after the setting is turned on or off is what Git shows, and complete
    (`crates/jfl-composition/tests/m1_gate.rs::should_answer_with_what_git_shows_when_core_ignore_case_is_turned_on_and_off`)
  - [x] the system's, the user's, the repository's and the worktree's setting, in Git's order (`jfl-adapter-git`'s `tests/hardening.rs`)
  - [x] Git asked once per view and once per change of its configuration; no answer complete when it does not say
    (`jfl-application`'s `tests/view_service.rs`)
- **Impact:** `complete=true` no longer leaves out a file Git shows where Git ignores case, macOS's default.

#### IDX-46: Names whose Unicode form differs between disk, index and ignore rules
- **Depends on:** IDX-43. **Model:** deep. **Size:** S. **Parallel with:** any.
- **Cites:** plan §2.1, §4.2, §4.3; ADR 0014; IDX-43's review, finding 3.
- **Why:** `É` is one character (composed, NFC) or `E` and an accent (decomposed, NFD). APFS keeps the form a file was
  made with and finds it by either. Git on macOS is built with `PRECOMPOSE_UNICODE`, sets
  `core.precomposeUnicode` at `git init` where the disk does that, and its `readdir` then gives composed names, which are what
  its ignore rules and its index see (`compat/precompose_utf8.c`). jfl compares the bytes the disk gives. So with
  `*.java` and a composed `!É.java`, and the file on disk decomposed, Git shows the file and jfl leaves it out under
  `complete=true`. And a file decomposed on disk and composed in the index is in the view under both names.
  Found by reading, then seen on a Mac in the first field test (2026-12-23), on the kit's own made-up files: a file whose
  name is decomposed was in Git's list and missing from jfl's until it was added with `git add -f`.
- **Step 1, on a Mac:** section 4 of `tools/field-test/SCENARIOS.md`, its part 5, which makes a file in each form under
  such rules and compares jfl with `git ls-files`, before and after `git add`. Then the same with
  `git -c core.precomposeUnicode=false ls-files -co --exclude-standard`, which says what an unset one means.
- **Step 2, done before step 1** (the first field test had shown the miss): where the setting is on, a name is composed before it is
  matched and before it is compared with the index. The path in an answer stays the disk's.
- **What Git does**, by the sources of 2.52.0:
  - Unset is off: `precomposed_unicode` starts at -1 (`environment.c`) and only 1 composes (`compat/precompose_utf8.c`). `git init` tries
    the disk and writes `true` or `false`, so nearly every repository made or cloned on a Mac has it.
  - It composes each name it reads from a directory, a file's and a directory's, and what comes from the command line, the prefix and the
    worktree's path (`git.c`, `parse-options.c`, `setup.c`). **Not** the patterns of ignore files (`dir.c` has no call), and not what
    is in the index already, which `ls-files` prints as it is. So a decomposed pattern hides nothing there.
  - Only macOS's build has it (`config.mak.uname`, `meson.build`; `Documentation/config/core.adoc`). A Git on Linux compares bytes
    whatever the setting, as jfl does there.
- **Where a composed name is not known:** Git composes by macOS's `iconv`, which is not Unicode's composed form everywhere (Apple's libiconv-61,
  `utf8mac.h`; Q&A QA1173): `Â` and a dot below stay two there, and become `Ậ` in Unicode. A name is composed only where both agree: Latin,
  Greek, Cyrillic, Japanese and Korean letters with the accents they take, in Unicode's order, and any name with nothing to
  compose. Any other is listed, no rule hides anything below it, and each file so listed, of a language jfl reads, is a gap: the view is not
  complete, on a Mac with the setting on and nowhere else. A directory with such a name and no such file below it is no gap. The gap is not
  mended by listing again, so a request on the whole view does not (`request_on_view`); an event still makes it.
- **Which languages that is**, one name of each in `tests/ignores.rs::should_be_sure_of_a_name_when_its_language_is_one_the_composing_is_known_for`:
  - Known, composed and in parts, so no gap: Vietnamese, Korean, Japanese with a dakuten, Greek; Cyrillic and other Latin in `names.rs`'s test.
    Chinese has nothing to compose. By the script, every letter of these that Unicode composes is known in both forms: 11,172 Korean
    syllables, 58 kana, 232 Greek letters, 497 Latin with the Vietnamese, and 52 Cyrillic.
  - Known when composed, a gap when in parts: Arabic letters with a hamza or a madda (`أ`).
  - **A gap in either form:** a name with a sign that stays by itself after composing, which is most names in Hindi, Tamil and other
    Indic scripts, Thai with a vowel or a tone mark above or below, pointed Hebrew and vocalised Arabic. One source file with such a name on its path, its own or a
    directory's, keeps `complete` off for its view on a Mac.
- **Held against Apple's table on 2026-12-25:** `libiconv/lib/utf8mac.h` of the tag `libiconv-61`, from
  `raw.githubusercontent.com/apple-oss-distributions/libiconv` (SHA-256 `5ef6e5e335bdbaaf…`); the six newer tags tried have no such file there. A script followed its
  `unicode_combine` over 6,425,630 short names (up to four characters): 441,280 are known, and **none of them differs**. The other 5,984,350 are
  gaps, nearly all of them letters beside marks they never take; for 78 the two agree and the rule refuses all the same.
  The script and the table are not kept (the table is Apple's).
- **What it costs** (`just bench jfl-instructions small`, before and after): `open` 8,031,629,509 instructions and 8,031,931,574, `walk`
  40,314,250 and 40,384,627 (+0.2 %), with the setting off as on Linux. With it on, by a build that always composes, not kept: `walk`
  42,506,116 (+5.4 %) and `open` 8,033,886,232 (+0.03 %).
- **Two spellings of one file:** a tracked path that the listing lacks and a listed one with the same composed form are one file when the
  disk gives the same inode and one name, as for case (IDX-43). Such a file was in the view twice.
- **Other places that compare the names of files, by reading:**
  - The watch's events: safe. An event under a spelling the view does not hold asks for a rescan, as any unknown path does.
  - `HEAD`, the index and ignore files' changes: safe. They are known by stats, never by a name.
  - A worktree's root: safe. Both Git's answer and the path asked about are canonicalised before they are compared (`resolve.rs`).
  - Kotlin, Groovy and other languages' files: the same listing and the same rules. **Fixed:** a search for `ÉKt`, the class of `É.kt`'s
    functions, missed that file when its name is decomposed, and so did the look for the file called by a name.
  - A request's URI in the other spelling: never a wrong answer, but no answer (`NotInGeneration`) and a rescan each time: IDX-65.
- **Reuse considered:** `unicode-normalization` 0.1.26, taken: one crate more, no build script, and its one dependency (`tinyvec`) was in the
  lock file. `icu_normalizer` 2.4.0 not: it brings `icu_collections`, `icu_normalizer_data`, `icu_provider`, `zerovec` and what those need, for the same
  tables. Nothing in the lock file composes.
- **Seen on a Mac, Apple Git 2.54.0 (2026-12-29):**
  - A directory made as `a`, circumflex, dot below is `â`, dot below in Git's list, as Apple's table says, and not Unicode's `ậ`.
  - In a tree where it is made as `â`, dot below, a rule that names it so shows its files again, and `ls-files` gives the list that
    `tests/ignores.rs::should_hide_nothing_below_a_directory_when_what_git_makes_of_its_name_is_not_known` expects, with `core.precomposeUnicode` on and off and `core.ignoreCase` on and off.
  - That test itself failed there, by its own making: it put two repositories in directories of those two spellings, which are one directory on
    APFS, and the second `git add --all --force` tracked the first one's files. Each has a plain name of its own now; jfl's rule did not change.
- **Left:**
  - Step 1's lists, by the kit, have not been made on a Mac.
  - **Newer macOS may use another table** than libiconv-61's, the newest found: its `iconv` may be another program since about macOS 14
    (from memory, not checked). The rule knows only names on which tables should agree, so it is expected to hold; step 5 of the kit's scenario tries it.
  - The languages above that are a gap: a source file with a Hindi or Thai name on its path keeps its whole view from `complete` on a Mac.
  - A file that is ignored, tracked under two spellings at once and on the disk once is in the view twice, as with case.
- **Accept:**
  - [ ] step 1's lists, by count, in this card, with the macOS and Git versions
  - [ ] on that Mac no file that Git shows is missing from a complete answer, and none is there twice
  - [x] the matching's tests run on Linux too, over names in both forms with the setting as a parameter
  - [ ] one on APFS in `macos.yml`: written (`m1_gate.rs::should_answer_with_what_git_shows_when_names_have_their_accents_by_themselves`,
    which on Linux expects the bytes compared), **not run on a Mac**, since that workflow is switched off
- **Impact:** `complete=true` holds on macOS for accented file and directory names.

#### IDX-65: A request that spells its file otherwise than the disk is answered
- **Depends on:** IDX-46. **Model:** standard. **Size:** S. **Parallel with:** any that leaves `view_service.rs` alone.
- **Cites:** plan §2.3, §4.1; ADR 0014; IDX-43, IDX-46.
- **Why:** a Mac's disk finds `plain.java` under `Plain.java`, and a name in either Unicode spelling under the other. A view holds the disk's
  spelling, so a request with another is refused (`NotInGeneration`), and costs a rescan each time, since its path is one
  no listing has. Nothing wrong comes of it. By reading: an unsaved document opened under the other spelling is likely
  not matched with its file either; to be checked first.
- **Do:** where the view has no file at the request's path and one with the same key (`NameRules::key`), the same inode and one name, answer for
  that file, under the disk's spelling. The same for an open document.
- **Not on Linux:** there the two are two files, and the setting is off.
- **Reuse considered:** `drop_other_spellings` compares the same way.
- **Accept:**
  - [ ] a request in another case or spelling is answered as one in the disk's, over a fake disk that finds both (`tests/view_service.rs`)
  - [ ] no listing for a second such request with nothing changed
  - [ ] a case or a spelling that is another file on the disk is never answered for
- **Impact:** an agent that types an accented path on a Mac gets an answer.

#### IDX-47: One take of a hint ends while directories keep appearing
- **Depends on:** IDX-28, IDX-45, LSP-06 (after M1). **Model:** deep. **Size:** S. **Parallel with:** any that leaves the fs adapter's
  watch alone.
- **Cites:** plan §4.3, §5; ADR 0037; IDX-45's review, L4.
- **Why:** a take (`try_next`, `take` in `crates/jfl-adapter-fs/src/watch.rs`) first watches every new directory, then looks again,
  until none is pending. Directories made as fast as they are watched keep one take going for as long as the churn lasts. Older than
  IDX-45. Nothing wrong comes of it, only a wait: in the real daemon with two processes churning one tree, the longest ask was 261 ms (375 before
  IDX-45). IDX-28 moved the work off the runtime's thread and does not bound it.
- **What:** a take that has done a bounded amount hands out what it has and says that directories are still unwatched, which `uncovered`
  already makes incomplete. If that changes when a hint is handed out, the model first (ADR 0007).
- **Reuse considered:** at intake.
- **Accept:**
  - [ ] a test in which each settle finds a new directory, and one take still ends, with that directory named as uncovered
  - [ ] a quiet tree becomes complete again with no further change
  - [ ] the longest ask under churn, before and after; the first answer no slower
- **Impact:** speed, under a build or a checkout that makes many directories.

#### IDX-34: `complete` in a repository that also has other JVM languages
- **Depends on:** IDX-16, LSP-06. **Straight after M1, before IDX-13** (orchestrator, 2026-12-22), so that the CLI's last
  line and goldens are written once. **Model:** deep. **Size:** L, in three commits (below). **Parallel with:** the memory lane:
  the plan keeps out of `FileSummary` and the store, which IDX-23 and IDX-36 change.
- **Cites:** plan §1.4, §2.1, §4, §10.2; ver §7.4; ADR 0007, ADR 0014, ADR 0031; `doc/eval/m1.md`.
- **Why:** one file of another JVM language anywhere in a view makes the reference counts of every declaration
  incomplete for good (IDX-16). None of the probe's 160 answers on junit-framework or on spring-framework was `complete`,
  so the word tells an agent nothing.
- **It opens one of two locks.** The other is the annotation-processor rule (IDX-11), which holds spring-framework and
  elasticsearch at zero. **That half waits for the owner's word** ("For the checkpoint", the generated-code
  premise) and is not this card's; without it this card gives `complete` back on junit-framework only. **With it, spring-framework still
  gains nothing**: its 13 AspectJ files count for every target (below; IDX-48).
- **The rule: read these files as text, and count for a target only those that could name it.** For a file and a target: **no**; **named**
  (each token a `possible`); or **may** (it cannot be excluded or located, so the reason stays, counting such files).
  Each line gives the case that breaks the narrower rule; *(run)* means it was run with that language's own compiler or container
  (Kotlin 2.3, Groovy 2.5, 4 and 6, Scala 2.13, Clojure 1.12, Jasper 11, BeanShell 2.0b5), 2026-12-23.
  - **Any target: its name as a token anywhere,** strings and comments included: Groovy's `b."foo"()` and `b./foo/()` *(run)*. A token is a
    maximal run of ASCII letters, digits and `_`, so `$foo`, `` `foo` `` and `foo-bar` hold `foo`; it adds hits only.
  - **`getX`, `setX`, `isX`: also `x`, in any case.** Kotlin's `b.url` calls `getURL`, and Groovy's `b.away` calls `getaway`, with no upper case after the
    prefix; the same from JSP's `${b['URL']}`, BeanShell's `b{"active"}` and Clojure's `(:URL (bean b))` *(run)*.
  - **`setX`: also `isX`.** Kotlin's `b.isActive = false` calls `setActive` *(run)*.
  - **`setX`: may, for a JSP file with `property="*"`:** `<jsp:setProperty property="*">` calls the setters by request parameter *(run)*.
  - **A constructor: its type's name; and may, once a Kotlin or Scala file holds that name with `typealias` or `type`.** `typealias D = Dim` in one file lets
    another call the constructor as `D(3, 4)`, with no `Dim` in it; Scala the same *(run)*. The place in the alias's own file is no call, so
    listing it does not lift the reason. The same for a type, and for Scala's `export`.
  - **Any target: may, once its name is followed by `as` or `=>`** in Kotlin, Groovy, GSP or Scala: an import that renames puts the uses of its own file under
    another name. A cast and a Scala function of one parameter look the same and count too.
  - **A constructor: may, for a file that also holds `super`:** `class D : Dim { constructor() : super(3, 4) }`.
  - **A constructor: may, for every Groovy source file** (and GSP). `b.dim = [1, 2]` calls `Dim(int, int)`, with no `Dim` in the file *(run)*. IDX-48 narrows it.
  - **A name with `_`: also its parts joined by `-` in Clojure,** whose `(.foo-bar b)` calls `foo_bar` *(run)*; may when a file holds
    every part, and for a name with a munged word (`_QMARK_`).
  - **`addXListener`: may, for Groovy.** `model.actionPerformed = {…}` calls `addActionListener` *(run)*.
  - **A name that is an operator or a convention of the file's language: may.** Kotlin's `plus`, `get`, `set`, `invoke`, `contains`, `compareTo`,
    `iterator`, `next`, `componentN` and the rest of its table; Groovy's `call`, `getAt`, `putAt`, `leftShift`, `asType`, `asBoolean`, `isCase` and its table,
    **and `get` and `set`**, since `b.nothing` calls `get(String)` *(run)*; Scala's `apply`, `update`, `unapply`, `foreach`, `map`, `flatMap`, `withFilter`; Xtend's
    `operator_…`. The whole lists are in the code, each from the compiler of every version still shipped, which it names: Groovy 6 has twelve methods more
    than 5, `x += y` calling `plusAssign` *(run)*.
  - **`_foo`: also `foo`, in Xtend.** `def dispatch foo(…)` in a subclass calls the Java `_foo` *(run)*.
  - **A member: may, for a file with a word that has code generated over another class's members.** Groovy: of the 70 annotations its own sources mark as
    transforms (2.5.23, 4.0.28, 6.0.2), 19 generate no call of a member the file does not name, whatever their attributes, read in their source and run where they can be; the code names them, and each of the other 51 counts,
    whatever it is known to call: `@ListenerList` calls `happened()` of the listener, `@Bindable` the superclass's `firePropertyChange`, `@Vetoable`, `@AutoClone` and `@Delegate` the like,
    `@Immutable` a Java superclass's getters, and on 2.5 `@ToString`, `@Canonical`, `@Sortable` and `@Builder` its accessors *(run, but `@Delegate`)*. Two lists of harmless ones made by judging what a transform does were wrong, and
    a third over attributes (`@Log4j2(staticLocation=true)`, a method named by a constant in `@OperatorRename`, `extensions` of `@CompileStatic`, whose word counts), so one that generates or wraps a method's body counts. Grails' own count in a GSP. Scala 3's `export` *(run)*, Xtend's
    `@Delegate`, Kotlin's `@Parcelize` *(documentation)*, Clojure's `proxy` and `:extends`.
  - **`close`: may, for Clojure:** `with-open` calls it *(run)*, the one macro of clojure.core that calls a fixed method of the caller's own object.
  - **A file whose tokens may be hidden: may, for every target. An allowlist:** what is known to leave names as they are written, and anything else hides
    them. The first form of this rule listed the spellings that hide one, and its review ran five it had not. Known are:
    - text that is UTF-8, read whole, with no control character but the white space and none that Java drops from an identifier (`fo\u00ADo`), and with no letter
      whose other case is ASCII: `b.ſize` calls `getSize` in BeanShell and Xtend *(run)*;
    - a backslash in Kotlin, which has no escape outside literals; in the others, before one of `b f n r s t`, `d w B D S W`, a punctuation mark or a blank, and before any letter but `u` in Groovy and
      BeanShell (PREC-10); `\uXXXX` of
      a character that is no name's; and at a line's end after a blank or a punctuation mark. Not: `b.f\u006fo()`, `"\146oo"`, a continuation inside a
      name, two of them in a row, BeanShell's `b{"\143ode"}` *(each run)*;
    - in JSP, a reference to a character that is no name's, an XML declaration at the start, a CDATA section or a comment with no text beside it, the DTDs of
      HTML and the entities of theirs that are punctuation. Not: `f&#111;o()`, `fo&#xAD;o()`, `fo<![CDATA[o]]>()`, `fo<?x y?>o()` *(each run; the second is for a container that compiles with javac)*.
    A target whose own name is not ASCII or holds `$`: may.
  - **An AspectJ file: may, for every target.** Not only since pointcuts match by pattern: `declare parents` and inter-type members change what
    **Java** names bind to, so a use in Java could be ruled out by a proof the aspect has made wrong (IDX-16 decided the same for proved definitions).
  - **A private member:** Groovy reads one and calls one, and so does BeanShell *(run)*; Kotlin and Clojure refuse *(run)*. Each other
    language is run before it is trusted to refuse, or is read as Groovy. **Run for S1:** Scala 2.13 and 3.3, Xtend 2.38, JSP (Jasper 11, scriptlet and EL) and jte 3.1
    refuse; GSP (Grails 6.2) and a `privileged` aspect (AspectJ 1.9) reach one.
  - **Implementations:** complete when no such file names the target or a subtype found, and none may. With one, **the reason stays and no place is
    listed** (decided at the last review: 63 to 221 hits for `BeanFactory`, mostly plain mentions, in an answer that is incomplete anyway): a Kotlin subtype's
    own subtypes need not name the target, and references of the type give the places.
  - A type used without being named, by inference, needs no rule: in Java that is not a reference either.
- **Gradle's own scripts are not such files** (`*.gradle` and `*.gradle.kts`: `build.gradle`, `settings.gradle`, script plugins), or the constructor rule alone
  would hold for nearly every Gradle repository. IDX-16's treatment stays: they count only for a target in build logic (`buildSrc`, an included build). **The premise:** a script compiles
  against the build's classpath, not against the project it builds, so it cannot name a project's class. Its known hole is IDX-16's
  (plan §2.1): build logic that compiles sources from elsewhere. Pinned by `jfl-composition`'s
  `tests/definitions/references.rs::should_count_build_scripts_and_build_src_only_for_build_logic_when_a_view_has_them`. **A script below a `src` directory is a source**
  and counts as Groovy or Kotlin for every target: Gradle compiles a precompiled script plugin with its project's classes, whatever its name *(run for Groovy;
  the source of 8.14.3 read for both)*.
- **Premises, to be written in plan §2.1 when this is built:** names computed at run time (Groovy's `obj."$name"()`,
  Clojure's `bean`, reflection); Kotlin's delegation (`by`), whose forwarders name no method; a file behind a link; a lambda that
  implements an interface, unnamed in Java too; names in tag library descriptors, XML and files a page includes under another extension; languages outside the allowlist.
- **Where the files live** (accepted 2026-12-23): entries of the view registry beside the Java ones, so stat, pin, late reads, settling and rescans
  apply unchanged; a summary variant that holds the tokens in memory only, shared by content between worktrees. Nothing on disk unless the
  cold index says otherwise: a restarted daemon reads them again before any `complete`. No change of `views.qnt` by reading: the model's paths are files of no
  language. A new transition or input stops the work (ADR 0007). A tracked file of these languages behind a link, or deleted, then has no entry and no longer
  counts (IDX-39's Open).
- **What it can free, at most** (2026-12-23, corrected; the first table, by a regular expression that knew no AspectJ rule, gave 85 to
  97 % of types and 69 to 83 % of methods):

  | | junit-framework | spring-framework | elasticsearch |
  |:--|--:|--:|--:|
  | files of other languages, build scripts apart | 164 | 436 | 123 |
  | types that no such file names | 86 % | 0 % | 99 % |
  | methods that no such file names | 67 % | 0 % | 85 % |
  | methods that some name, listed as `possible` (S2) | 32 % | 0 % | 13 % |
  | methods that keep the reason | 0.7 % | 100 % | 1.6 % |

  Ceilings: other reasons may still withhold `complete`. A script outside the repository applied the rule to the tracked files, for 4,000 types and 4,000 methods drawn
  from the declarations a regular expression finds; constructors are not in it.
- **Three commits:** **S0** the share of `complete` as a metric, the differential against `rg`, this card and the owner's page corrected. **S1** the
  files read, kept fresh, and the whole rule, with the files that name a target still only counted. **S2** those places as `possible` references, their
  order, the goldens, plan §2.1 and the plugin's skill. S1 and S2 land after the M1 checkpoint.
- **S0 done** (2026-12-23): `just bench-complete`, `doc/bench/README.md`, "The share of `complete`". Before: no references answer complete on small or medium; no miss.
- **S1 done** (2026-12-23): the files are read and kept fresh, and the whole rule holds. On small 350 of 400 types, 250 methods, 0 constructors and 313 fields
  have a complete references answer, from none; medium stays at none (AspectJ, processors). The names are kept whole, as text and in memory: **no hash that could
  collide and no cut-off**, so neither can hide a name; a file that cannot be read as names counts for every target, which can only cost a `complete`. No change of `views.qnt`: no new
  transition or input. Its independent review ran programs the first form missed; each is a case of the fixtures now. Numbers and costs: `doc/bench/README.md`.
- **S2 done** (2026-12-23): each place that names a target is a `possible` hit, and only a file that may use it unnamed is still a reason. On small 395 of 400
  types, 335 methods and 357 fields have a complete references answer (S1: 350, 250, 313); implementations are as after S1. Hover counts the places from
  memory. **Order and cap:** they rank after every Java candidate, so a list an LSP client gets cut never loses a Java one to a comment in Kotlin. The cap is
  references' own 20,000; the most seen is 783. A hostile file costs one pass over its text and one over its places (two in Clojure), and the deadline is read at each. Costs: `doc/bench/README.md`.
- **The field-test kit followed** (2026-12-23): its probe asked a definition from places in Kotlin files, which is refused, and never looked for a
  name in them under `complete`; `SCENARIOS.md` and the README said that such files are not read. On junit-framework 149 of 149 `complete` answers
  hold every place in Java and in the other languages (one run, 150 types). No stage ran the kit's tests, so S2 broke one unseen; `integration-tests` does now.
- **Weighed, not first:** by module (a file counts only for targets its module sees) needs the project model (PROJ-02) and
  narrows this later. Indexing Kotlin is a DEC-02 question.
- **Reuse considered:** the summaries' name sets and their prefilter; the cap and the proximity order for noisy property names;
  a names-only indexer behind IDX-17's seam, which would put a token set into `FileSummary`, the store's format and every table that walks summaries;
  tree-sitter-kotlin, which indexing Kotlin would need.
- **Accept:**
  - [x] the rule written with the case that breaks each narrower one, before the code
  - [x] a differential test over mixed fixtures, for every allowlisted language: no `complete=true` that leaves out a file which uses the target, each way of naming above included (`tests/definitions/other_languages.rs`, and `other_names.rs`'s unit tests for the whole tables; the expected answers come from the runs above, no such compiler is in the gate)
  - [x] a differential against `rg` on small and medium: each file of another language that holds the target's name is in the answer, or the answer is incomplete (S0 built it: `just bench-complete`, 0 missed, and misses when planted; S1: 0 missed on both, 2,935 when planted; S2: 0 missed, 2,935 files listed on small and 3,323 on medium)
  - [x] the change fuzzer edits, adds, renames and deletes such files, in both modes and across linked worktrees; the oracle finds no wrong `complete=true` (Kotlin files; 420 seeds beside the gate's fixed ones; three planted defects found)
  - [x] a restarted daemon answers `complete` only after it has read them again (the view service started again over its store: `tests/view_service.rs::should_count_an_unread_file_of_another_language_when_the_open_defers_it`)
  - [ ] **the share of `complete` answers on small and medium is a metric of the bench report** (reported, not gating), before and after; IDX-15's gate reports it (S0 to S2: `just bench-complete`, before and after each; **open:** `bench.yml` does not run it)
  - [x] the cold index's cost (S1: within the noise) and a hit's cost (S2: at most 6 ms for the places of 90 files) measured; plan §1.7's rows still within budget
  - [x] plan §2.1 names the premises (S1)
  - [x] the plugin's skill says what the new `possible` results are
  - [x] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects (S2 against the commit before S1: `references` +4.7 % instructions, every other gating one within 1.4 %; `doc/bench/README.md`)
  - [ ] its correctness tests also run against the real-corpus cases that apply (BENCH-05, not built)
- **Impact:** completeness of references and hover's counts; new `possible` results; the scan reads more files.

#### IDX-49: A directory in the place of a file of its name is read
- **Depends on:** IDX-39, LSP-06. **Model:** deep. **Size:** S. **Parallel with:** any that leaves the view service's hints alone.
- **Cites:** plan §4.3; ADR 0007, ADR 0014; ver §7.4; IDX-34's review, H7.
- **Why:** `rm k/A.java; mkdir k/A.java`, then `k/A.java/X.java` written: the hint names a path the view holds, so it was a file event, the entry
  became absent, nothing listed the directory, and an answer said `complete` without the uses in `X.java`, at once and at rest.
- **As built (2026-12-23):** a build with no listing that finds a held file gone asks what is there now, and asks for a rescan when something is. It costs one batch of
  stats when files were deleted and nothing otherwise. A file Git still tracks at the directory's name is stat'ed by each request (no event tells of it): that directory is no change any more,
  or every request would rescan.
- **Model:** no change of `views.qnt`: the rescan is the Git event it has, delivered after a publish as for a path the view does not admit.
- **Reuse considered:** none needed.
- **Accept:**
  - [x] through the view service, read or deferred, tracked or not: `tests/view_service.rs::should_read_the_files_below_when_a_directory_takes_a_file_s_name`
  - [x] with a real daemon: `tests/daemon.rs::should_never_miss_a_use_under_complete_when_a_directory_takes_a_file_s_name`
  - [x] the change among the fuzzer's (`FileToDir`), and both tests and the fuzzer's fixed seeds fail without the fix
- **Impact:** `complete`.

#### IDX-50: A view with thousands of tracked files missing, or directories in their place
- **Depends on:** IDX-34, IDX-49 (after M1). **Model:** deep. **Size:** S. **Parallel with:** any that leaves the view service's hints alone.
- **Cites:** plan §1.7, §4.3; ADR 0014, ADR 0031; IDX-34's second review.
- **Why:** two costs of files no event tells of, both older than IDX-34 and both safe.
  - **More than 4,096 tracked Java files missing: no answer is ever `complete`** (`UNHEARD_CAP`, `view_service.rs`). A sparse checkout of a large repository
    stays so for good: with 12,000 files left out hover says `incomplete` at rest and after a restart; with 4,000 it is `complete`.
  - **A directory in the place of a tracked file costs one stat of its own at every request,** since the batch does not say what it found
    (`ViewService::untold`). With 4,000 of them hover's p50 goes from 1.9 to 178 ms; 4,000 missing files cost nothing to see (6 ms).
- **Candidates:** Git's skip-worktree bit, which says a sparse checkout left the file out on purpose; a batch stat that tells a directory from a file; asking per
  directory, since a missing directory answers for all its files.
- **Reuse considered:** `stat_batches`, the index reader's entries, the watch on parent directories.
- **Accept:**
  - [ ] a sparse checkout with more than the cap left out answers `complete` at rest, and a file that comes back is read before any `complete`
  - [ ] 4,000 directories in the place of tracked files cost hover no more than 4,000 missing files do, measured
  - [ ] the change fuzzer still finds no wrong `complete`
- **Impact:** completeness and hover latency in sparse checkouts.

#### IDX-56: Views are indexed while questions keep coming
- **Depends on:** LSP-06. **Model:** deep. **Size:** S. **Parallel with:** any that leaves `daemon/run.rs` alone.
- **Cites:** plan §2.7, §4, §5.2; ADR 0007, ADR 0031.
- **Why:** the first field test, 2026-12-23. The serve loop took a slice of a settle only when nothing else was ready. With several agents
  asking at once a question is always ready, so views stayed partly indexed for as long as they asked, and every
  answer with them. When slices did run, they went to the first view by path, not to the one somebody waited for.
- One step of the background work follows a question answered (never a notification or a new connection). The settle takes
  the view asked about last. **The bound:** a question that had waited for a second is followed by no step, unless none has run for two.
- **Weighed:** a step after every question with no bound (nine clients' first questions then pass `jfl lsp`'s 8 s); a loop of its own for the
  settle (the service takes `&mut self`: IDX-44's step 2).
- **Reuse considered:** `Service::background`, as it is.
- **Accept:**
  - [x] with a question always waiting, a view still becomes whole: `crates/jfl-composition/tests/daemon.rs::should_index_the_view_when_a_question_is_always_waiting`
  - [x] the view asked about last first: `crates/jfl-application/tests/view_service.rs::should_read_a_slice_of_the_view_asked_about_last_when_two_have_deferred_files`
  - [x] the wait it adds is bounded: `daemon::run::tests::should_hold_a_step_back_when_questions_wait_long_and_the_work_is_not_starved`
  - [x] 1, 3 and 9 worktrees of large before and after: `doc/bench/README.md`, "Several worktrees asked at once"
- **Impact:** how soon answers are whole with several worktrees. No protocol change, no model change (`doc/formal-models.md`, "When a slice comes, and of which view").

#### IDX-60: Files another process only reads send the watch no event
- **Depends on:** DEP-07. **Model:** standard. **Size:** S. **Parallel with:** any that leaves the fs adapter's watch alone.
- **Cites:** plan §1.7, §4.3; ADR 0031; DEP-07; `doc/formal-models.md` (the views model's events).
- **Why:** the watch asks the kernel for every open (`EVENT_KINDS`, `crates/jfl-adapter-fs/src/watch.rs`) and drops each one. The mask is ours:
  DEP-07 named the kinds `notify` 8 had asked for, which are also `notify` 9's default, for the sake of the close after writing. So each `rg`, build or
  `git status` beside a daemon, and each file the daemon reads itself, wakes the watcher's thread for nothing.
- **Measured (2026-12-24, Linux, 4 vCPU, other builds running; a release daemon on a private copy, a hover four times a second; counted in the watch's
  handler; the kernel's queue holds 16,384 events):**

  | | events | of them opens | overflows, listings again |
  |:--|--:|--:|--:|
  | the daemon opens small / medium | 7,177 / 34,445 | 7,161 / 34,409 | 0 |
  | `rg` over the `.java` files once, small / medium | 3,411 / 14,892 | 3,402 / 14,883 | 0 |
  | the same 20 times | 67,890 / 297,528 | 67,875 / 297,504 | 0 |
  | eight at once, 20 times each | 542,745 / 2,379,792 | 542,709 / 2,379,570 | 0 |
  | eight at once, the daemon on one CPU with eight busy processes, medium | 594,877 | 594,844 | 0 |
  | the daemon stopped (`SIGSTOP`) while one `rg` reads medium twice | 27,608 | 27,601 | 1 |
  | **without opens:** opening medium / eight at once, 20 times each / stopped | 57 / 117 / 6 | 0 | 0 |

  - **At normal speed reading never overflowed the queue.** The deepest seen, sampled every half a millisecond, was 89 kB: at most 2,800 events, under a fifth of it. So this costs CPU, not listings.
  - **A daemon that does not run for a while does overflow** (stopped, a suspended container, callgrind): two reads of medium are enough. The answer stays
    right: the view is listed and every watch registered again.
- **The watch's thread beside a release daemon on medium** (2026-12-24; its voluntary context switches and CPU time, two runs each, other builds running):

  | | wakes before | after | CPU before | after |
  |:--|--:|--:|--:|--:|
  | the daemon opens | 6,374 and 7,855 | 22 and 23 | 0.21 s | 0.01 to 0.02 s |
  | eight `rg` over the `.java` files at once, 20 times each | 228,445 and 260,574 | 52 and 53 | 10.5 and 11.7 s | 0.00 s |

  The other wakes are the cookies of the hovers asked meanwhile. Over the `jfl-instructions` program the thread runs 62 M instructions for 188 M.
- **What:** `EVENT_KINDS` becomes `CORE | ACCESS_CLOSE`, on inotify the same mask without `IN_OPEN`.
- **macOS:** FSEvents has no event for an open and takes no mask; `notify` filters what it delivers by the kinds, so nothing changes there. Not run.
- **The model stays as it is:** neither `formal/views.qnt` (an event is a file's or Git metadata's change, or a request's cookie) nor its driver names an open.
- **Nothing the views model needs is lost.** Its events come from creations, deletions, moves, writes, changes of metadata and the close after
  writing, all still asked for. The handler returns on an open before it reads anything of it, and `notify` 9.0.0's own bookkeeping of watches does not use it.
  The fs adapter's suites, the watch's contract suite among them, passed in a scratch copy without opens, but for the test that pins the mask.
- **Reuse considered:** `notify`'s event kinds; no new dependency.
- **Accept:**
  - [x] the mask has no open, and still the close after writing: `watch::tests::should_ask_the_backend_for_the_close_after_writing_when_a_watch_starts`
  - [x] a real watch hands its handler nothing when a file is only read, and the write after it: `watch::tests::inotify::should_hand_over_nothing_when_a_file_is_only_read`, red with the old mask
  - [x] every event the model needs still arrives from the real inotify, each at a path of its own, and for each kind taken out of the mask the test names the changes lost:
    `watch::tests::inotify::should_hint_each_change_when_it_is_the_only_event_at_its_path`; and the kernel's overflow, forced without root: `::should_report_an_overflow_when_the_kernels_queue_is_full`
  - [x] the watch contract suite, the mount tests, the views driver and the change fuzzer (40 seeds): nothing wrong
  - [x] the thread's wakes and instructions, above; of the first table only its last row was counted without opens
- **Impact:** the daemon's CPU while agents search and build beside it. No protocol change, no model change.

#### IDX-63: What ignore files hide does not depend on which thread reads them
- **Depends on:** IDX-41. **Model:** deep. **Size:** S. **Parallel with:** any that leaves the fs adapter's walk alone.
- **Cites:** plan §4.2, §11; IDX-41.
- **Why:** `should_hide_nothing_below_when_nested_gitignores_are_together_more_than_is_held_at_once` failed 45 of 1,000 runs with the default threads, and none of 1,000 with one. **The product was wrong, not the test alone: one tree could give two listings.** A walk holds the rules of at most
  512 KiB of ignore files, and that counted whatever any thread held: the directory it had just left, and directories beside. With more than that held at once, a file with room in one walk had none in the next. Then nothing was hidden below it:
  files Git ignores were listed and indexed, and the daemon warned (`ignore_rules_unknown`), or not. Never a file too few, so no wrong `complete`. The longest ignore file of the bench corpus is 2.2 KiB, so no real tree is known to come near.
- **What:** a directory's own rules and those above it have to fit, which the tree alone decides. A thread lets go of its last directory's rules before it reads the next one's. If rules that have to fit find no room all the same, because other
  threads hold theirs, the listing is made again by one thread, which never holds more than one directory's and those above. The bound on memory stays 512 KiB.
- **What changes for a tree over the bound,** by the old test's own: `d`, `d/d`, `d/d/d` and `d/d/d/d`, each with a `.gitignore` of 200 KiB. The first two make 400 KiB. The third would make 600, so it does not fit and nothing is hidden below it, as before.
  **The fourth does not fit now either, and `d/d/d/d/X.java` is listed:** the 400 KiB above still count, since a directory beside `d/d/d` may need them. Before, they were let go when nothing happened to need them any more, and then the fourth fitted.
  One ignored file more, never one less, and the tree alone says which.
- **The second listing** is made at most once, by one thread, which holds only what has to fit and so cannot ask for a third. A listing has never had a deadline or been cancelled: it is one job on the blocking pool that runs to its end, and so does this
  one, inside the same job. It costs a whole listing by one thread on top of the first: a copy of medium with 200 KiB of comments added to the ignore file of each of
  its 22 `spring-` modules takes 112 and 123 ms on 4 threads, walked twice every time, and 35 and 42 ms without them, never walked twice (medians of 40, two runs, warm, 4 vCPU, another lane at work). Only a tree with more than 512 KiB of ignore files can pay it, since less can never be too much together; the corpus's repositories pay one relaxed load.
- **Reuse considered:** `list_on`'s device hook as the seam that holds two threads in place; no new dependency.
- **Accept:**
  - [x] the cause, with the rules of a directory above held as by a thread still in it: `rules::tests::should_decide_the_same_when_another_thread_is_still_in_a_directory_above`
  - [x] two directories side by side, by one thread and with both held at once: `tests/ignores.rs::should_apply_the_rules_of_two_directories_when_one_thread_goes_from_one_to_the_other`, `…::should_apply_the_rules_of_two_directories_when_threads_hold_both_at_once`
  - [x] each of the three red on the old code every time; the old test, with the list above and a short fifth file that still fits, green 1,000 times, and red without the bound
- **Impact:** none on a tree whose ignore files are of any usual size; a second walk for one past the bound.

#### IDX-51: Many hits on one long line of non-ASCII text
- **Depends on:** IDX-34 (after M1). **Model:** standard. **Size:** S. **Parallel with:** any that leaves the references query alone.
- **Cites:** plan §1.7, §11; IDX-34's last review.
- **Why:** `LineIndex::range` counts a column from its line's start, over the characters that are not ASCII, so many sites on one such line cost the product of the two. A Java file
  with one line of 0.5 MB and 5,400 to 5,900 calls on it takes 0.7 to 2.2 s, and another client's hover waits almost as long; 8 MB gives neither an answer within 8 s. It is older than IDX-34, which sweeps the
  files of other languages instead (`LineIndex::sweep`).
- **Candidates:** the same sweep where references, definitions' candidates and diagnostics convert the sites of a Java file, each in offset order there.
- **Reuse considered:** `Sweep`; a column index every so many characters, which also serves calls in no order, at a cost in memory.
- **Accept:**
  - [ ] references in a Java file of the largest size, one line, half of it not ASCII, end within a small multiple of the same file in ASCII
  - [ ] no position changes: the property of the sweep holds, and every golden
- **Impact:** hostile and generated files; nothing measurable on the bench corpus.

#### IDX-52: Generated code is said beside the answer, and withholds `complete` only where it may use the target
- **Depends on:** IDX-34, LSP-06. **Model:** deep. **Size:** M. **Parallel with:** any that leaves the queries' completeness and the envelope alone.
- **Cites:** plan §2.1, §2.2, §6.6; ADR 0014, ADR 0043; IDX-11.
- **Why:** one file that imports from a known annotation processor made every references and implementations answer of the view incomplete. The owner decided
  that `complete` covers the view's files (ADR 0043). What generated code may do is said beside the answer, and must not read as "unused, so delete it".
- **The statement** (`not_covered`, a new optional member of the envelope and of hover's counts, protocol 1.7): `generated code is not searched (N files use annotation
  processors): none found does not mean unused`. It is on every references and implementations answer of a view with such a file, whether complete or not, unless the
  answer already gives generated code as a reason, or generated code cannot reach the target (below). A benchmark's harness is no such file: its code uses only what that file declares, so it is
  counted for the guard and says nothing beside another file's target.
  - **An older proxy** would drop the member and still pass `complete: true` on. So the daemon gives a peer below 1.7 the statement as a reason, with `complete: false`, which is
    what it said before. **An older daemon** sends no member and withholds `complete` itself.
- **The guard:** whatever is not shown to be harmless counts as able to use the target. `complete` stays false, with the reason it had (`GeneratedSourcesUnknown`), when
  1. **the target's file uses a known processor**: an import from one of its packages, an annotation named qualified anywhere in it, any annotation in a file of the processor's own package, or an
     annotation type of the project that itself carries one of these, through however many such types (a `@Service` that is a `@Singleton`; by simple name, and not every annotation type of a file with a
     processor, which would take 3,228 files of spring-framework instead of 5). The file is the wide reading of "the target or a type around it is annotated",
     and needs nothing new. **So does a type below one with an annotation that may be `@Inherited`**, by name and however far, itself included: Micronaut writes a definition for a class
     below a composed one, JMH a harness for each class below an abstract benchmark. Every annotation on the list passes itself on but those of five packages that were read (`processors::PASS_ON_NONE`), and an annotation of the project's own when it is
     `@Inherited` or carries one that may be passed on. **It holds for a private member too**: Lombok writes no file of its own, it rewrites this one. **Lombok is not narrowed** to fields, constructors and annotated methods, though most of what it writes uses only those: the `equals`, `hashCode` and `toString` it
     writes call a getter written by hand (unless `doNotUseGetters`), and `@Builder.ObtainVia(method = "…")` names a method in a string, which a summary does not hold. So an
     ordinary method of such a class can have a hidden use, and no rule on what a summary holds tells which;
  2. **the target is a member of a type such a file names**, or of a supertype of one by name, however far up: a constructor
     parameter's type, a mapper's bean, `Vehicle.getWheels` when a mapper names `Car`. **The types nested in one of these are reached too:** `@SuperBuilder` extends the
     superclass's `BaseBuilder` and calls its members, though the file names the superclass alone (compiled and read back). MapStruct goes on from a bean to every type the bean's file names (its members' types, the type arguments
     of its supertype, a type parameter's bound), since it maps a bean inside a bean with no word of it in the source; Room does so too, for a row's own type (run); so does Immutables, whose builders call an attribute's own builder (from its documentation, not run). For every processor that would guard 99 of 400 methods of spring-framework instead of 31 (before rule 3), for code that Jakarta Persistence and
     `javax.inject` do not generate;
  3. the target is **a method called through one of those**: a supertype of its type, or of any type below its type, declares a method of its name, and 1 or 2 holds for that supertype. The second is a
     type below that lends the method (IDX-53's shape). By name: a type below that declares the method again counts all the same;
  4. **code put into a file calls it with neither its name nor its type written there**: `@Cleanup var r = open()` closes whatever `open` returns, and `@Cleanup("free")` calls `free()`, so while a
     file uses it every method that can be called with no argument counts; `@Locked.Read("rw")` calls `lock()` on whatever the field's `readLock()` returns, so it counts the same; `@CustomLog` calls the
     static method that `lombok.config` names, so every static method and every type does. `processors::LOMBOK_FEATURES` lists every public type of **Lombok 1.18.38** (compared with its published jar on
     2026-12-24; `ConfigurationKeys`, which no source uses, is left out and so counts as anything) with what its code may call; one that is not on it may call anything;
  5. the target is a constant of **an enum that a benchmark names**: a `@Param` with no value runs each;
  6. for implementations, **the target or a type found below it is in a file that uses one, or 2 holds for it**: a processor may write a subclass (a mapper's, `@AutoFactory(implementing = X.class)`).
     **So does a method that Lombok may write into a class above a found type,** which the found type then has as its own (`class Q extends P implements Shape {}`, `@Getter` on `P`'s field): an accessor named for one
     of that class's fields, with any prefix that a setting gives it and in any case (a field whose name is not all ASCII counts for every method), `equals`, `hashCode` and `toString`; any method where the class's file uses `@Delegate` or a builder; and **a supertype above a found type that no file of the view declares**, whatever its
     name and however it is reached (`extends P.PBuilder`, `extends PImpl`), unless it is proved to come from the JDK. Such programs were compiled and run. A `final` type, an enum, a record and a `final`, `static` or `private` method have neither the reason nor the statement; a private nested type only has the reason, for its own file.
- **A Kotlin, Groovy or other JVM language's file** counts by its words: it uses a processor when it writes every segment of its package's name, or the name of an annotation type that carries
  one. A build script does not: it names a processor as a dependency. Of a Kotlin file only the words outside its comments count (`kotlin_comments.rs`: its lexer's rules, and where the text leaves a doubt every word counts); strings,
  templates, infix calls and quoted names all do. **What lies behind a type such a file declares** is in no table, so when generated code comes to a name, each of these files that may declare a type of it
  is followed: to every name in its headers (IDX-54's bit), and for a processor that goes on from bean to bean to every word. A file declares a name where it stands behind `class` or a word like it, or is the file's own (a
  Groovy script's class); of a language without a list, and of a Groovy file with a `\u`, every word is taken for one. **A `typealias`** is a processor's annotation too when a Kotlin file with that word uses one: each name the file declares counts in the other files, and so on. **A name with a character that is no ASCII letter, digit or `_`**
  (`Höhe`, `A$B`) is in such a file only in parts, so a file that holds every part, and a character of the kind between them, may name or declare it: generated code that comes to one goes on into each of these files, and each of them
  comes to such a Java type. (Followed without looking for the parts, junit-framework's two test classes named `$` took 6 points of `references_complete`.) The words cannot tell a package from two unrelated words: a Kotlin file that imports from `jakarta` and declares a `data class` counts for `jakarta.data`.
- **Not guarded, since the source shows a use anyway:** a type that such a file names. The file itself is a hit.
- **Not touched by generated code:** a private member whose file uses no processor (JLS 6.6.1: a generated file cannot use it, and Lombok writes only into files that use it). It has neither the reason nor the statement.
- **An annotation type that a Kotlin or Groovy file declares** carries a processor's annotation as one in Java does, and carriers of every language and aliases are followed together to the end: Java's `@k.Svc @interface Two`, used by `@Two class Life`. So with `Inherited` under another name: `typealias Inh = java.lang.annotation.Inherited` in one file, `@Inh annotation class Svc` in another.
- **A method whose class extends a type that generated code may declare** needs no rule here: `class Q extends P.PBuilder<P, Q>` overrides `self()`, which only the generated `P$PBuilder.area` calls (Lombok 1.18.38, compiled and run), and the
  answer is not `complete`, because a type above that no table has gives `ImplicitUses`.
- **Premises that can give a wrong `complete`, some with no statement beside it.** ADR 0043 names two, a generator that jfl does not know and a processor's own configuration, which jfl does not read ("Left" below); the others are this card's:
  - **a library's annotation type that carries a processor's**, and a library's annotated class above one of the view's. The source shows neither, so if nothing else in the view uses a processor **no statement appears** (H7 of the third review; jfl was asked, nothing was run);
  - a processor that treats an annotation of `PASS_ON_NONE` as inherited though it is not marked so. Micronaut 4.7.0 (`jakarta.inject`) and hibernate-jpamodelgen 5.6.15 (`javax.persistence`) do not, run with javac; Hibernate with `jakarta.persistence` did not run, and no other processor was tried;
  - a target named only in an annotation's string (`expression = "java(…)"`), a generator jfl does not know or that reads no Java (protobuf, ANTLR, OpenAPI, jOOQ), code Git ignores.
- **The list.** A package now costs the targets it reaches, not the view, so it grows where the generated code calls what the source declares:
  - `org.openjdk.jmh.annotations` and `org.openjdk.jcstress.annotations`: the harness calls the annotated methods, and nothing in the source does: the trap exactly. Their code uses only what the
    annotated file declares, so rule 2 is off for them; a benchmark names half the product.
  - `org.jboss.logging.annotations`, `jakarta.data`, `androidx.room`, `org.seasar.doma`: each writes the implementation of an annotated interface.
  - Not added: processors that write only metadata (Spring's configuration processor, Log4j's plugins, picocli). No generated Java uses anything.
- **Files no resolver reads** keep withholding `complete` from every answer: what they import is not known. That is a fact of its own now, apart from "uses a processor".
- **Freshness:** both facts are per file in the generation's name tables, made again for the files an update reads; the set of named types is made from those tables on the first question that needs it, and
  dropped by the update. No view, generation or freshness rule changes, so no model does.
- **Reuse considered:** the facts and the tables of IDX-11 and IDX-17; `ReferenceSummary::reasons`' way onto the wire (LSP-11).
- **As built (2026-12-23):** `queries/generators.rs` (the guard, the statement), `FileFacts::generator` (none, own, named, beans, unknown), `unwritten` and `composed`, `NotCovered` in the domain, `not_covered` on the wire
  (protocol 1.7). The hover text gives the statement a line of its own under the counts: after a `;` it would read as one more reason.
- **Calls on inherited members,** looked at for each feature that generates calls (Lombok 1.18.38, each compiled and read with `javap`): `@Delegate`, by a field's type or by `types`, calls what the type
  inherits from a class or an interface the file does not name. That was guarded, since every supertype of a named type is reached, and through a Kotlin class between them too. Constructors and builders
  call the superclass's, which the file names; the superclass's builder was a hole, closed (rule 2). `@Locked` was one too (rule 4). `@Synchronized` and `@Locked` refuse a field of a superclass.
- **No name is the JDK's by its look** (IDX-53's review found that premise). An annotation of the project's in a package named `java.…` is followed like any other. `@Target` and the four beside it are
  the JDK's only where `java.lang.annotation` is imported; under a processor's on-demand import alone they count as the processor's.
- **One place for a processor's facts:** `jfl-lang-java`'s `processors` module holds the packages, and for each annotation of Lombok's what its code may call. A card that works out the members
  Lombok adds has that table to extend.
- **Accept:**
  - [x] a target generated code may use is never `complete`, each rule in turn, and no other loses it: `tests/definitions/generated.rs`; thirteen faults planted by hand, each fails a named test
  - [x] the statement follows the pinned generation when a file starts or stops using a processor, and when a type's supertype goes: `should_follow_the_pinned_generation_when_a_file_starts_or_stops_using_a_processor`
  - [x] goldens for the member on references and hover, and a proxy of 1.6 is never sent `complete: true` without the statement: `tests/compat.rs`, `tests/daemon.rs::should_say_generated_code_is_not_covered_or_withhold_complete_when_the_proxy_is_older`
  - [x] hover and the plugin's skill say it, the skill in the words hover uses: `tests/plugin.rs`
  - [x] the share of `complete` before and after on small and medium, and what medium gives without its AspectJ files, large as it is and without its Groovy (`doc/bench/README.md`)
  - [x] the change fuzzer finds no wrong `complete`, in both modes; the gating metrics' instructions, before and after
  - [x] the independent review's holes, each a named test in `tests/definitions/generated.rs` and `processors::tests`: Lombok's `@Cleanup` and `@CustomLog`, a private field of a `@Getter` class, type
    arguments and bounds, a harness's enums, a type below that lends the method, a type named for a factory, the project's own composed annotations, a processor in another language's file
  - [x] a file of another language, each way it may declare the name and each way it only uses one: `tests/definitions/generated.rs::should_follow_a_file_of_another_language_when_it_may_declare_what_generated_code_names`,
    `…::should_count_each_name_outside_the_comments_when_a_kotlin_file_uses_a_processor`; the comments: `kotlin_comments::tests`
  - [x] a `complete` that a compiler contradicts, wrong before this card: `…::should_withhold_complete_when_only_a_benchmark_s_harness_uses_the_target`
  - [x] the second independent review's (2026-12-24), each wrong before its fix: a method that code in a class above writes, `…::should_withhold_complete_when_generated_code_in_a_class_above_may_implement_the_method`; an annotation's
    alias, `…::should_count_a_kotlin_file_when_it_names_a_processor_by_an_alias`; a name that is not ASCII, `…::should_follow_a_type_when_its_name_is_not_one_that_other_languages_files_hold_whole`; Room,
    `…::should_reach_what_a_row_s_type_holds_when_a_dao_returns_it`
  - [x] the third independent review's (2026-12-24, H1 to H6), each wrong before its fix, all in `tests/definitions/generated.rs`, each with faults planted by hand: `…::should_withhold_complete_when_a_type_above_uses_a_processor` and its limit
    `…::should_say_generated_code_beside_when_a_type_above_passes_no_annotation_on`; `…::should_withhold_complete_when_a_class_above_is_none_the_view_declares`; `…::should_withhold_complete_when_an_accessor_s_field_is_not_ascii`;
    `…::should_see_an_annotation_when_its_qualified_name_has_blanks_or_comments_in_it`; `…::should_follow_a_kotlin_type_when_its_name_has_no_ascii_letter`; `…::should_count_an_annotation_when_a_file_of_another_language_declares_it`
  - [x] the fourth independent review's (2026-12-25): a Kotlin alias of `Inherited` in another file, `…::should_withhold_complete_when_a_kotlin_alias_of_inherited_passes_an_annotation_on`; a method that only a generated class above
    calls is not `complete`, with no rule for it, `…::should_not_be_complete_when_only_a_generated_class_above_calls_the_method`; and the tests' helper tells an answer that generated code alone withholds from one that is incomplete anyway
  - [x] a new `NotCovered` does not compile until `crates/jfl-composition/src/daemon/lsp/losses.rs` says what a client of `jfl lsp` sees of it
  - [x] the share of `complete` on small, the gating metrics' instructions and memory again (below, `doc/bench/README.md`). Before it, the review measured on medium `rss_base_peak` and `rss_base` 111.1 to 113.1 MiB and per
    worktree 23.6 to 23.1 MiB, one run each
- **Left:** a view that itself declares the logging library or the lock and collection classes Lombok calls, closed by IDX-58. **A known wrong `complete`:** a type that a
  `lombok.config` names (a null annotation of the project's own), IDX-64; a feature of Lombok that is not listed, under
  an on-demand import. The premises above are wrong `complete`s of the same kind where they do not hold.
- **What it costs** (2026-12-25, `just precision small`): `references_complete` **86.35 to 85.64**, its pin moved with it; no other figure moves, `wrong_proofs` and `false_complete` stay 0. The base is PREC-04's.
  - **The first version's rules took 0.31** (85.33 to 85.02 before PREC-04), 36 answers, listed below; 35 were right.
  - **The third review's took 0.40,** all of it by names that are not ASCII, or in backquotes, kept whole. **49 answers of the 12,336 asked, 47 targets, all in fact right**: javac finds no use that one of them lacks, the build logic's
    Kotlin files generate nothing, and the two benchmarks' harnesses use none of them. 13 are members of the enum `OS`, 10 of the annotations `EnabledForJreRange` and `DisabledForJreRange`. The other rules of that review cost 0.
  - **Together 84 of the 85 withdrawn answers were right.** IDX-61 names what gives most of them back.
  - **A rule taken out again** (the fourth review): a method whose class extends a type that generated code may declare had the reason for that too, 0.67 points. It prevented no wrong `complete`: such a type is in no table, so the answer has
    `ImplicitUses` already. For implementations the rule stays, where nothing else withholds.
  - **Two parts of rule 3 are not needed for references either, and cost 0:** a supertype of a type below, where IDX-53's rule withholds a lent method for itself, and a method that Lombok writes into a class above, whose file already leaves the
    members unknown. Their tests say `WithheldAnyway`. In every other test of a withheld answer here generated code is the only reason.
  - **The plain rule for a type below an annotated one,** any processor's annotation passed on, was tried and left: of 400 on medium without AspectJ, references of types 354 for 384 and of fields 321 for 336, implementations of types
    273 and of methods 281 for about 335; on large 359 for 390, 313 and 336. So an annotation passes itself on only where it may be `@Inherited`.
  - **Seen by a compiler:** nothing in the view uses a benchmark's method `measure`, and before this card the answer was `complete`, with no use: JMH was not on the list. The harness that JMH's own generator (1.37) writes, as its annotation
    processor does, calls it ten times. The constants of a Java enum that a benchmark in Kotlin has for its `@Param` were `complete` too; those the harness reaches at run time, by `Mode.valueOf` with each constant's name, and the
    `@Param` field by reflection, so no compiler binds them.
    A method whose one call Lombok writes behind a Kotlin and a Groovy class (`@Delegate k.Mid`, compiled and run) is the case for following such a file; the class below withholds that method's `complete` by itself too, and not a field's, which a mapper
    reads.
  - **And for a Kotlin file,** through kapt (the second review): `class Old : Life3()` with `javax.inject.Singleton` alone makes Micronaut 4.7 call `Life3`'s package-private `@PostConstruct` method, and Dagger 2.52 calls the method of a component's
    dependency. Each was `complete` with no use before this card. KSP was not run.
  - **The 36 answers the first version withdrew, of 11,696; 35 were in fact right.** Five by junit-framework's two benchmarks: `ParameterizedInvocationNameFormatterBenchmarks#numberOfParameters`, a `@Param` that the harness does set, by reflection, so **the one that was wrong**, though no compiler says so; its
    `argumentsList` and `TestCase`; `ManagedResource.Scope`'s `GLOBAL` and `PER_CONTEXT`, by the word `Scope`. The other 31 by the words of 11 Kotlin files of its build logic, which import `javax.inject.Inject` for Gradle, whose injection generates no source:
    ten accessors of `ConfigurationParameter.Value`; ten members of `NamespacedHierarchicalStore.StoredValue` and the types in it; three constants of `Defaults`; two of `ResourceLocksProvider.Lock`; `DEFAULT_ORDER_PROPERTY_NAME` of `ClassOrderer` and of
    `MethodOrderer`, and `MethodOrderer.Random#RANDOM_SEED_PROPERTY_NAME`; `DefaultArgumentsAccessor#create`; `ConsoleLauncher#run`; `ExtensionContextExecutionTests.Parent#counter`. **IDX-61** narrows both.
  - **`name_tables`** first rose 21 %: every import and annotation name was looked up by string comparisons. A mask of the packages' first six bytes, made when it is compiled, now turns most away. Pinned by:
    `processors::tests::should_find_what_a_search_of_the_whole_list_finds_when_a_name_is_looked_up`.
  - **The comments' lexer** (130 lines of code) agrees with Kotlin 2.0.21's on 1,200,000 generated texts, by a harness outside the repository, or says that it does not know; of the 629 Kotlin files of the bench repositories it does not know one.
- **Random programs, a sketch** (not built): IDX-53's generator can ask the guard about `@Delegate` with no expansion written out. `LentMethods.java` would also record, for each public class of a
  program, every public method it has and the class that declares it (`Class.getMethods`), which is what Lombok forwards. The test adds to the view alone, never to javac's program, one
  `class User { @lombok.experimental.Delegate private p.E.N held; }`, and every method recorded for `p.E.N` must not be `complete`: superclasses, defaults and member types found by any name Java has.
  `@SuperBuilder` and `@Locked` need shapes the generator does not write, and stay with their named tests.
- **Impact:** `complete` in every view that uses an annotation processor; one member more on the wire.

#### IDX-53: A method a type below lends to another supertype
- **Depends on:** IDX-11, LSP-03. **Model:** deep. **Size:** M. **Parallel with:** any that leaves the references and implementations queries alone.
- **Cites:** plan §2.1; ADR 0014; IDX-52's review.
- **Why:** a wrong `complete=true`, older than IDX-52 and with no generated code in it. `class Base { public void close() {} }`, `class Sub extends Base
  implements AutoCloseable {}`: `try (Sub s = …)` calls `Base.close()` (javac 21), and so does every library caller of an `AutoCloseable`. The answer for `Base.close()` was
  `complete` with no use, because the rule for uses without a name looked at the types above `Base` and never at those below.
- **Rule:** `jfl-lang-java`'s `lent` module. A type below the method's own that does not declare it again gives `ImplicitUses` unless each other supertype of it is **proved**
  to be a type of the view that leaves the index nowhere and has no method of the name. A class's method that is not `public` is never lent (JLS 8.4.8.3).
- **Only a proof is harmless.** The first version read a binding that is not proved, or that is "outside", as harmless; the review found five wrong `complete` in that. The
  `denoted` module now says which types of the view a name may denote, and whether it is proved to be one of them. A type of the package is proved only in the file's own
  directory: elsewhere it may be another source set's. Nothing is proved in a type the declarations leave out, since what is around it is not known.
- **What a proof is, read once as a whole.** The second review found three more wrong proofs there: every `javax.` name taken for the JDK's, though an API's sources declare such packages; a static import
  proved by a type that it cannot import, when it names a method; a view with a package `java.lang`. The module's documentation now goes through the Java Language Specification's rules for a type name
  one by one, with what proves each, the test that shows it, and what counts as unproved; then the premises.
- **Types no summary held.** A local class, a class in an anonymous one, a bound `<T extends Base & AutoCloseable>` and a cast to such an intersection lend as well. A summary now keeps
  their supertypes (`LocalType`), only where there are several or another such type extends it.
- **Reuse considered:** the resolver's member walk and its proof of same parameters; the table by supertype that the implementations query built for each request is now the
  snapshot's, made once for a generation.
- **Accept:**
  - [x] each shape, and each that lends nothing, for references and hover: `crates/jfl-composition/tests/definitions/lent.rs`
  - [x] implementations of an interface's method list the one a class below inherits from a class outside the hierarchy, a local class too, and a record's component: the same file
  - [x] random programs against javac, no wrong `complete` for references or implementations: `tests/definitions/lent_programs.rs`, `just lent-programs`
  - [x] a file of 100,000 types below one is answered within the deadline, no name looked up twice: `lent::tests`, `tests/definitions/lent.rs`
  - [x] the shares and the gating metrics, measured (below)
- **As built (2026-12-24):**
  - **Mirrors looked for,** a question that looks up and never down. Implementations had it: with `class Sub extends Base implements T {}`, `T.m()`'s implementation `Base.m()` was left out of a
    `complete` answer, by the query's own definition; now it is `possible`, by name, for a local class too. Constructors look down already (every implicit `super()`), types are always named,
    fields are never reached through another supertype. Other JVM languages: IDX-55.
  - **A view type that has a method of the name** counts too, though calls through it write the name and are listed. It costs nothing on the samples.
  - **The older users of `same_parameters`** (the member walk's overrides, the implementations' `exact`) had the review's hole for `Map.Entry` by another import; the rule is fixed for all.
  - **Random programs** (`lent_generator.rs`): the gate asks the 176 that compile of 609 fixed seeds, 9 of them chosen because a fault planted in the rule was wrong there.
    `just lent-programs fuzz <from> <seeds>` asks more: none is wrong of 8,917 programs. They have a `javax` package, some a type of `java.lang`, member types of every access, static members by the names of
    types, and a class outside the view that hands member types down. Programs with fewer lenders find more: each other lender withholds `complete` by itself and hides the fault. What they seldom
    hit, `tests/definitions/lent.rs` has a case for.
  - **Shares,** complete answers of 400 methods, references and hover alike: 332 on small, 335 without the rule. Medium and large have no complete answer yet for
    other reasons; there `ImplicitUses` goes from 127 to 134 and from 265 to 268 of the 400. No gating instruction count on small moves by more than 0.2 %.
  - **Time:** references of a method with 100,000 types nested in one class below its own: from 12 s to 22 ms. A search that needs longer (100,000
    types that all carry the name of the one above) ends as `deadline`, 2.0 to 2.4 s after it began.
  - **The table by supertype** follows an update by the changed files alone. Made whole it takes 7 ms on medium and 40 ms on large (a busy machine), once for a view, and again when an edit
    declares a type of a name the view did not hold.
  - **Format:** the summariser is version 2 and the store's entry format 4, so a store is built again once.
- **Left:**
  - What a type outside the index declares is not known, so a method is withheld for `Serializable` too, which has none. A list of the JDK's commonest interfaces with their methods would tell
    them apart.
  - An override is not proved when a parameter's type is of the package, or when its class has a library supertype and the parameter is no primitive: `complete` is withheld for nothing. The project
    model (PROJ) tells the first.
  - The implementations query itself goes past its deadline in a file of many types: IDX-57.
  - **The view's type is taken for the one compiled against.** A stub of a library's interface in the view (`interface Res {}`) hides that the real one extends `AutoCloseable`, and the answer is then a wrong
    `complete`. Every proof by a qualified name has this premise, the resolver's too. The project model (PROJ) knows the class path. The other premises of a proof are in `denoted`'s documentation.
  - Premises, as before: reflection, the methods serialization calls by name (`readResolve`, `writeReplace`), and a class outside the view that extends one of the view's.
- **Impact:** the completeness of references and hover; implementations of an interface's methods; summaries, the store's format.

#### IDX-57: Implementations past the deadline in a file of many types
- **Depends on:** IDX-53. **Model:** deep. **Size:** S. **Parallel with:** any that leaves the implementations query alone.
- **Cites:** plan §1.7, §11; ADR 0031; IDX-53's measurements.
- **Why:** the query reads each found type's header by going over every reference of its file, and the local-class pass over every found type for a use, so a file costs the product of
  the two. With N types nested in one class below the target's, implementations take 5 s at 20,000 and 22 to 51 s at 100,000 before they say `deadline` (4 CPUs, 2026-12-24). It is older than IDX-53.
- **What it costs others:** the answer that says `deadline` arrives up to 12 s after it: 2.4 to 2.7 s, 5.8 to 6.4 s and 12 s at 20,000, 50,000 and 100,000 types, where `main` before IDX-53 took 2.6 to 3.0, 8.1 to 9.2 and 18 to 19 s
  (one machine, other work beside it: read the direction only). The server is one thread, so a hover of **another client on another connection** waits for all of it, before IDX-53 too.
- **Candidates:** the references of a type's header by binary search, if a summary has them in offset order; the header ranges sorted once for the local pass; the deadline read in both loops.
- **Reuse considered:** `Snapshot::children`, `Lookup::step`.
- **Accept:**
  - [ ] implementations below 100,000 nested types end within the request's budget and a small margin, measured
  - [ ] a hover on another connection meanwhile waits no longer than that, measured
  - [ ] no answer on the bench corpus or in the goldens changes
- **Impact:** hostile and generated files.

#### IDX-55: A method lent by a class of another JVM language
- **Depends on:** IDX-34, IDX-53. **Model:** deep. **Size:** S. **Parallel with:** any that leaves the references query's completeness alone.
- **Cites:** plan §1.4, §2.1; ADR 0014; IDX-34, IDX-53.
- **Why:** a wrong `complete=true`, older than IDX-53 (seen in jfl for Kotlin and Groovy, 2026-12-23). `class K : Base(), Runnable` in Kotlin, or its like in Groovy and Scala, lends
  `Base.run()` to `Runnable` and holds no `run`, so the file was taken to use nothing. A Java `class Low extends K implements Runnable` does it too, below a type the index does not hold.
- **Rule** (the orchestrator, 2026-12-23: a known wrong `complete` is not shipped): for a method that is neither `private` nor `static`, a file of another language that names the method's
  type, or a type below it that inherits the method, counts (`N files in other languages not indexed`), whatever it does with the name.
- **Chains.** Whatever languages a chain of types goes through, its first type outside Java extends a Java one by name, and that one is the method's type or a Java type below it. So its
  file counts, and the types after it need not be known.
- **What does not count, each shown to be harmless:** a type below that overrides the method, its parameters proved the same (what it lends is its own method); a `final` class, an enum and a
  record, which nothing extends; a local class, which no other file can name.
- **Only a proof takes a type out** (IDX-53's review): every type that may be below the method's is asked for, whether or not its supertype's name is proved to mean it, and only
  parameters proved the same make an override. When the search cannot be finished every file counts, or the answer says `deadline`.
- **`by` stays a premise** (plan §2.1): Kotlin's delegation calls the delegate's methods, and may do so on a `final` class's.
- **A class's method that is not `public`** is lent by no Kotlin or Groovy class: kotlinc 2.0.21 and groovyc 5.1.3 refuse it, and what groovyc 3.0.24 compiles throws `IllegalAccessError` when it is called (`protected` and
  package-private, in the package of the class and in another, each run). Nor by a class in a `.jte` template, which is Java. One file of any other language in the view makes all of them count again: its class may be below a Kotlin one,
  whose file alone names the Java type. Scala was not run.
- **A Groovy script's class is named by its file** (the review, 2026-12-24): `Big.groovy` holding `void area() {}` lends `Big.area()` through `class S extends g.Big implements a.Shape {}`, and its text has no `Big`. So for
  implementations a file has its own name too, as Groovy 5 makes one of it (`Big-1.groovy` is `Big_1`). References need it not: a type of another language below a Java one writes that one's name.
  Kotlin's facades (`BigKt`, `@file:JvmName`, a multi-file one, also with `-Xmultifile-parts-inherit`) hold `static` methods only (2.0.21), so nothing inherits one to lend.
- **Groovy puts an interface on an object at run time** (the review found it for a trait): `new Thread(Fac.make() as Runnable)` runs `Base.run()` and names neither. It needs no trait, and reaches `final` classes and `protected`,
  `private` and `static` methods too, on 3.0.24, 5.0.8 and 5.1.3; `ProxyGenerator`, Groovy's own class for it, does the same (the re-check). So **any Groovy file with the word `as`, `asType`, `withTraits` or `ProxyGenerator` counts for every method.** That also covers a trait of a library. No Groovy file of small
  has one of the words; 4 of 51 on spring-framework and 124 of 713 on elasticsearch do (build scripts among them), where no method's list was `complete` before.
- **A script's base class that only the compiler's configuration names** needs no rule: Groovy refuses one that is no `groovy.lang.Script`, which is outside the view, so such a method is withheld already
  (`tests/definitions/lent.rs::should_not_be_complete_when_the_target_is_in_a_class_configured_as_the_base_of_groovy_scripts`).
- **Confirmed by the reviewer** (2026-12-24), who built and ran both programs apart from the implementer: Kotlin's `class K : a.Base(), Runnable` with `Thread(K()).start()`, and Groovy's
  `new Thread(a.Fac.make() as Runnable).start()`, each run `Base.run()`. Before this commit the answer was `complete` without a use for both; now neither is.
- **Reuse considered:** IDX-53's search downwards, which finds the types; `OtherNames::mention`, as implementations ask it.
- **Accept:**
  - [x] each shape in Kotlin, Groovy and Scala, a Java class below one, a type below the method's, chains that alternate, and each shape that lends nothing, for references and hover:
    `crates/jfl-composition/tests/definitions/lent.rs::should_count_a_file_of_another_language_when_it_may_lend_the_method`
  - [x] random programs, some of their files read as Groovy's, against what javac says of the same classes: `tests/definitions/lent_programs.rs`, `just lent-programs`; it fails without each rule. Some
    of the Groovy files are scripts, and some programs have one that puts an interface on any object. 6,332 programs that compile (seeds 3000000 to 3011999 and 3024000 to 3035999), none wrong; without the script's name 2 are
  - [x] what a class of another language lends to an interface, for implementations: `tests/definitions/lent.rs::should_count_a_file_of_another_language_when_its_class_may_lend_to_an_interface`
  - [x] an interface put on an object, by each word, on each kind of class and method: `tests/definitions/lent.rs::should_count_a_groovy_file_when_it_may_put_an_interface_on_an_object`
  - [x] a deadline that passes among the files keeps the list and says so: `tests/definitions/lent.rs::should_keep_the_list_whole_when_the_deadline_passes_among_the_files_of_other_languages`
  - [x] a complete list beside a Kotlin file that names the target, from a real daemon: the golden `refs.kotlin-caller-of-final`; and Kotlin files that come and go below a class that can be extended: `just fuzz-changes`
  - [x] the share of `complete` answers and the gating metrics' instructions, before and after (above)
- **Implementations had the like fault,** found by the random programs beside Groovy: `class S extends g.Big implements a.Shape {}` implements `Shape.area()` by what it inherits from a class in a Groovy
  file, which names neither `Shape` nor `S`, and the answer was `complete` without it. A file that names a type above one found below the interface now counts, however far up (by name, as the rest).
- **What it costs** (2026-12-24, `just precision small`): `references_complete` **86.09 to 84.17**, its pin moved with it; no other figure moves. Before, those answers were `complete` by a rule that is wrong. About 225 of
  11,696 lists lose it, and on small **every one of them was in fact right**, as far as its Kotlin and Groovy headers tell (searched as text): six classes there have two or more supertypes; four implement interfaces of JUnit with
  methods of their own and two interfaces declared in Kotlin, and none lends a method, a class's or an interface's default. IDX-54 is to give them back. In
  `just bench-complete small`, 332 of 400 methods become 329; types, fields, constructors and all implementations stay. `just bench jfl-instructions small`: references +0.09 %, the other seven within 0.03 %.
  - [x] (owner) the lower pin accepted: the owner, 2026-12-24, under the rule of `doc/bench/README.md`, "When `precision` is red", item 2, which this commit writes down
- **Many heirs beside many files** (the review): each file was asked once for each heir and no deadline was read. A file is now asked once for all, and the deadline is read before each: 8,000 heirs beside 400 small files
  took 168 ms and take 1.1 ms; 1,000 beside 100 files of 600 numbers each 525 ms and 18 ms (release build, the function alone, in the sandbox). A deadline that passes there says so and keeps the list.
- **Left:** it is blunt: a file that only uses the type counts as well. IDX-54 has narrowed it.
- **Impact:** the completeness of references and hover for methods, beside other JVM languages.

#### IDX-58: A type of the view's own that Lombok's code names
- **Depends on:** IDX-52. **Model:** deep. **Size:** S. **Parallel with:** any that leaves `jfl-lang-java`'s `processors` and `queries/generators.rs` alone.
- **Cites:** plan §2.1; ADR 0014, ADR 0043; IDX-52. **A wrong `complete=true`, so it goes before new features.**
- **Why:** `@Slf4j class User {}` makes Lombok write `private static final org.slf4j.Logger log = org.slf4j.LoggerFactory.getLogger(User.class);` into `User`. No file writes `LoggerFactory` or `getLogger`. In a
  view that declares `org.slf4j.LoggerFactory` itself (the logging library's own repository, a copy or a stub of it), references to either are therefore `complete` with no use. IDX-52's table says of the loggers
  that they use nothing beyond what the file names, which holds only where the view does not declare the library. Read from the code, not yet run.
- **The case, first** (in `tests/definitions/generated.rs`, seen to fail before the rule is written): `org/slf4j/LoggerFactory.java` with `public static Logger getLogger(Class<?> type)`, `org/slf4j/Logger.java`, and
  `u/User.java` with `import lombok.extern.slf4j.Slf4j;` and `@Slf4j public class User {}`. References to `getLogger`, to `LoggerFactory` and to `Logger` must be withheld for generated code; today each is expected to come
  back `complete`, with the statement beside it (compiled on 2026-12-25: `User`'s class file has `invokestatic org/slf4j/LoggerFactory.getLogger`). Beside it, two that must stay `complete`: the same `LoggerFactory` in another package, and a method `getLogger` of an unrelated type.
- **Rule:** when a file uses a feature and the view declares a type that the feature's code names, that type and its members count as reached, those of its supertypes too, as if the file had named it (IDX-52's rules 2
  and 3). **The type itself counts as well**, which it does not for a name the file writes: there the file is a hit, here it shows none.
- **The names, a fourth column of `processors::LOMBOK_FEATURES`,** qualified, each feature with its own, and one list, `ANY_FEATURE`, for what any of them may write: `lombok.Generated` and the other marks, the checks of `@NonNull`,
  and the annotations that a `lombok.config` asks for by a word (`jspecify`, `checkerframework`), listed whether it does or not, since jfl does not read that file. A name of `java.*` is listed like any other: a view may declare it.
- **Where they come from** (1.18.38): the names in each handler's code in the published jar, and what `delombok` writes for 43 programs, one or two of each feature that writes code, under four `lombok.config`s: none, `nonNull.exceptionType` of
  `JDK` and of `IllegalArgumentException`, and one with every other key that adds a name. Those that need the JDK alone were also compiled and read with `javap`: besides the listed names they have only what
  `javac` itself writes for a string's `+` and an enum.
- **Why `ANY_FEATURE` and the column are whole for 1.18.38:** every type name in a string of the jar's 273 classes for `javac`, its handlers and its configuration is listed, is a name of `javac`'s or of Lombok's own that is written into no program, or is
  one of the 257 that `HandlerUtil` alone holds. Those are the annotations that Lombok copies from a field, which the file writes itself, so the answer has a site.
- **A premise:** a name that a later Lombok writes is not listed, and is a wrong `complete` in a view that declares that type, until the table is compared again. A new feature is no such case: one that is not listed counts as anything.
- **What stays `complete`:** a type of the same simple name in another package, and its members too when the view does not declare the listed type. When it declares both, the other's members are withheld and the type itself is
  not, because reached members are by simple name (IDX-52). **Another JVM language:** a Kotlin or Groovy `org.slf4j.LoggerFactory` is followed to what its header names, so a Java supertype's members are withheld; the Kotlin
  type itself is no target, since jfl answers for declarations in Java. One in another package is left alone. Each has its test.
- **The hook:** `FileFacts::writes`, for each feature of the file that has one its list, which is static, so a file holds no names. A snapshot keeps them only for the files that have any. **Not the set of
  features and the method of `NameResolver` that this card first planned:** the lists need no second question to the language. `queries/generators.rs` looks each name up once with `Snapshot::types_qualified` when it makes the reached types;
  a file of another language that may declare the type is followed when it writes every segment of the name. A feature that is not listed counts as anything already.
- **Reuse considered:** `LOMBOK_FEATURES` and the reached types of IDX-52; `Snapshot::types_qualified`. A card that works out the members Lombok adds extends the same table.
- **Accept:**
  - [x] the case above fails before the rule and passes after it, and one case for each feature that has names; the two beside it stay `complete`: `tests/definitions/generated.rs::should_withhold_complete_when_the_view_declares_a_type_that_lombok_s_code_names`,
    `…::should_withhold_complete_when_the_view_declares_any_type_a_lombok_feature_names`, and `…::should_withhold_complete_when_a_file_of_another_language_declares_a_type_that_lombok_s_code_names`
  - [x] each row's names checked against what Lombok 1.18.38 writes, as above
  - [x] a view that declares none of these types gives the same answers as before: `references_complete` 85.64 and `definitions_complete` 31.50 on small, each as its pin, and the counts of `just bench-complete` the same on small and on medium
    without its AspectJ files. `name_tables` 35.84 M instructions, and 35.84 M before. **No file of the three corpora imports from Lombok,** so these say what the rule costs elsewhere, not what it costs a view with Lombok
- **Left, a known wrong `complete`:** a type that a `lombok.config` names itself (`lombok.addNullAnnotations = CUSTOM:…`): IDX-64.
- **Impact:** `complete` in a view that declares a library Lombok calls; none elsewhere.

#### IDX-68: A `lombok.config` makes fields private in files that never name Lombok
- **Depends on:** IDX-58. **Model:** deep. **Size:** M. **Parallel with:** any that leaves `view_service.rs` and `resolve.rs` alone. In one commit with IDX-64: both need one reader.
- **Cites:** plan §1.4, §4.3, §11; ADR 0014, ADR 0041, ADR 0043. JLS 8.2, 8.3, 6.4.1. **A wrong `exact`, and a wrong `complete=true`.**
- **Why:** `lombok.fieldDefaults.defaultPrivate = true` makes each package-private instance field of a class or an enum `private`, in every file that Lombok sees, whether it names Lombok or not. In `class P { int x = 1; }
  class O { int x = 2; class Sub extends P { int read() { return x; } } }`, `read()` gives 1, and with the key 2: `P.x` is no longer inherited and the name goes on to `O.x`. For the definition of that `x` jfl gave `P.x`, `exact`, and nothing else, `complete`: wrong in both. Among the references of `P.x` the use was `exact`, and among those of `O.x` it was listed as another declaration's.
- **Which keys do it, and which features** (run with 1.18.38 and javac 21): each key it knows, with every kind of value, over a program with every kind of declaration that names no Lombok, and the class files compared. Two of the 79 change any:
  this one and `lombok.fieldDefaults.defaultFinal` (below). Of its handlers for javac, only that of field defaults and the one for `val` visit code with no annotation, and `val` needs Lombok's name in the file. With no key Lombok changes nothing in such a program.
- **The rule:** an *inherited* package-private instance field, in a file that such a key may reach, is neither proved nor passed over: its use is `possible` for it and for the field further out. Static fields, fields with an access written and interfaces' are
  not changed, nor is a use in the field's own class.
- **The reader** (`jfl_application::lombok_config`): the most that may hold, not Lombok's own lookup. A file's value counts for all below its directory, whatever another file or a later line says. Lines end where Lombok's do (a lone CR, U+0085, U+2028 and U+2029 too).
  A file is not known, and may say anything, when it has an `import`, a key that is not in the list of 1.18.38's (and `lombok.jacksonized.jacksonVersion`), a line that is no setting, a comment that holds one of the two keys, is over 64 KiB or is not UTF-8; so is a link.
- **Above the root:** Lombok reads on past a worktree's `.git`, so jfl reads `lombok.config` in each directory above, unless the root's own file has `config.stopBubbling = true` on one line alone, with a plain `=`: Lombok reads on past `+= true` and `-= true` (run). A worktree nested in its main checkout would else be answered without the main one's settings.
  One that is there and may not be read is not known: the build may run as another user. A directory above that may not be listed hides none, since the way to the root goes through it, and to search it is enough to tell.
- **Freshness:** a listed one is a file of the view like any other, whether Git ignores it or not, and is read at the open, never deferred. One beside a tracked file in an ignored directory is stat'ed at each pin, and those above the root are read at each pin.
- **Premises:** a project reached through a link has other directories above it for Lombok, which goes up the path that `javac` was given, than for jfl, which goes up the real one. A build that has the key but runs no Lombok gets `possible` where `exact` was right.
- **`defaultFinal`** makes `int x = 1` a constant, which can choose another overload of the same count of arguments (`f(b ? x : 'a')`, `char` or `int`). Nothing jfl proves today rests on it: PREC-05's card has the note.
- **Reuse considered:** no crate reads the format. The `ini` readers split lines and join values in other ways, and a difference is a wrong answer here.
- **Accept:**
  - [x] the program above fails before, in `exact` and in `complete`, and passes after: `tests/definitions/lombok_config.rs::should_neither_prove_nor_pass_over_a_field_when_a_config_may_make_it_private` and `…::should_not_give_the_inherited_field_as_the_definition_when_a_config_may_make_it_private`
  - [x] a config made, edited, removed, turned into a link, in an ignored directory and above the root changes the next answer (`tests/view_service.rs`). Its review found the link missed when an answer had
    seen the config gone: `exact` and `complete`, for as long as it lay there. It is looked for at each pin now (`…::should_see_a_link_when_it_comes_where_an_answer_saw_the_config_gone`)
  - [x] the `source_tree` contract holds the fake and the real tree to what they list and read above the root
  - [x] the shares of `exact` and `complete`, before and after: the same to the last answer, on small (`just precision small`, `just bench-complete small`: definitions proved 47.54 %, references proved 45.59 %, no wrong
    proof, no false `complete`) and on fineract, which uses Lombok (`just bench-complete lombok`, `just bench-queries lombok`). Its one config ends the way up and has neither key, so it shows what the reading costs and not what the rule takes away
  - [x] the look above the root costs a view without Lombok a few microseconds a pin. On small, 5 directories below `/`, a request alone took 129 µs before and 133 µs after (first quartile of the medians of 180 runs of 1,000 requests, two cores
    of the shared 4-CPU sandbox under load, the builds in turn; the medians 143 and 146). In a job of its own the look took 11 to 15 µs, so it goes in the job of Git's stat set, which each pin waits for. `definition` and `references` (`just bench-queries small`)
    are the same within the noise of four runs each
- **Impact:** `exact` for inherited package-private fields under such a config; one more kind of file to read, and a look in each directory above the root at every pin.

#### IDX-64: A type of the view's own that a `lombok.config` names
- **Depends on:** IDX-58. **Model:** deep. **Size:** S. **Parallel with:** any that leaves `jfl-lang-java`'s `processors` and `queries/generators.rs` alone.
- **Cites:** plan §2.1, §4.2; ADR 0014, ADR 0043; IDX-58. **A wrong `complete=true`.**
- **Why:** with `lombok.addNullAnnotations = CUSTOM:my.NonNull:my.Nullable`, Lombok puts `@my.NonNull` on the methods and parameters it writes. No Java file of the view need write either name, so references to `my.NonNull` or to its
  elements are `complete` with no use shown. Checked with `delombok` of 1.18.38 (2026-12-25): `@Data` writes both. ADR 0043 names as a premise that jfl reads no processor's own configuration, and this is one place where it does not hold.
- **The other keys, looked at in IDX-58:** `lombok.log.custom.declaration` is covered, since `@CustomLog` counts every static method and type as used; `lombok.copyableAnnotations` copies what a file of the view writes, so
  the answer has a site; every other key that adds a type adds one of a fixed name, listed in `processors`.
- **Candidates:** (a) read `lombok.config` as the walk reads ignore files: bounded, followed for freshness, with the names after `CUSTOM:` as names that Lombok's code writes. It has imports and bubbles up to the parent directories, and any
  file of a view may bring one; the union of all in the view is enough. (b) with no reading: every annotation type of the view counts as written when a file uses a feature of Lombok that adds a method. That costs
  answers in each view with Lombok, so it is to be measured first.
- **Chosen: (a),** with IDX-68's reader: the names after `CUSTOM:` of every file of the view, and of those above it, are names that Lombok's code writes, once any file uses a feature of Lombok. Where one is not known (an `import`, a key of a
  newer Lombok), every annotation type of the view is.
- **Reuse considered:** `FileFacts::writes` and `Reached::written` of IDX-58.
- **Accept:**
  - [x] a case with that key fails before and passes after; an annotation type that no `lombok.config` names stays `complete` under (a)
  - [x] a changed `lombok.config` changes the next answer; one that is too long or is not UTF-8 withholds instead of being ignored
  - [x] the share of `complete` on small and on a corpus that uses Lombok, before and after
- **Impact:** `complete` for annotation types in a view with Lombok; under (a), one more kind of file to read.

#### IDX-69: A null annotation that a `lombok.config` names by an inherited or a nested type
- **Depends on:** IDX-64. **Model:** deep. **Size:** S. **Parallel with:** any that leaves `queries/generators.rs` alone.
- **Cites:** plan §2.1; ADR 0014, ADR 0043; IDX-64. JLS 6.5.5, 8.5. **A wrong `complete=true`,** older than IDX-64, which left it.
- **Why:** a name after `CUSTOM:` may go through a type, and IDX-64 marks only the type declared by that very name.
  - **Inherited:** with `CUSTOM:my.Heir.NonNull`, where `my.Heir extends Outer` and `Outer` declares `NonNull`, Lombok writes the name, it compiles, and the class file has `my/Outer$NonNull` (run with 1.18.38). No type is declared by the name,
    so nothing is marked, and references to `Outer.NonNull` are `complete` with no word of it.
  - **Nested:** with `CUSTOM:my.Outer.NonNull`, `NonNull` is marked and `Outer` is not, which the written code names too. jfl counts the qualifier of an import as a use.
- **Proposed:** the types around a type that is found are marked with it. Where none is found, but the start of the name is a type of the view, the file is one that may name any.
- **To look at:** the type around may be declared by a file of another language, where IDX-64 follows a file that writes every segment of the name.
- **Reuse considered:** `types_qualified` and IDX-64's `configured`; Java's own rule for an inherited member type is in `jfl-lang-java`, which the queries do not call for this.
- **Accept:**
  - [ ] a case of each kind fails before and passes after; an annotation type that no `lombok.config` may mean stays `complete`
  - [ ] the share of `complete` on small and on the `lombok` corpus, before and after
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** `complete` for annotation types in a view with Lombok and such a setting.

#### IDX-70: Places for a `lombok.config` take half of what a pin may stat
- **Depends on:** IDX-68. **Model:** deep. **Size:** S. **Parallel with:** any that leaves `view_service.rs` alone.
- **Cites:** plan §4.3; ADR 0014; IDX-68, LSP-10.
- **Why:** beside each tracked file in an ignored directory a pin stats the file and, for each directory above it that the listing did not read, a place for a `.git` and since IDX-68 one for a `lombok.config`. At most 4,096 paths (`UNHEARD_CAP`), past which no answer is `complete`.
  - **The limit comes sooner, without Lombok too.** With one tracked file in each ignored directory it is reached at about 1,365 directories, before at about 2,047 (run on the fake: 1,400 of them were 2,801 paths and `complete`, and are 4,202 now). The benchmark corpora have none of this, so their shares do not show it.
  - **A link whose name differs in case never settles** (IDX-68's second review): a tracked link `gen/Lombok.Config` in a directory that the listing did not read makes every request list again, and no answer is `complete`: `is_settings_name` ignores case and `unlisted_settings` looks for the exact name.
    Sound, only slow. The fix: compare exactly where names are exact, and drop the link under its own spelling where they are not.
  - **The reason names the wrong thing:** it says "nested repository markers" of paths of which half are places for a config (`UnheardKind::GitEntries`, its text and its doc comment, and `UNHEARD_CAP`'s).
- **Candidates:** (a) one stat of the directory for both, since its `mtime` moves when an entry is made or removed, with a look inside only when it moved; to be checked against the racy rule and against file systems that keep no such time; (b) no place for a config where no file of the view
  uses Lombok, which IDX-68 cannot take as it is: the key acts on files that never name Lombok; (c) a limit of their own. Each with its cost for a pin (`doc/bench/README.md`, "What a pin's stats cost").
- **Reuse considered:** `Unheard`'s classes and `stat_batches`; no crate.
- **Accept:**
  - [ ] 2,000 ignored directories with a tracked file each are `complete`, and a config made, linked or removed in one of them changes the next answer
  - [ ] a tracked link `gen/Lombok.Config` in a directory that the listing did not read settles, where names are exact and where they are not (tests)
  - [ ] the reason says what there is too much of; the golden first
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** `complete` in views with many tracked files in ignored directories; the text of one reason.

#### IDX-71: A look above the root may ask an automounter for a mount
- **Depends on:** IDX-68. **Model:** deep. **Size:** S. **Parallel with:** any that leaves `view_service.rs` and `jfl-adapter-fs`'s `file.rs` alone.
- **Cites:** plan §4.3, §5.2, §11; ADR 0014; IDX-68.
- **Why** (read, not run): each pin opens `lombok.config` in every directory above the root. In a directory that an automounter keeps, as `/home` may be, to open a name is to ask for a mount of that name, which can take seconds or hang. The look has no deadline, and the daemon waits for it, so
  other requests wait too. Git has `GIT_CEILING_DIRECTORIES` for this.
- **To decide at intake:** whether a directory of that kind is told by its file system and passed over, whether the look gets a deadline, or both. **One that is passed over is not known:** Lombok would read a config there. That such a directory can hold no file of the name is evidence only where it is true.
- **Reuse considered:** the mount table that the walk reads already; `RootsSeen`'s look with one thread at most, for roots that hang.
- **Accept:**
  - [ ] a directory above the root that hangs delays no request on another view, and the answers of its own view say that the settings are not known (test on a tree that hangs)
  - [ ] what a pin costs, before and after (`doc/bench/README.md`, "The look above the root")
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** none for a project whose directories above are plain ones.

#### IDX-73: A field's use beside a variable of its name is in the answer
- **Depends on:** IDX-07. **Model:** deep. **Size:** S. **Parallel with:** any that leaves `extract.rs` alone.
- **Cites:** plan §2.1, §5.5; ADR 0014; JLS 6.3, 6.4.1, 6.5.1; IDX-07, PREC-05. **A wrong `complete=true`.**
- **Why:** the index leaves out each bare name bound to a variable, and took some for one that are not. Such a use is in no answer, neither exact nor possible, and the references say `complete` all the same. Found by a fixture of PREC-05:
  - the field in `for (T x : x.each)`: the variable is in scope in the body alone;
  - the field in `catch` and `finally` after `try (T x = …)`;
  - a constant in an annotation: of a parameter of its name or of one after it, and in the header of a local record, where the record's own and inherited members are in scope;
  - a type's name beside a variable of that name, where the grammar has an expression's names or plain ones: `X.this`, `X.super.m()`, `X.Y::new`, `@X.Y`, `case X(…)`.
- **Do:** a variable's scope begins where the JLS has it begin, and a `try`'s ends with its block; a place that takes a type is no variable's; and every name inside an annotation's arguments stays. In a block below the
  variable's own, javac 21 binds such a name to the field that the variable shadows, in annotations of a local type, of a cast's type and of a created one, against JLS 6.4.1: the rule follows neither and keeps both open. **What was looked at and holds:** a use before the declarator, earlier declarators, loops and blocks that are over, `switch` groups and rules,
  the names of labels, methods and members, class bodies (each keeps all), pattern variables and the components in a compact constructor (never dropped).
- **What stays wide:** a use whose variable is outside a class body, a pattern variable's and a component's are possible uses of a field of that name, as before.
- **Reuse considered:** the scopes of PREC-05 (`scopes.rs`), which read the tree from one site up; the index reads all sites of a file in one pass.
- **Accept:**
  - [x] each construct against javac's bindings, `tests/fixtures/javac/proofs/b/OutOfScope.java`: with the old rules 39 uses are missing from the references of its declarations, now none; `extract::tests::should_drop_only_what_is_in_a_variable_s_scope_when_a_field_has_its_name` and
    `extract::tests::should_keep_a_type_s_name_when_a_local_has_it`
  - [x] random programs that nest these constructs, each variable named like a field (`tests/definitions/local_generator.rs`), some like a type, and annotations that hold constants: `proof_programs::should_hold_every_use_javac_binds_when_variables_are_named_like_the_fields_asked` in the gate, where the old rules miss 86 of 5,654 uses, each with `complete`; `just proof-programs fuzz` over 300 others, 136,671 uses, and over the older
    generator's, 5,016 uses: none missing, no wrong proof
  - [x] the index of every Java file of small, medium, lombok and large (52,258 files) with the old rules and the new: no name more is dropped, and 12 are kept that were not, each in the value of an enhanced `for`: 2 in lombok, the rest in large. **Each was a use that no answer had**
  - [x] a chain of `this` or `super` stays linear (`extract::tests::should_stay_linear_when_this_or_super_is_behind_itself`); fifteen planted faults, each caught
  - [x] runs on the bench corpus (small, `just bench`) and reports the metrics it affects: instructions of `index` 7.604 to 7.647 G (+0.6 %) and of `open` 8.053 to 8.096 G (+0.5 %), the other six within 0.1 %; a summary's bytes the same (mean 5,233; small has none of these uses);
    `just precision small` no figure worse than its pin; `just bench-complete small` finds no place missed
- **Impact:** fewer wrong `complete`; every worktree's sources are read once more (`SUMMARISER_VERSION`); no protocol change.

#### IDX-74: A creation by a qualified name is among the constructor's references
- **Depends on:** IDX-73. **Model:** deep. **Size:** S. **Parallel with:** any that leaves `extract.rs` alone.
- **Cites:** plan §2.1, §5.5; ver §7; ADR 0014; JLS 8.8.7, 8.9.1, 15.9, 15.13; IDX-10, IDX-11, IDX-73. **A wrong `complete=true`.**
- **Why:** the grammar reads `X.Y` before `::new` as a field of `X`, and the index took no type's name from one. The place stayed a use of a value `Y`: the type's references had it, the constructor's did not and said `complete`, and `definition` there had no answer, without `complete`. No local is needed for it. The review of IDX-73 found it.
- **Do:** the name of a type is read from that form too. Then hold **every** way to have a constructor run to javac, so that the next gap of the kind shows by itself.
- **What each form gets:**
  - `new X.Y(…)`, `outer.new Y(…)`, `new Y(…) {}`, `this(…)`, `super(…)`, `outer.super(…)`, a record's constructors and `::new` of a simple, qualified, generic or annotated type: a place in the answer;
  - an enum constant and a `super()` that nobody wrote: no place. The answer for such a constructor says that it is not complete (`ImplicitUses`), as before;
  - `X.Y[]::new`: none, since it runs no constructor.
- **A guard for later raises:** a query alone can change what is stored of the same bytes, and nothing asked for a raise of `SUMMARISER_VERSION` then. A test pins a digest of the two queries, comments left out.
- **What it does not see:** a change of `extract.rs`, which the goldens and review catch as before.
- **Reuse considered:** the one function that reads a type's simple name; the javac recordings and their differential.
- **Accept:**
  - [x] `tests/fixtures/javac/proofs/b/Constructors.java` has each form, and the recording now also says where a constructor runs without a name bound to it (`run` lines; `tools/javac-bindings/JavacBindings.java`): `proofs::should_match_javac_when_any_name_or_declaration_of_the_project_is_asked` refuses an answer that says `complete` and leaves such a place out. Before the fix 12 places were missing, 11 of them with `complete`; now none, there or in the `shop` and `generated` projects
  - [x] `extract::tests::should_name_the_type_when_a_qualified_name_is_before_new`
  - [x] `indexer::tests::should_ask_for_a_raise_when_a_query_changes`, `should_tell_queries_apart_only_when_a_pattern_differs`
  - [x] every Java file of the corpus (52,258) with and without the fix: 1,351 creations were in no constructor's list: 2 in small, 1 in medium, 2 in lombok and 1,346 in large (of 40,538 method references there, in 722 files). No other site changes. A sample of 20 was read: each creates the type named
  - [x] five planted faults, each caught: without the new form, the owner's name for the type's, an enum's constructor or a `super()` said to be complete, a query changed without a raise
  - [x] runs on the bench corpus (small, `just bench`) and reports the metrics it affects: against IDX-73 no operation moves by more than 0.1 %; both commits together, against `main`: `index` 7.604 to 7.647 G and `open` 8.053 to 8.096 G (+0.6 and +0.5 %), the other six within 0.1 %
  - [x] `just precision small` and `just precision lombok`: no figure worse than its pin, no wrong proof, no wrong `complete`; `just bench-complete small` finds no place missed
- **Impact:** fewer wrong `complete`; `definition` and `hover` at such a place name the constructor; every worktree's sources are read once more (`SUMMARISER_VERSION`), one time for IDX-73 and this together; no protocol change.

#### IDX-75: The last operand of a `case` label before a lambda is in the answer
- **Depends on:** IDX-73. **Model:** deep. **Size:** S. **Parallel with:** any that leaves `extract.rs` alone.
- **Cites:** plan §2.1, §5.5; ver §7; ADR 0014; JLS 14.11.1, 15.27; IDX-07, IDX-73. **A wrong `complete=true`.**
- **Why:** `case A + B -> y -> y;` is the label `A + B` and the lambda `y -> y`. The grammar (tree-sitter-java-orchard 0.5.25) reads the label `A + (B -> y)` and the rule's value `y`, and the tree has no error. So `B` was a lambda's parameter to the index,
  which leaves those out: no answer had the use, and the references said `complete`. The same where a guard ends so: `when !b`, `when a && b`, `when i == b`, `when (Boolean) b`, `c ? d : B`, and `(b)` for `b`. Found by the review of PREC-06.
- **Do:** a lambda that a label or its guard ends in, outside parentheses and arguments, is none (what stands there is a constant or a `boolean`). Its parameter is a use like any other. The rule's real lambda has a parameter that the tree has for a value,
  so the names in its body stay possible uses of a field of that name. A guard's own lambda (`when p.test(x -> y)`) is one as before.
- **What was looked at and holds:** a label that ends in one name, a literal, a call, a cast to a primitive type or a pattern; a rule whose lambda has a block, several parameters or a written type; the groups after `:`. No other construct of the language has an expression before an arrow.
- **Not done:** a change of the grammar. Its rule for a label would have to leave lambdas out of the operands; the version in use says nothing about it.
- **Reuse considered:** the grammar's tree as it is, with one look down the right edge of each label.
- **Accept:**
  - [x] each form against javac's bindings, `tests/fixtures/javac/proofs/b/Labels.java`; `scopes::tests::should_find_only_the_lambda_past_the_arrow_when_a_label_is_read`; `extract::tests::should_keep_a_label_s_last_name_when_its_rule_gives_a_lambda`
  - [x] random programs with composed labels and guards before lambdas (`tests/definitions/local_generator.rs`), in the gate, and in 300 others: 149,441 uses that javac binds, none missing, no wrong proof
  - [x] every Java file of the corpus (52,258), indexed with the fix and without: **no label is read so, and no site differs**. No use was lost there; the form is legal and rare
  - [x] six planted faults, each caught: without the fix, for every lambda, for one label in another, without the guard, the cast or the assignment
  - [x] runs on the bench corpus (small, `just bench`) and reports the metrics it affects: instructions of `index` 7.647 G and of `open` 8.097 G, where IDX-74 has 7.647 and 8.096; since no site of a corpus differs, the figures of `just precision` cannot either
- **Impact:** fewer wrong `complete`; every worktree's sources are read once more (`SUMMARISER_VERSION`); no protocol change.

#### IDX-76: A logger's accessor counts among what may implement a method
- **Depends on:** IDX-68. **Model:** deep. **Size:** S. **Parallel with:** PROJ-06, whose rule asks the same function.
- **Cites:** plan §2.1; ver §7; ADR 0014, ADR 0043; IDX-52, IDX-64. **A wrong `complete=true`.**
- **Why:** with `lombok.log.fieldIsStatic = false`, `@Log @Getter abstract class S {}` has `getLog()`, so `abstract class M extends S implements I` implements `I.getLog()`. The implementations of that method were none, and `complete`: the rule asked the fields that are written, and no file writes the logger's.
  The same with `fluent` (`log()`), `@Data`, and `lombok.log.fieldName = audit`. Found by the review of PROJ-06.
- **Do:** whether an accessor of a type may have a name is asked in one place, `Snapshot::may_have_accessor`: of the written fields, a record's components, and each name that a logger may have where the type may have got one; any name where a `lombok.config` is not known. PROJ-06's proofs ask it too, so the two cannot disagree again.
  `fieldIsStatic` itself is not read: a logger counts whatever it says, which is too wide and never wrong.
- **Also:** of a field's letters beyond ASCII only the first one's case is open, as Lombok changes no other. Before, such a field could give any name.
- **Reuse considered:** `Settings`, which has the names since PROJ-06's first step.
- **Accept:**
  - [x] each form compiled with Lombok 1.18.38, with three beside them that stay `complete`: `tests/definitions/generated.rs::should_withhold_complete_when_a_logger_s_accessor_in_a_class_above_may_implement_the_method`; six of the ten failed before
  - [x] nine planted faults, eight caught: the logger not asked, or not where the type may hold anything; the configured names or `log` left out; no name without a verb, no `By`, no part of the field's name, another letter for one beyond ASCII taken as different. The ninth, a type that has a logger and accessors
    and nothing else, cannot come up before PROJ-06's second step, which has its own
  - [x] runs on the bench corpus: `just precision small` and `lombok` give every pinned figure as before; `just bench jfl-instructions small`, in millions, as PREC-05 left it: `references` 1,620, `definition` 714, `hover` 404, `name_tables` 36.0
- **Impact:** fewer wrong `complete`; no protocol change, nothing stored changes.

#### IDX-77: Five readings of the text go on to its end for each place
- **Depends on:** PREC-05. **Model:** standard. **Size:** S. **Parallel with:** any that leaves `scan.rs` alone.
- **Cites:** plan §1.7, §11; ADR 0015, ADR 0031.
- **Why:** the review of PREC-05 found one reading that was quadratic in a file that repeats an opening token, and it was given a window. These are older, found by reading `scan.rs`, `part.rs` and `resolve/`. None makes a wrong answer: a request is slow, or stops at its deadline.
- **Scope,** in this order:
  1. `types_of` reads the type arguments before a name back to where they open, at each place of the name (`> x` repeated). Any `definition` behind a value may meet it.
  2. `may_bind_locally` reads from each `(x,` to the end of its list, so one call `f(x, x, …)` of a member is quadratic.
  3. `declares_type_parameter` and `type_of_field` read a signature for each lookup, and the budget counts one step whatever its length.
  4. `opens_class_body` reads the arguments of each creation to their end (`implementations`, which looks at its deadline between them).
  5. `Code::opens_brace` reads a type's header from its start for each use in it (`implementations`).
- **Reuse considered:** the windows that `scan.rs` has (`DECLARATION`, `VALUE`, `CLAUSE_WINDOW`), past which the answer is the unsure one.
- **Accept:**
  - [ ] the lists of known ones in `scan::tests::should_read_no_more_than_a_window_when_a_token_is_repeated` and `should_read_a_window_for_each_place_when_the_types_of_a_repeated_name_are_asked` are empty; the other three are counted the same way
  - [ ] no figure of `just precision small` worse
- **Impact:** the time of an answer in a file made to be slow.

#### IDX-78: The files a name was found in are still read first after the view is listed again
- **Depends on:** LSP-21. **Model:** standard. **Size:** S. **Parallel with:** any that leaves `view_service.rs` alone.
- **Cites:** plan §2.1, §4.3; ver §2; LSP-09, LSP-21, IDX-09.
- **Why:** `should_never_send_an_empty_search_of_a_view_not_wholly_read_when_whole_is_asked` failed once, on a busy machine: the file called by the name was not read within two slices. The order of events: the view opens; a search notes which files to read first; the view is
  listed again; that dropped every note, so the slices went on in the order of the paths. A view that is not watched is listed again at each such request, so there the note never helped, and a look for a name that ran out of time looked at the same first files each time.
- **No wrong answer:** in that failure, and in each one made since, the search was refused ("ask again"). It took longer than it should.
- **What had the view listed again in that run is not known.** A refused watch gives the same failure every time, and the inotify instances of one user (128 here) are shared by all their programs, of which many ran then. The output does not show it. Load alone did not
  give it: 138 runs of that test.
- **Decided:** a new listing keeps the note. A file found stays first, though it may have changed: at worst it is read early. A deleted one is dropped; a new one is read by the listing itself. One looked at before the listing may have changed unheard, so it is waited for
  and looked at again, after those not looked at yet.
- **Also:** a file that was found and then changed was counted twice among those that may still write the name: one too many for each such file, never too few. It counts once now.
- **And the log says why a view is not watched:** `watch_refused` or `watch_lost` with the reason, once per open view, with no path, so that the next such failure names its cause. It goes the way of the daemon's other warnings (its stderr), as no `tracing` subscriber is
  installed yet. A user with no inotify instance left reads `limit_reached` there from IDX-80 on (`io` before it). A filesystem that cannot be watched has no line: `jfl/status` says that the view is not watched, there as elsewhere.
- **The views model stays as it is:** which file a slice takes is open in it.
- **Reuse considered:** the sets the look already has; no dependency.
- **Accept:** (`crates/jfl-application/tests/view_service.rs`)
  - [x] `should_read_the_file_called_by_the_name_first_when_the_view_is_listed_again`, `should_go_on_with_the_look_for_a_name_when_each_request_lists_the_view_again`,
    `should_keep_only_the_files_left_in_the_look_for_a_name_when_some_are_deleted_changed_and_read`
  - [x] the test that failed, with every watch refused (by hand, in a user namespace): fails before, passes after; when it fails it now says whether the view was watched
  - [x] `should_say_once_why_a_view_is_not_watched_when_its_watch_is_refused_or_lost`, `should_say_that_a_watch_was_lost_when_the_view_had_one_and_its_root_is_mounted_over`; the daemon's log has the line once (by hand, as above)
  - [x] each of 18 planted faults is caught
- **Impact:** a search or a list of references in a view that is not watched, or that Git changes while it is read, gets its files as soon as in any other. No protocol change.

#### IDX-79: The slices' test in a view that is not watched
- **Depends on:** IDX-09. **Model:** standard. **Size:** S. **Parallel with:** any.
- **Cites:** plan §4.3; ver §2; IDX-09.
- **Why:** `should_answer_a_request_between_the_slices_of_a_settle_when_the_view_is_large` failed once, in the run of IDX-78: five generations where it expected four. The view was listed again between the open and the last slice, which publishes a generation of its own. The
  product may do that; the test promised that only slices publish. What had it listed again is not known, as in IDX-78; a watch refused at the open and set up again before the last slice gives the same failure every time.
- **Decided:** the test reads from each answer how many files it has and whether the view is watched. The count is exact as before: the open's generation, one per slice, and one more
  where the view was not watched and then is, which lists it again. Each answer has whole slices. A view that is listed again although it is watched still fails, and the failure shows it.
- **Reuse considered:** the reasons the answer already gives.
- **Accept:**
  - [x] the exact rule, one generation per listing and one per slice, with no daemon and no clock: `crates/jfl-application/tests/view_service.rs::should_publish_one_generation_per_listing_and_one_per_slice_when_the_view_is_not_watched`
  - [x] the daemon's test passes watched, with the watch refused at first (set up again before the first, second and third slice), and with it refused all the time (the last two by hand, in a user namespace)
- **Impact:** tests only.

#### IDX-80: A watch refused because an instance or a descriptor ran out says that a limit was reached
- **Depends on:** IDX-78. **Model:** standard. **Size:** XS. **Parallel with:** any that leaves `jfl-adapter-fs` alone.
- **Cites:** plan §4.3; ver §2; IDX-06, IDX-78.
- **Why:** the log's reason for an unwatched view was `io` where no inotify instance was left, which sends the reader to the disk. Linux gives `EMFILE` for that and for a process with no file descriptor left; only `ENOSPC`, no watch left, was read as a limit.
- **What the reason changes:** the word in the log, and nothing else. A refused watch leaves the view unwatched, tried again and never `complete` whatever the reason; no hint, retry or status looks at it, and no text gives advice by it.
- **Decided:** `limit_reached` for `EMFILE` too. It is true for both causes, and one error number cannot say more; a word for either would be wrong for the other. What to look at is at `WatchErrorKind::LimitReached`: `fs.inotify.max_user_watches`,
  `fs.inotify.max_user_instances`, `ulimit -n`. jfl changes neither of the first two, and the third only on macOS, as before (IDX-21).
- **The mount table is opened before the first watch,** so with no descriptor left it is what fails. Its error was always `io`; it is read by the same rule now.
- **Reuse considered:** the reason there is; no dependency.
- **Accept:**
  - [x] the errors of both ways to a refusal: `watch::tests::should_say_that_a_limit_was_reached_when_none_is_left_of_what_a_watch_needs`. No test uses up a real limit
- **Impact:** a word in the daemon's log.

#### IDX-81: What implements an annotation's element is listed
- **Depends on:** PROJ-06 (S3b, whose review found it). **Model:** standard. **Size:** XS. **Parallel with:** any that leaves `implementations.rs` alone.
- **Cites:** plan §2.1; ver §2; ADR 0014; LSP-03, IDX-53. **A wrong `complete=true`.**
- **Why:** an annotation's type is an interface (JLS 9.6), so `class W implements T` may implement the element `int getArea()` of `@interface T`. The query took a method alone for a method: an element had no implementations, and the answer was `complete`.
- **Do:** an element is asked as an interface's method is: what a class above lends and what an accessor implements count too. **Every kind of declaration is named where the target is read, with no rule for the rest,** so a new kind does not compile until its answer is decided. A constructor, a field, an enum's
  constant and a record's component have none, and that is the whole answer.
- **Left:** the references of an element had a gap of the same shape: IDX-82.
- **Reuse considered:** the query as it is; no dependency.
- **Accept:**
  - [x] a written method, a lent one, a local and an anonymous class and an accessor, in a view that javac with Lombok compiles: `tests/definitions/implementations.rs::should_list_what_implements_an_element_when_an_annotation_s_is_asked`, which fails without the change
  - [x] the kinds that nothing implements: `should_be_complete_with_nothing_when_the_target_is_of_a_kind_that_nothing_implements`
  - [x] four planted faults, one a changed line, all caught
- **Impact:** a wrong `complete` less; no protocol change, nothing stored changes.

#### IDX-82: Lombok's call of an annotation's element withholds `complete`
- **Depends on:** IDX-81, which found it. **Model:** standard. **Size:** XS. **Parallel with:** any that leaves `generators.rs` alone.
- **Cites:** plan §2.1; ver §2; ADR 0014; IDX-52. **A wrong `complete=true`.**
- **Why:** `@Cleanup var r = open()` calls `close()` on a value whose type the file does not name, and `@Locked` calls `lock()` and `unlock()` so, on what `readLock()` returns too. The references of a method of the name were not `complete`, and those of an annotation's element were: with `@interface T { int close(); }`
  javac writes the call of `T.close`, and no answer had it.
- **Do:** `calls_unwritten` takes for a method what the rest of the crate does (`other_names::is_method`), an element included. The other rules that leave elements out are right to: an element is always abstract, so no type lends it to a call.
- **Reuse considered:** `is_method`; no dependency.
- **Accept:**
  - [x] each feature compiled with Lombok 1.18.38 and read back: `tests/definitions/generated.rs::should_withhold_complete_when_lombok_calls_an_annotation_s_element`, with one beside them that calls nothing
- **Impact:** a wrong `complete` less; no protocol change, nothing stored changes.

#### IDX-72: A generation's first query looks at each file's names once
- **Depends on:** IDX-68; part B also on PROJ-06's rule, whose code it shares. **Model:** deep. **Size:** M. **Parallel with:** any that leaves the part's file alone.
- **Cites:** plan §1.7, §5.5, §16; ADR 0031; IDX-18, IDX-37, IDX-52, IDX-66, IDX-68.
- **Why:** `jfl-instructions`' `name_tables` on small is 36.67 million instructions, 7.8 % over its baseline of 34.02, and `bench-gate` fails at 10 %. Rules to come add work for each file. The baseline stays where it is.
- **Where it goes** (callgrind, a build of IDX-66's before its last step): the table of declared names 21.3 million, what `facts` asks about each file about 7.9, the query itself 3.9, parents and children 2.0.
- **Three parts, each a commit of its own; no answer changes:**
  - **A.** `Answer::settings` took the file name of every path of the generation to find each `lombok.config`. A file's summary tells most of them apart. A profile of main showed 0.585 million instructions there, 0.547 of them to cut the name out of its path: what IDX-68 had added. They are 0.015 now, and `name_tables` goes from 36.75 to 36.12 million, 6.2 % over the baseline; the other seven operations move by less than 0.03 %.
  - **B.** What a file that uses a processor is asked. A profile of the lombok corpus: `facts` was 310 of the 410 million instructions, and the most of it was not PROJ-06's `added_members` but `passes_on`, older than it: for every annotation it cut the last segment out of every import (460,000 times, 95 million before anything was compared).
    - Now it does so only where an import, the file's package or the annotation's own name is of a package that passes one on. Three smaller ones of the kind: the set of what Lombok writes is given its first list once, the names that an on-demand import of Lombok's leaves open are gathered only where there is one, and an annotation
      that puts nothing is not looked up in the declarations' heads. For every file: the sites are searched for an annotation only when the package is a processor's.
    - `name_tables` on lombok goes from 409.7 to 256.7 million (-37 %), on small from 36.21 to 36.03. The other seven operations move by less than 0.05 %.
    - **Tried and taken out:** one walk of a file's distinct strings to tell whether `generator` has anything to find. On small it took 36.21 to 41.16 million: there are three times as many strings as names that `generator` asks about.
  - **C.** A new name is hashed to be looked up, again to be put in, and again each time the map grows; and it is stored twice. Two forms, both measured: **C1** makes room in the map for every declaration beforehand; **C2** is a map of slots (`hashbrown`'s table, without its default hasher) with each hash beside its slot and
    the text read from the name table. **Open:** which of the two. IDX-37 replaces the same map, so it waits until that card's time is known; C2 only if it is clearly better in instructions and in memory.
- **Not done:** what `facts` finds kept in the stored summary. It would change the store's format, and make every change of the processor table read all sources again.
- **Reuse considered:** `hashbrown`, the map std itself uses, in `Cargo.lock` already for the tools; std's keyed hasher stays, since names come from untrusted sources.
- **Accept:**
  - [x] A: a profile of main before, and `name_tables` before and after; a config without a summary still counts as one that may say anything, and no other file does:
    `tests/view_service.rs::should_count_only_a_config_as_one_when_files_have_no_summary`, which passes on the code before too; eight planted faults, each caught
  - [x] B: every fact of every Java file of small, medium, lombok and large the same with the old code and the new (52,258 files, with a program that is not kept); each figure of `just precision small` and `just precision lombok` the same; which types pass an annotation on, by each way to write it:
    `processors::tests::should_say_which_types_pass_an_annotation_on_when_it_is_written_in_any_way`; fourteen planted faults, each caught
  - [ ] C: instructions and memory of both forms beside main's; an updated snapshot answers as a fresh one; the dependency's reason in the commit, and `deny.toml` with it
  - [ ] each (A and B: done): `open`, `definition`, `hover`, `references` and `symbols` not slower; `just precision small` and `just bench-complete small` unchanged
  - [ ] (A: done, on small; B: on small and lombok) runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** speed of the first query after a change; no answer.

#### IDX-66: Groovy's library puts an interface on an object, asked by any language
- **Depends on:** IDX-55. **Model:** deep. **Size:** S. **Parallel with:** any that leaves `other_names.rs` and `queries/snapshot.rs` alone.
- **Cites:** plan §2.1; ADR 0014; IDX-55. **A wrong `complete=true`.**
- **Why:** a method counts as used by any Groovy file that may put an interface on an object, told by four words (IDX-55). Its review looked for the syntax and for `ProxyGenerator`. Others do the same, and each of these programs ran a method that no file names (2026-12-25, Groovy 3.0.24 and 5.0.0):
  - from Groovy: `new ProxyGeneratorAdapter(…).delegatingProxy(o, [:])`, `Traits.getAsType(o, Runnable)`, and `instantiateDelegate`, `instantiateDelegateWithBaseClass` or `delegatingProxy` on a generator that a Java class holds, where the Groovy file has none of the
    classes' names;
  - **from Java, or Kotlin (2.0.21):** the same calls, and `DefaultGroovyMethods.asType(o, Runnable.class)` or `ScriptBytecodeAdapter.asType`, by a class below either too. No Java file was looked at for this. The proxy calls `private` methods as well.
- **Do:** seven names count in a file of any language, Java's by the names of its summary: the two classes', the three methods' that take the object, `getAsType` and `withTraits`. `asType` alone is common (25 Java files of the corpora have it, none for Groovy's), so outside
  Groovy it counts only in a file that also writes `groovy`, as one that names either class does; a Java class below one of the two counts by itself. A Java file that counts gives `ImplicitUses` to every method of the view.
- **What the list rests on:** the callers of `Proxy.newProxyInstance`, `ProxyGenerator`, `ProxyGeneratorAdapter` and `getAsType` in Groovy's own JARs, 3.0.24 and 5.0.0: everything else wraps a closure. `MockFor` and `StubFor` make one inside the library, which plan §2.1 has as a premise;
  so are reflection (`invokeMethod(o, "asType", …)`) and the JDK's own proxies.
- **What it costs:** no file of the four corpora on this machine has one of the seven names, and none has `asType` with `groovy`, so no share moves. Every distinct name of every Java file is looked at, by its length first. Asking for each word in turn took `name_tables` from 35.85 to
  41.68 million instructions on small, and one pass to 37.97; `generates_members` walked every declaration's annotations again after `generator` had found none of a known processor's, Lombok's included, and no longer does: 36.09. `open`, `definition`, `hover`, `references` and `symbols` move by less than 0.02 %.
- **Reuse considered:** IDX-55's `forwards`; the snapshot's per-file facts (IDX-58's `writes`).
- **Accept:**
  - [x] the cases fail before and pass after, in Groovy, Java and Kotlin; an `asType` of another library stays `complete`, and so does a field: twelve cases, two of them another library's, of `public` and `private` methods, and five more in Groovy. Of 33 planted faults one survived (the rule for a Java file applied to fields), which
    the field's check now fails
  - [x] the three tiers before and after, `complete` of 400 for references of types, methods and fields: small 395, 358, 350; medium 0, 0, 0, and without its AspectJ files 384, 0, 336; large 389, 0, 0; the same before, and no place missed. `just precision small`: `references_complete` 85.64 and
    `definitions_complete` 31.50, both as before
  - [ ] Groovy 2.5 and 4: the same programs (their JARs are not on the machine yet)
- **Impact:** fewer wrong `complete`; no protocol change; the names of other languages' files are read again (their version is 8).

#### IDX-62: Words of a Groovy file that cost a whole codebase
- **Depends on:** IDX-52, LSP-06, IDX-66; before IDX-61. **Model:** deep. **Size:** M. **Parallel with:** any that leaves `other_names.rs` and `languages.rs` alone.
- **Cites:** plan §2.1; ADR 0014, ADR 0031; IDX-34, IDX-55; `doc/bench/README.md`, "When `precision` is red".
- **Why:** a Groovy file that holds the word `as`, `asType`, `withTraits` or `ProxyGenerator` anywhere may put an interface on an object, so it withholds `complete` from **every method** it can see (IDX-55); one that holds a word of a
  transform (`extensions`, `Lazy`, 50 more) from **every method and field** (IDX-34). One such file is enough. Small has none, and small is all that the pin holds.
- **Measured (2026-12-24, `just bench-complete`, references of 400 methods and 400 fields; the corpora's files as `read_names` reads them):**

  | | small | medium without its AspectJ files | large |
  |:--|--:|--:|--:|
  | methods withheld for other languages' files before IDX-55, and since | 11 → 16 (23 at IDX-55) | **20 → 400** | 400 → 400 |
  | Groovy sources, and those with a coercion word | 4, 0 | 17, **1** | 123, 50 |
  | those with a transform's word | 0 | 0 | 7 |
  | build scripts below a `src/`, which count as sources; with either word | 27, 0 | 0, 0 | 35, 6 |
  | methods and fields `complete` today | 331, 354 | **0**, 336 | 0, 0 |
  | the same when no word in a comment or a string counts | 331, 354 | **216, 348** | 0, 0 |
  | and `extensions` only as an attribute | the same | the same | 0, **349** |
  | and no coercion counts at all, the most that any rule for them can give | the same | the same | **127**, 349 |

  - **Medium's one file** is a test resource (`spring-test/…/DefaultScriptDetectionXmlSupersedesGroovySpringContextTestsContext.groovy`), and its word is in a comment: "picked up as the default".
  - **Large's** are all in its build tools. In 22 of the 55 files with a coercion word it stands only in a comment or a string; no import has it. Most real coercions are to `Set`, `String` and arrays. Of the nine files with a transform's word,
    eight hold `extensions`, in code only after a `.`, and one the word `Lazy` in a string.
  - The figures of the last three rows are of scratch builds with a rough reading of Groovy's comments and strings: what the rules may give, not what they prove.
- **The rule: a word in a comment of a Groovy file does not count,** neither one that may put an interface on an object nor one that has code generated, and a comment's `up as the default`
  gives `up`, by which Groovy calls `setUp`, no other name (three methods of medium's sample). A word in a string counts, as before, and so does one in an import. The
  comments are told by a lexer of their own (`groovy_comments.rs`), certain up to its first doubt; every word after a doubt counts. The doubts, each with a program that ran a method inside what a simpler reading takes for a comment or a string, are in its
  documentation and in its table of texts; the file's escapes that may spell a name hide it whole before that, as before. A GSP counts whole.
- **What the review broke** (2026-12-25, Groovy 3.0.24 with its own grammar and with 2.5's, and 5.0.0), and so is a doubt: a `#!` after blanks; and `p '''make' k as Runnable // \d '''`, which Groovy reads as `p('').make(k as Runnable)`, since no
  version has the escape. On generated texts against the lexers of 3.0.24 and 5.0.0 a prototype with both freed one `as` wrongly in 75,186 texts, in a text that cannot parse; brackets that do not match are now a doubt too.
- **The lexer against Groovy's own** (2026-12-25; 3.0.24's, 5.0.0's, and 2.5's grammar as 3.0.24 still has it), by where each comment starts and ends:
  - **no comment that Groovy's lexer does not have at the same place:** in the 721 Groovy files and Gradle scripts of the four corpora that hold `//` or `/*`, 3,689 comments; and in 7.2 million generated texts, of which each lexer accepts 1.3 to 1.8 million. The same
    comparison finds comments that are none once a doubt is taken out: `#`, `/`, `$/`, a fourth quote, an unknown escape, brackets that do not match, a `\r`;
  - **the other way round 623 of the files' comments, in 52 files, are not found:** all are after a doubt, most of them after a slashy string (`/lucene-.*/`), and count as before. So it is in the generated texts, or in a string without its end.
- **What it gives** (2026-12-25), references `complete` of 400, 474b7b4 and this commit each by a program of its own: medium without its AspectJ files 0 → **258** methods and 336 → **348** fields, types 384 both times; small (395 types, 358 methods, 350 fields) and
  large (389, 0, 0) as before; no place missed on any. On large each of 22 files still withholds every method, and strings and
  `project.extensions` every field: IDX-67.
- **Not done, with the program that breaks it:**
  - **A coercion to a type that cannot take the method.** An array lends: `[o] as Runnable[]` coerces each element. A JDK type is not known by its name: in a class below a library's class with a nested `Set`, `as Set` means that one, even with
    `import java.util.Set`. Only an array of a primitive is sure, and it frees no file by itself.
  - **A coercion of a literal** (`[…] as T`, `{…} as T`): it wraps the literal, and no program tried broke it; it leaves 13 of large's 22 files, so it gives no answer back.
  - **A file that cannot see the target's module.** Large's Groovy files are in an included build and do not see the server's classes, but no source text proves it: a composite build substitutes modules in either direction, and only
    Gradle's model says which classes are on whose path. That is M3's (PROJ-01), and the way to large's methods. `buildSrc` and scripts outside a `src/` are told apart already.
- **A pin on a larger codebase:** `references of methods` and `of fields` `complete` on **medium without its AspectJ files**, 400 of each by the fixed seed, in `bench.yml`'s `precision` job, with no deadline, and that ripgrep finds no missed place. It needs no second build,
  since `just precision small` builds the same bench, but it fetches medium itself (46 MiB packed): `bench-gate` does so in another job, on another machine. The run took 62 s on the 4 vCPU sandbox; 1.5 to 2 minutes with the fetch is an estimate, not
  timed on the runner. Large stays out: 6.5 to 7 minutes a push for a figure that moves by a few.
- **Reuse considered:** `kotlin_comments.rs`' shape and its harness; IDX-54's `Header` for Groovy, which leaves comments in.
- **Accept:**
  - [x] the cases of IDX-34 and IDX-55 stay as they are, and each doubt has the text that breaks the rule without it. Of 30 planted faults one is left, which changes nothing: no name starts where a comment does
  - [ ] those texts run on the four versions: **open for 2.5 and 4**, whose JARs are not on the machine yet
  - [x] the lexer against Groovy's own, on generated texts and on the corpora's files: no place taken for a comment that is none
  - [x] the three tiers before and after, and the pin: 258 and 348, one less allowed. `just bench-complete medium-without-aspectj plant` is red with 3,323 missed; as the plant was, it passed, since every file that names a target is listed
- **Impact:** a larger share of `complete` for methods beside Groovy files; none elsewhere. The names of other languages' files are read again (their version is 9).

#### IDX-67: Fields beside large's Groovy files: words in strings, and `extensions`
- **Depends on:** IDX-62. **Model:** deep. **Size:** M. **Parallel with:** any that leaves `other_names.rs` and `groovy_comments.rs` alone.
- **Cites:** plan §2.1; ADR 0014, ADR 0043; IDX-34, IDX-62.
- **Why:** on large no reference to a field is `complete`. Freeing what follows gives 0 → **352** of 400 (words replaced in a scratch copy, 2026-12-25); the methods stay at 0. It pays only as a set: any one word left withholds every field.
- **The words left on large after IDX-62:** ten `extensions` in code, each `.extensions.getByType`, `.getByName` or `.configure`; and four in strings: `"Lazy Configuration"` in the comment of a build file that a test writes, `project.extensions.getByName` twice in such a file, and
  `different extensions: [asciidoc, mdx]` in a message.
- **`extensions`, in the narrow form only:** `.extensions.` followed by `getByType`, `findByType`, `getByName`, `findByName`, `configure` or `create`, Gradle's container, which no list or map has. After a dot alone it does reach the attribute (IDX-62's review, run on 3.0.24 and 5.0.0):
  `m.extensions = […]`, then `new ASTTransformationCustomizer(m, CompileStatic)`; so do `m?.extensions`, `[m]*.extensions`, `m.extensions << 'x'` and `m.extensions.add('x')`. Each of the six names needs a program that fails to.
- **Strings:** a word in one may name a transform (`'groovy.transform.ToString'`, also split, joined or tokenised from longer text), or be code that is evaluated. So a string's word may only be free where nothing evaluates text or customises a compiler:
  - **the guard over the whole view:** any file, of any language, unread ones included, that names an evaluator (`Eval`, `GroovyShell`, `GroovyClassLoader`, `GroovyScriptEngine`, `TemplateEngine` and its kinds, `parseClass`, `javax.script`) or a customiser makes every string count.
    Large names one: `SimpleTemplateEngine`, in two Java files of its build tools, and a template with `@ToString` in it ran a getter that no file names. So under this guard large stays at 0;
  - **an idea for a review to break: the two are different.** Text evaluated at run time, with its transforms, is plan §2.1's premise (code made from strings), so an evaluator needs only the guard of its own file. Only a compiler customiser
    (`ASTTransformationCustomizer`, `CompilerConfiguration`, a configuration script's `withConfig`) applies a transform to the view's own classes, so only that needs the guard over the view. Large names none of the three as Groovy's: its `withConfig` (24 Java files) is a method of its own.
    To settle first: whether the premise's words, "an interface put on an object … by code made from strings", hold for a transform in such text; if not, that is the owner's to say.
- **Unread files:** five `build.gradle` files of large (`lang-painless`, `eql`, `esql`, `kql`, `sql`) cannot be read as names, so they would set the guard. The cause is one spelling, `'\\1'` and `'\\Q…'` in `ant.replaceregexp`:
  each backslash is looked at alone, so the second one seems to start an octal escape or an unknown one. A lexer that knows the string's start reads the two as one, so the file could be read; before the first doubt only, and not where Groovy 2.5 reads `\u` first.
- **Reuse considered:** `groovy_comments.rs`, which reads the strings already; IDX-62's plan and review.
- **Accept:**
  - [ ] each rule has the program that breaks the rule one step narrower, run on Groovy 2.5, 3, 4 and 5
  - [ ] an edit that adds the first evaluator or customiser of the view withdraws `complete` in the next answer
  - [ ] the three tiers before and after
- **Impact:** a larger share of `complete` for fields beside Gradle's Groovy sources.

#### IDX-61: A narrower guard for `javax.inject` and for benchmarks
- **Depends on:** IDX-52; after IDX-58 and IDX-62. **Model:** deep. **Size:** S. **Parallel with:** any that leaves `jfl-lang-java`'s `processors` and `queries/generators.rs` alone.
- **Cites:** plan §2.1; ADR 0014, ADR 0043; IDX-52.
- **Why:** 84 of the 85 answers that IDX-52 withdrew on small were right (its card), 0.71 points of `references_complete`. **What would give back the largest part, measured in a scratch copy:** with the Kotlin build logic counted for no
  processor 85.64 becomes 86.30, of the 86.35 before (83 answers).
  Of the first version's 36, 35 were right. 31 are lost to Kotlin build logic that imports `javax.inject.Inject`, by which Gradle injects at run time and generates no source.
- **What limits it:** a file that names `javax.inject` alone, with no processor's name in any source, does feed a generator (Micronaut 4.7 through kapt, IDX-52's second review:
  `…::should_count_a_kotlin_file_when_it_names_a_processor_by_an_alias` has the program). So the absence of a processor's name in the sources proves nothing.
- **Candidates:**
  - **Kotlin build logic counts for no processor,** within bounds (the fourth review, by reading): only for a target outside build logic, and only for the files under a root `buildSrc`, or of a build that is included solely inside `pluginManagement { }`.
    Any other included build may be a library that the main build depends on, with kapt of its own; "below another settings file" would open the Micronaut hole again. It also needs the premise the code has already, that such a build
    does not compile the main sources (`srcDir("../src/main/java")`). On small the files are in `gradle/base` and `gradle/plugins`, which are included builds: what the bounded rule gives there is to be measured.
  - **`javax.inject` and `jakarta.inject` are an API that several processors read** (Dagger, Micronaut), not a processor. They could count only in a view where one of those is used. What shows that is open: Dagger can read a class that
    names `javax.inject` alone, and a build plugin can add the processor, so a build script without its name proves nothing. The project model knows a module's processor path; without it the guard stays.
  - **A benchmark's harness uses only** the methods that carry JMH's annotations, `@Param` fields and the constants of their types, the state classes with their constructors, and what `@AuxCounters` covers. The guard could take these
    instead of all that the file declares, and an enum only where a `@Param` field has it for a type. That gives four of the five others back.
- **Reuse considered:** `FileFacts` and the reached types of IDX-52; the harness that JMH's own generator writes, to check each kind against.
- **Accept:**
  - [ ] each kind the narrower rule leaves out shown unused in a harness that JMH's generator writes, and IDX-52's cases unchanged
  - [ ] for `javax.inject`, a rule that no build setup breaks, or the reason why there is none
- **Impact:** a share of `complete` where build logic is written in Kotlin; none elsewhere.

#### IDX-54: A narrower rule for a method lent by another JVM language
- **Depends on:** IDX-55. **Model:** deep. **Size:** M. **Parallel with:** any that leaves `other_names` alone.
- **Cites:** plan §1.4, §2.1; ADR 0014; IDX-34, IDX-55.
- **Why:** IDX-55 withholds `complete` for every file that names the method's type or one below it, and most only use it. Counting the files that name the type itself, without the types
  below it, took small from 331 to 313 complete answers of 400, more than all of IDX-53 did.
- **The rule:** each name has one more bit, as `RENAMED` is kept: a place of it may be in a class's header, a supertype's or the class's own (`supertypes.rs`). **Doubt is a yes:** a place is ruled out only when what stands before it is on a list of what no supertype
  follows, in Kotlin, Groovy and a `.jte` template. Every place of the other languages counts, Scala's too. It reads back at most 1,024 bytes, 16 qualifiers and 16 comments; further is a doubt.
- **What a sketch got wrong**, found by asking each language's own parser about generated texts: `` class `(a` : Base() ``, `@[Ann] Base()`, `: (Base)`, `: suspend a.Base` in Kotlin, and `1new Base() {}` in Groovy. Each is a
  case of `supertypes::tests`. **Not told apart**, so counted: `fun f(): Base` from `class K(): Base`.
- **What the parsers could not show, the random programs did:** with a bit for supertypes alone 9 implementations answers of 24,000 programs were wrong. `class S extends g.Big implements Shape {}` in Java gets `Shape`'s method from
  Groovy's `Big`, whose file has `Big` only where it declares it. So a type's own declaration is in the bit.
- **Checked against the parsers** (2026-12-24, by a harness outside the repository, since it takes the compilers' jars): of generated texts that parse without an error, 122,704 of Kotlin (2.0.21), 12,502 of Groovy (3.0.24) and
  37,130 of Java (21) have the name in a header, and none is missed; nor is one of the 430 supertypes in the 629 Kotlin files of the bench repositories. In Kotlin texts with a syntax error 114 of 256,486 are: a file refused by the version that builds it has no classes.
- **What it gives** (`just precision small`): `references_complete` 84.17 to **85.33**, within 1 point of IDX-53's 86.09; no other figure moves. `just bench-complete small`: methods 329 to 332 of 400, as before IDX-55.
- **What it costs** (`just bench jfl-instructions small`): `open` 0.7 % more instructions, for the look at what is before each name; nothing else moves by 0.1 %.
- **Newer syntax is a premise** (plan §2.1). What Kotlin 2.1 to 2.3 adds that is known (`@all:Ann`, context parameters, `$$"…"`) puts nothing on the list before a supertype.
- **Reviewed independently** (2026-12-24), with a second generator and more versions: Kotlin 2.0.21, 2.3.21 and 2.5.0; Groovy 2.5.23, 3.0.24, 4.0.28, 5.0.0, 5.1.3 and 6.0.2; javac 21; jte 3.2.1. No parser reads a header without an error that
  the rule misses. **One wrong `complete` found and closed:** javac and Groovy 2.5 read an escape before they look for comments, so in `extends /* c \u002a/ Base` the comment's end was not seen. A Groovy or `.jte` file with a `\u` anywhere has no list
  now: a pattern for the escapes of `/` and `*` would also have to know `\uu002a`.
- **Left:** a return type, and Scala. `@param Base b` in a `.jte` file and `@param b: Base` in a `.kte` one still count, since `param` reads as an annotation: the commonest way a template names a type, so a possible gain. IDX-55's other rule, that Kotlin and Groovy lend no method that is not `public`, is also open for Scala.
- **Also:** a type whose constructors are all `private` cannot be extended from another file, and is not told apart today.
- **Reuse considered:** `OtherNames`, which could keep one more bit for each name, as it does for a rename.
- **Accept:**
  - [x] every case of IDX-55's test stays withheld, each shape run with its language's compiler: `crates/jfl-composition/tests/definitions/lent.rs::should_count_a_file_of_another_language_when_it_may_lend_the_method`, with one
    more, whose supertype is behind a comment and an annotation, and quoted (kotlinc 2.0.21, run)
  - [x] a file that only uses the type withholds nothing (the same test), and the share on small is within 1 point of IDX-53's (above)
  - [x] each place and each doubt: `supertypes::tests`; a file that gives a type another name or has members generated: `other_names::tests::should_take_every_name_for_a_supertype_when_the_file_may_give_a_class_one_elsewhere`
  - [x] random programs beside Groovy, as IDX-55's: 48,000 seeds, of which 13,407 give programs that compile; 4,271 methods lent, no wrong `complete`
- **Impact:** the completeness of references and hover beside other JVM languages.

#### IDX-48: Narrower rules for AspectJ files and for constructors beside Groovy
- **Depends on:** IDX-34 (after M1). **Model:** deep. **Size:** M. **Parallel with:** any that leaves the references query's completeness alone.
- **Cites:** plan §2.1; ADR 0014; IDX-16, IDX-34.
- **Why:** two of IDX-34's rules are safe and blunt. Every `.aj` file counts for every target, so the 13 in one module of spring-framework
  keep the whole repository incomplete, whatever the owner decides on processors. And every constructor stays incomplete beside one Groovy source file: junit-framework has 4,
  elasticsearch 123.
- **AspectJ, what is known** (reasoned from the language, **nothing run yet**):
  - **`declare parents`** gives a Java class a supertype. A call in Java then binds to a member it did not have, and a default method of an added interface can win an
    overload. What it can touch is a member of that supertype or of its ancestors. The supertype is written by name; the classes may be a
    pattern (`declare parents: @Configurable * implements ConfigurableObject;`), so they cannot be listed from the text.
  - **An inter-type member** (`public Object Foo.bar()`) adds a member whose name is a token of the file.
  - **A pointcut by pattern** (`execution(@Cacheable * *(..))`, `call(* get*(..))`) names no method it matches. It is no reference as an import
    `a.*` is none, but it does run code at the member: a premise to be written, not a proof.
  - **A candidate:** read an `.aj` file by token as the others, and let it count without a hit only when it holds `declare parents` and a type it names has, or inherits, a member of the
    target's name. 3 of the 13 have `declare parents`. By IDX-34's count this would free at most 91 % of types and 69 % of
    methods on spring-framework. `declare parents` inside a string or built from an escape, `privileged` aspects, `@AspectJ` annotations in `.java` (`@DeclareParents`) and aspects woven from a library
    are to be looked at first.
- **Constructors beside Groovy, what is known:** a list or map is coerced where a property, a field or a typed variable of the type is assigned: `b.dim = [1, 2]`, `new Bean(dim: [1, 2])` *(the first run)*; a list
  passed to a method is not *(run)*. So a Groovy file can call the constructor unnamed only if it names a field, a setter's property or
  an element whose type is the target's. **A candidate:** count the file when it holds one of those names. A typed variable names the type.
- **Weighed:** by module, once the project model says what each module sees (PROJ-02): sound for both, and it may be enough.
- **Reuse considered:** at intake.
- **Accept:**
  - [ ] each narrower rule written with the case that breaks the one below it, run with `ajc` and `groovyc`, before the code
  - [ ] a mixed fixture for each case; no `complete=true` that an aspect or a coercion makes wrong
  - [ ] the share of `complete` answers on medium, before and after (`just bench-complete medium`); no miss
  - [ ] plan §2.1 says what a pattern pointcut is to an answer
- **Impact:** `complete` in a repository with aspects or with Groovy tests.

**The memory lane** (BOOT-08; right after M1, beside lane PREC, ADR 0044, then lane PROJ, ADR 0047): IDX-23 with IDX-36, then IDX-37, then IDX-38.
IDX-29's card has the measurements and what each step should save. Not part of it: a change of allocator, and
one string table for all summaries.

#### IDX-36: Compact summaries in memory, one block each
- **Depends on:** IDX-23, with which it is designed and done, for one bump of the store's format. **Model:** deep.
  **Size:** M. **Parallel with:** lane PREC, IDX-13.
- **Cites:** plan §1.7, §5.5; fnd §6; ADR 0031; IDX-29's card.
- **Why:** on large, reference sites take 138 MiB, strings and spans 124 and declarations 50 of the 439 MiB in
  use, and size-class rounding about 28 (`doc/bench/README.md`, "Memory, part by part").
- **Scope:** `ReferenceSite` from 16 to about 8 to 10 bytes and `Declaration` from 80 to about 48 to 56, with what
  does not fit in the short form kept beside it, never cut; one block per summary, with the reference sites as a
  separate tail, so that IDX-38 can leave them on disk. A summary stays one self-contained value per key.
- **Reuse considered:** at intake: the store's codec and a zero-copy layout, before one of our own.
- **Accept:**
  - [ ] every summary golden and the round trip through the store unchanged in meaning; a value too large for the short form is kept whole (a test for each narrowed field)
  - [ ] the types' sizes pinned by a test; an old store refused and rebuilt
  - [ ] one large view measured part by part, before and after, in `doc/bench/README.md`; the cold index and the query rows no slower than `bench-gate` allows
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** speed (memory); the store's format (a cache), in IDX-23's bump.

#### IDX-37: Flat name tables
- **Depends on:** IDX-36. **Model:** deep. **Size:** M. **Parallel with:** lane PREC, IDX-13, IDX-14.
- **Cites:** plan §1.7, §5.5; ADR 0031; IDX-18's and IDX-29's cards.
- **Why:** a large view's name tables take 79 MiB: a boxed key, a slot and two lists per name. One sorted arena
  with offset arrays should save about 60, and every extra worktree pays for tables of its own.
- **Scope:** the flat tables, and an overlay beside them for an edit's update in place (IDX-18), folded in when
  it has grown.
- **Reuse considered:** the postings' sorted arena (IDX-08), the same shape; `fst` was weighed there.
- **Accept:**
  - [ ] the flat tables with an overlay answer as tables built afresh do, over random edits (a property test)
  - [ ] the freshness and symbol rows of plan §1.7 still within budget; the cost of an edit measured against IDX-18's
  - [ ] one large view and an extra worktree measured, before and after, in `doc/bench/README.md`
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** speed (memory).

#### IDX-38: The large tier's memory measured again; reference sites on disk only if still over
- **Depends on:** IDX-37. **Model:** deep. **Size:** L (S if the measurement is within budget). **Parallel with:** lane PREC, IDX-13, IDX-14.
- **Cites:** plan §1.7, §4, §5.5; ADR 0007, ADR 0014, ADR 0031; IDX-29's card.
- **Measure first:** `just bench jfl-worktrees large`, part by part as IDX-29 did. Within 250 MB: record it, close
  the waiver in plan §1.7 and stop. `rss_base` does not fill the cache of parsed trees, which holds up to about 14 MiB
  (1 MiB of text) and since PREC-11 does so after some 64 files, not only after large ones: add it.
- **Only if still over:** plan §5.5's large tier in the view service: reference sites stay in the store,
  declarations and postings in memory, and a query reads the summaries its name's postings list.
  `complete=true` must survive an entry that is evicted or unreadable: index it again, or say so.
- By IDX-29's arithmetic this may still leave about 255 to 275 MiB against 238. If so, the owner decides, with the
  numbers; the budget is not this card's to change.
- **Reuse considered:** the store's side of the tier, which IDX-08 built.
- **Accept:**
  - [ ] the measurement after IDX-37 in `doc/bench/README.md`, before any change
  - [ ] if built: no wrong `complete=true` when an entry is evicted, truncated or unreadable (tests), and references, hover and definition on large within plan §1.7
  - [ ] the row within 250 MB and the waiver closed in plan §1.7 and `doc/eval/m1.md`, or (owner) decided
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** speed (memory).

### Lane LSP: M1, the LSP carrier

The first carrier (ADR 0034): the engine of lane IDX reaches agents through `jfl lsp` and the LSP
plugin; LSP-06 is M1's gate and makes the bench gate blocking.

#### LSP-01: LSP adapter on `lsp-server` and the LSP conformance harness
- **Depends on:** IDX-03. **Model:** deep. **Size:** L. **Parallel with:** IDX-09, IDX-10.
- **Ordering:** started before DEC-02 by the owner's delegation (2026-11-17). DEC-02 now follows M1 (the owner, 2026-12-23).
- **Cites:** plan §2.5, §6.2, §11; ver §2, §4, §8; ADR 0020, ADR 0021.
- `jfl-adapter-lsp` on `lsp-server` 0.10 and `gen-lsp-types` 0.11 (exact pin): the synchronous main
  loop (notifications applied in order, requests on a bounded pool against a snapshot), framing
  through `jfl-protocol`'s bounded decoder, request ids of both types, error codes, cancellation
  bookkeeping. An in-process harness in rust-analyzer's slow-tests pattern (amended: on bounded byte
  pipes, not `Connection::memory()`; ADR 0020).
  The black-box LSP conformance level: a transcript runner (`fixtures/lsp/*.jsonl`, client lines
  sent, server lines expected with documented normalisation) driving a binary over stdio, and the
  `lsp-conformance` stage. First transcripts: framing errors, unknown method, notification without a
  response.
- **Reuse considered:** `lsp-server` + `gen-lsp-types` (ADR 0020); `tower-lsp-server` 0.24 the
  runner-up; `lsp-types`, `tower-lsp` and `async-lsp` rejected; `pytest-lsp` (Python in CI) not
  needed.
- **Decided (orchestrator, IDX-01 review):** the LSP server clamps a column past the line end to the
  line end, as LSP 3.17's `Position.character` requires (`ColumnPastLineEnd` carries
  `line_length`); the CLI refuses it (plan §2.3).
- **Decided (orchestrator, IDX-01 review):** echo the client's URI string as sent for a document it
  opened or named, not `FileUri`'s canonical form; a transcript test with `+` or `@` in a directory.
- **Decided (orchestrator, IDX-03 review):** result payloads take the typed path: `lsp_server::Message`
  frames requests, notifications and errors, but a response's result is serialized from
  `jfl-protocol`'s typed struct to the frame body and decoded with `codec::decode_response`, never
  round-tripped through `serde_json::Value` (`lsp_server::Response::result` is a `Value`: about
  20 ms against 9 ms for a 10,000-location response, `just bench-protocol`; plan §5.3). An oversized
  frame is reported by the decoder (`Progress::oversized`) and skipped; answer it with an error and
  carry on.
- **Done note (LSP-01):** `serve` runs one session: a reader thread over `jfl-protocol`'s decoder
  handing each message over a rendezvous channel, the synchronous main loop, a bounded pool
  (4 workers, a queue of 16) and a writer, all scoped threads (the crate's new `spawn` grant, fnd
  §2.4); input held in memory is bounded by frames (worst case in `server.rs`'s
  `INCOMING_CAPACITY`). The `Handler` trait applies notifications in order and answers a request
  now, on the pool against a snapshot, or `MethodNotFound`; a panic in the handler, the snapshot or
  a job is caught (`InternalError` for a request, a lost notification) and the session goes on.
  `$/cancelRequest` is the loop's own bookkeeping: a request cancelled in flight is answered
  `RequestCancelled`, one cancelled in the queue never starts, a later cancel is ignored; a request
  reusing an in-flight id is a null-id `InvalidRequest`. Parsing is one typed pass: a body that is
  not JSON is `ParseError`; JSON that is not a JSON-RPC 2.0 message (`jsonrpc` other than
  `"2.0"`, an `id` that is not an `i32` or a string, which is never taken for a notification) is
  `InvalidRequest`, under the id when it reads; an oversized frame is a null-id `InvalidRequest`
  with `{declared, limit}` as data; all with the session going on. Lost framing is a null-id
  `ParseError` and the end of the session. Results are framed from their typed value
  (`Reply::result`), errors through `jfl-protocol`'s `Response`; `lsp_server::Message::write`,
  `read` and its transports are denied in the root `clippy.toml` (they log message text). The
  in-process harness runs on bounded byte pipes, not `Connection::memory()` (ADR 0020, amended: the
  typed path and the decoder under test). Until `jfl lsp` exists, the `lsp-conformance` stage runs
  the transcripts against the adapter's test-only `jfl-lsp-stub`
  (`crates/jfl-adapter-lsp/tests/lsp_transcripts.rs`, left out of `integration-tests`; runner,
  normalisation and the optional `exit` step in `jfl_testkit::lsp_transcript`). No corpus input
  applies (the adapter reads no source); `just bench-lsp` times the round trip and the
  10k-location answer.
- **Accept:**
  - [x] property tests: arbitrary byte streams never panic the framer and never allocate past the limit (`crates/jfl-adapter-lsp/tests/properties.rs`: arbitrary and header-like bytes in arbitrary reads; every request of generated mixed traffic answered once)
  - [x] transcripts for malformed headers, an oversized frame, an unknown request (`MethodNotFound`) and an unknown notification (ignored) pass (`fixtures/lsp/`: seven malformed-header cases, `oversized-frame`, `malformed-body`, `unknown-request` with both id types, `unknown-notification`, `uri-echo` with `+` and `@`; a negative control fails)
  - [x] `jfl-adapter-lsp` depends only on `jfl-protocol` and `jfl-domain` (architecture policy: `architecture.toml`'s edge row, the `architecture` and `deny` stages)
  - [x] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05): no corpus input applies; `just bench-lsp` times one request's round trip in memory and a 1k- and 10k-location answer on the typed path against a JSON value
- **Impact:** new adapter.

#### LSP-02: `jfl lsp`: lifecycle, encodings, document sync, deadlines
- **Depends on:** LSP-01, IDX-12. **Model:** deep. **Size:** L. **Parallel with:** IDX-11.
- **Cites:** plan §2.3, §2.5, §2.7, §4.4, §5.2; fnd §3.3.
- The `jfl lsp` proxy: `initialize` (capabilities only for what exists; `positionEncoding`
  negotiation; answered without waiting for indexing), `initialized`, `shutdown`, `exit` (0 after
  shutdown, 1 without), `$/cancelRequest` (`RequestCancelled`, or the result if it already
  finished), document sync into daemon overlays with versions, internal deadlines with partial
  answers, reconnect to a restarted daemon with re-sent open documents. Add the
  `ARCH-position-arithmetic` item to the review checklist (fnd §3.3). Transcripts for each.
- **From LSP-01:** point the `lsp-conformance` stage and `fixtures/lsp/` at `jfl lsp`
  (`crates/jfl-cli/tests/lsp_*.rs`, ver §2; the stage's target and `integration-tests`' exclusion
  of it move together) and delete `jfl-lsp-stub`; `serve` returns only once its input ends, so
  `exit` needs a way to stop the session (the reader blocks in `read`). The transcript runner
  checks an exit code only when a transcript has an `{"exit": N}` line: the lifecycle transcripts
  state theirs, and the `malformed-header-*` ones gain one once `jfl lsp`'s exit after lost framing
  is decided.
- **Decided (orchestrator, LSP-01 review):** never call `lsp_server::Message::write` or `read`, nor
  `Connection::stdio`, `connect` or `listen`: they pass each message's text to `log::debug!`, so a
  `log` bridged into `tracing` at DEBUG would log source text (fnd §5); the root `clippy.toml`
  denies them in every crate, and frames go through `jfl-protocol`. If `log` is bridged
  (`tracing-subscriber`'s default `tracing-log` feature does it), keep the `lsp_server` target below
  DEBUG.
- **As built (LSP-02, 2026-11-24):** `jfl lsp [--state-dir DIR] [--idle-timeout SECONDS]`
  (`jfl-composition::daemon::lsp` on the LSP adapter's session): `initialize` answered on the main
  loop at once with `positionEncoding` (`utf-8` when offered), `textDocumentSync` (open/close,
  incremental) and `definitionProvider`, and nothing else; before `initialize` every request is
  `ServerNotInitialized` (-32002) and a notification dropped; after it an unknown request is
  `MethodNotFound` (LSP-01's transcripts now send `initialize` first);
  after `shutdown` every request is `InvalidRequest`; `exit` ends the session (the adapter's new
  `Handler::ended`; its reader thread is detached, so the session does not wait for the client to
  close its input) and the process exits 0 only when `shutdown` came first, 1 otherwise, the
  input's end or lost framing included (the `malformed-header-*` transcripts now state `exit 1`).
  Document sync: the session keeps each open document's text (`jfl_adapter_lsp::document`),
  applies `didChange`'s ranged edits through `jfl-domain` and sends the daemon the whole text with
  the client's version; a change that does not fit, a version that does not increase, or a text
  past `MAX_DOCUMENT_BYTES` (a sixth of the 16 MiB frame, so any text fits a frame escaped)
  parts the document (`ContentModified` until it is opened again). One link thread owns the
  daemon proxy and takes notifications and requests in the order read (`LINK_QUEUE` 64); a cancel
  for a request still waiting for the link is answered `RequestCancelled` at once and the request
  is never asked (the adapter's new `Handler::cancelled`). Each request has one deadline,
  `CALL_BUDGET` (8 s) from its dispatch: the link asks the daemon with what is left (every wait
  of the proxy's call cut there), and a request whose deadline passed in the queue is not asked;
  either way it is answered `ServerCancelled` (-32802), which the client may retry. A proxy write
  whose deadline passed (part of a frame may be on the wire) drops the connection. The daemon serves the views (`daemon::views`: the
  view service on the real adapters, the store under `<state>/summaries`, one `QueryCache`,
  `settle` after a request opened a view and `write_back` in slices of 256 between requests, never
  dropped half done; ports on Tokio's blocking pool of 4 threads and the system clock, the cookie
  deadline in `daemon/timer.rs`), `jfl/definition` and `jfl/hover` over a pinned generation under
  the 300 ms deadline, the view's `HEAD` read from its files (`jfl_adapter_git::snapshot::head_commit`).
  The service seam is async (`Service::answer` returns a future the loop awaits;
  `Service::background` is the work between requests, run when nothing else is ready).
- **Decided (LSP-02):** an open document whose text differs from the disk is answered
  `ContentModified`, not from the disk: the index holds the disk's text, the client's position
  its buffer's, and a wrong `exact` is the worst answer (ADR 0014). Plan §4.4 decides which is
  current: the daemon stamps each overlay with the file's mtime when it arrives (LSP-16: when the
  client says it), and a disk written after it wins (answered from the disk). Indexing overlays is later work.
- **Decided (orchestrator, LSP-02 review): the LSP definition mapping.** `textDocument/definition`
  returns the `exact` locations; or, with none, the bounded overload set of a proved owner (target
  `ambiguous`, plan §2.5); otherwise `[]` (`null` when no name is at the position). The other
  `possible` candidates (same-name members of any type, plan §2.2) are never sent. LSP's
  definition result cannot carry completeness: an empty, incomplete answer is `[]` by necessity;
  hover's status line is LSP's completeness channel (LSP-03), and the `possible` set and
  completeness stay in `jfl/definition` and the CLI (`jfl_adapter_lsp::translate::definition`).
- **Decided (orchestrator, LSP-02 review): a column past its line's end is clamped** for the LSP
  carrier (LSP 3.17, IDX-01's decision): `jfl-domain`'s `LineIndex::clamp`, and an additive
  `PositionParams::clamp` (written only when `true`) that `jfl lsp` sets, so the daemon clamps on
  the indexed text of a file the client did not open; `jfl/*` callers without it keep the strict
  refusal (`PositionOutOfRange`). 2026-12-23 (LSP-15): it clamps for an open document too; the session,
  which did that on its own copy, no longer does.
- **Decided (orchestrator, LSP-02 review):** a hit in an open document whose text differs from
  the disk is refused like the request's own file (`ContentModified`): its range would be placed
  by the disk's text in a buffer that holds another.
- **Decided (LSP-02):** `uri-echo.jsonl` (LSP-01) pinned the stub's invented answer; it is
  replaced by `uri-echo-worktree.jsonl` against a real worktree under `a+b/c@d/`, the same rule
  (echo as sent for a document opened or named, canonical otherwise). Transcripts that name a
  worktree's files write `{{root}}` (the client's spelling) and `{{root_uri}}` (the daemon's),
  substituted by `crates/jfl-cli/tests/lsp_transcripts.rs` over a git copy of
  `fixtures/lsp/worktree/`; the runner keeps `PATH` (the daemon runs `git`).
- **Decided (LSP-02):** a cancellation that comes before the answer cannot be a transcript (the
  runner writes the whole input before the server starts, so nothing holds a request in flight);
  both orders are forced in process (`crates/jfl-composition/tests/lsp.rs`, the link played by
  the test over channels, every reply matched by its id, since the pool answers in any order;
  1,100 runs without a failure, 600 of them six at a time), the after-completion order is also a
  transcript.
- **Accept:**
  - [x] transcripts: lifecycle, both exit codes, cancellation before and after completion, UTF-16 positions on a line with astral characters, `utf-8` when the client offers it (`fixtures/lsp/`: `lifecycle-shutdown-exit` (0), `lifecycle-exit-without-shutdown` (1), `cancel-after-completion`, `position-encoding-utf16-astral`, `position-encoding-utf8`, `document-sync`, `uri-echo-worktree`, run by `crates/jfl-cli/tests/lsp_transcripts.rs` with its negative controls; cancellation before completion in process, Decided above: `crates/jfl-composition/tests/lsp.rs`)
  - [x] a `jfl-bench` suite records `initialize` latency against a warm daemon (ver §10); the 200 ms budget is reported, not asserted in a parallel test (`just bench jfl-lsp SIZE`: `initialize_warm_ms`, beside the cold session's `initialize_ms` and `first_definition_ms`; `doc/bench/README.md`)
  - [x] after the daemon is killed mid-session the next request is answered by a respawned daemon with the open documents restored (e2e) (`crates/jfl-cli/tests/lsp_daemon.rs::should_answer_from_a_restarted_daemon_with_the_open_documents_when_the_daemon_was_killed`: the re-sent overlay makes the new daemon answer `ContentModified` again)
  - [x] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05): `just bench jfl-lsp small` and `medium` (`doc/bench/README.md`); BENCH-05 has no cases yet
- **Left after LSP-02:**
  - **hover over LSP** is LSP-03's, and needs a protocol decision first: `HoverResult` carries no
    completeness, so the status line (plan §2.2, LSP's only completeness channel) cannot say
    `(incomplete: …)` for a resolved target; adding `complete`/`incomplete_because` is a member
    `complete` covers (a new major by `messages.rs`'s rule), a `status` string a minor. The daemon
    answers `jfl/hover` already; no `hoverProvider` is announced until then, and hover round trips
    through the proxy are not measured yet;
  - `jfl/status` still lists no view; `Freshness::synced_at` is `null` (the view service does not
    record when a generation was reconciled);
  - `ServiceConfig::read_budget` and `unwritten_cap` keep their defaults (no memory tier exists
    yet, DEC-03), and the store's cap is a constant (2 GiB);
  - the `ARCH-position-arithmetic` item for the review checklist (fnd §3.3): `.claude/` is the
    orchestrator's, so it is reported, not written;
  - the tracing subscriber (none is installed; `lsp_server`'s `log` stays unbridged);
  - `$/progress`, and a daemon that answers a cancelled request's work early (cancellation is
    the proxy's bookkeeping; the daemon finishes what it started);
  - a daemon spawned with no `PATH` cannot run `git` (`jfl lsp` passes on its own environment's
    allowlist; a client that starts it with none gets an error naming git);
  - **`settle` holds the daemon's loop** for the whole view's read once a request opened it
    (about 2 s on medium, about 9 s projected on large): a request behind it waits, past
    `CALL_BUDGET` (8 s) on large, and is answered with an error the client may retry. IDX-09
    says never to drop `settle` half done, so the fix is settling in slices between requests
    (a views model change first, ADR 0007);
  - the session's open documents, like the daemon's overlays, are not bounded in number (plan
    §5.9); each is bounded by `MAX_DOCUMENT_BYTES`;
  - `head_commit` may read `packed-refs` inline on the loop, after the pin (`view.head` can name a
    commit `HEAD` moved to after the pin); a re-sent overlay after a reconnect is stamped with the
    disk's current mtime (the safe direction: `ContentModified`; diagnostics were wrong by it: LSP-16);
  - a "second request during `settle`" row in the `jfl-lsp` suite (its untimed rounds hide it);
  - an open document that differs from the disk costs a read of the file on each request (to
    compare it), inline on the daemon's loop.
- **Impact:** LSP capabilities (lifecycle, document sync, definition); CLI (`jfl lsp`); daemon
  (serves the views); fixtures (LSP transcripts, the LSP fixture worktree).

#### LSP-03: Navigation methods
- **Depends on:** LSP-02, IDX-11. **Model:** standard. **Size:** L. **Parallel with:** LSP-04.
- **Cites:** plan §2.2, §2.5; ADR 0014, ADR 0034.
- **Ordering:** started before E0 and DEC-06 by the owner's decision (2026-12-21): the
  `referencesMode` default is provisionally `superset` (`exact` ∪ `possible`, `exact` first),
  one named constant read in one place and pinned by one transcript, so DEC-06's answer changes
  that constant and that golden only. DEC-06 stays the owner's and moves to LSP-06's dependencies.
  (DEC-06 decided it the same day: `superset`, no longer provisional.)
- `textDocument/definition`, `references` (`referencesMode` with the provisional default; `exact` first),
  `hover` (status line), `documentSymbol`, `workspace/symbol`, `implementation`; the
  implementation query in the application (proved subtype edges `exact`, unresolved supertypes
  `possible`). Transcripts. (`jfl impls` moved to IDX-13 with the CLI, ADR 0034.)
- **Decided (LSP-03):** no new protocol major and no version bump, as LSP-02's `clamp` and
  LSP-04's `watchDiagnostics` were added: three additive, optional members and one method.
  `HoverResult::status` (the status line, `jfl.hover.response.status.json`), the minor LSP-02's
  card foresaw for hover's completeness; `ReferencesParams::include_declaration` (written only
  when `true`, LSP's `context.includeDeclaration`); and `jfl/documentSymbols` (a document's
  declarations with their ranges and parents, `jfl.documentSymbols.*.json`), since `jfl/symbols`
  searches a worktree by name. `jfl/symbols` binds the worktree it names through a probe name
  under its root (`views::WORKSPACE_PROBE`), as a request binds a file.
- **Decided (LSP-03): the LSP mappings** (`jfl_adapter_lsp::translate`). `references`: the
  `exact` hits, then in `superset` mode the `possible` ones; the mode is the client's
  `initializationOptions.referencesMode` (`"exact"` | `"superset"`), else
  `DEFAULT_REFERENCES_MODE`. `implementation`: `exact` then `possible` (a subtype by name, an
  anonymous class). `hover`: Markdown with the signature, the status line in code, a declaration's
  reference counts, its module and Javadoc; `null` on no name. `documentSymbol`: hierarchical
  `DocumentSymbol[]` (records as classes and annotation types as interfaces, as jdtls does) for a
  client that declares `textDocument.documentSymbol.hierarchicalDocumentSymbolSupport`, flat
  `SymbolInformation[]` with `containerName` otherwise (LSP 3.17).
  `workspace/symbol`: `SymbolInformation[]` over the worktree of `initialize`'s `rootUri` (else its
  first workspace folder); `workspaceSymbolProvider` is advertised only when one is named, and a
  session that named neither and asks anyway gets `RequestFailed` (-32803), never an empty list.
  A daemon of an older build that answers `MethodNotFound` for a new `jfl/` method is answered
  `RequestFailed` saying what works today (end that `jfl daemon` process or wait for its idle
  exit; there is no `jfl daemon stop` before IDX-13); the session does not stop a daemon of its
  own major, since clients of two builds would stop each other's in turn. `jfl/symbols` matches without a `SymbolId` are counted
  under a new `incomplete_because` string (`SymbolsUnaddressed`, additive), not as capped.
- **Decided (LSP-03): the implementation query** (`jfl_application::queries::implementations`):
  subtypes found by the last segment of every supertype clause, closed transitively, with
  anonymous classes (`new N(…) {`) and enum constants with bodies; a method's are the same-name,
  same-arity overrides in those subtypes. A type is `exact` only when every edge of its chain is
  a simple supertype name the syntax-tree resolver proves to the target (`Around::TypeHeader`); a
  method only when its owner is, neither is static or private, the parameters match, and the
  target is inherited by JLS 8.4.8.1 (public, protected or an interface member, or both types in
  one package). Enum-constant bodies are read for every enum found, not only the one asked.
  Local, lambda and anonymous-body classes have no recorded header: each place a type name is
  used in a supertype clause outside the recorded ones is `possible`, closed over the local
  names of its file. The reading is an allowlist over the file's code with comments and literals
  blanked, back from the use within 2 KB: only known non-clause contexts are left out, and an
  unsure reading stays a candidate and has every local class of its file followed (a Unicode
  escape in such a file withdraws completeness, `LocalClassesUnfollowed`, additive). Known and
  not fixed here: a Unicode escape inside a string or char literal (`\u0022` ending a string
  early, JLS 3.3) is not seen, so the blanking can drift there; the extractor shares the same
  blind spot, so a fix belongs to both. That
  reading, whether a creation opens a class body and whether two methods take the same
  parameters are Java's, in `jfl-lang-java` behind the `NameResolver` port (`type_uses`,
  `opens_class_body`, `same_parameters`, each a contract case with a broken implementation);
  the query stays language-neutral in `jfl-application`.
  One deadline rule for both queries: a proof the deadline cut costs precision, never
  completeness (the hit stays `possible`, saying so); a scan, a read or the local-class pass
  that the deadline cut withdraws it. Completeness follows `refs` (other JVM languages,
  generated sources, the deadline, a stale module, the cap, local classes included), each
  pinned in `crates/jfl-composition/tests/definitions/implementations.rs`.
- **Accept:**
  - [x] a transcript per method over the fixture projects; `references` in both modes (`fixtures/lsp/`: `references-mode-superset`, `references-mode-exact`, `references-default-mode` (the only one that assumes the default), `hover`, `implementation`, `document-symbol`, `workspace-symbol`, `workspace-symbol-no-root`; the fixture worktree gains `src/demo/shape/`)
  - [x] hover's status line matches the protocol envelope the daemon returns for the same position (a test comparing the LSP mapping with the protocol answer) (`crates/jfl-composition/tests/daemon.rs::should_carry_the_protocol_s_status_line_when_hover_is_asked_over_lsp`)
  - [x] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05): `just bench-queries small` gains the list sizes and the implementation query (below); BENCH-05 has no cases yet
- **Done (this card's commit): the token cost of long `possible` lists** (`just bench-queries
  small`, junit-framework, sandbox; 50 seeded picks each; bytes are the LSP result's JSON with
  absolute `file:` URIs of about 190 bytes, so about 240 bytes and 60 tokens per location):
  - references, common names (200+ sites): `exact` p50 0, p95 0, max 2; `possible` p50 149, p95
    555, max 1,519; `superset` result p50 35.7 KB, p95 134 KB, max 363 KB (about 9k, 33k and 90k
    tokens); `exact` mode 2 bytes (`[]`) at p95;
  - references, rare names (1 to 10 sites): `exact` p95 5, `possible` p95 8; `superset` p50
    0.7 KB, p95 2.1 KB; `exact` mode p50 `[]`;
  - implementations at types: `possible` p50 0, p95 4, max 300 (73 KB); at widely used types
    (200+ sites) `possible` p50 1, p95 300 (73 KB); at methods `possible` max 8 (2 KB); `exact`
    rare before SEM-03 (max 16).
  Before SEM-03's resolver nearly every reference is `possible`, so `exact` mode answers `[]` for
  common names, and `superset` costs tens of thousands of tokens there: the trade DEC-06 decides
  from E0. The query times: references p50 6.9 ms, p95 56 ms (common), implementations p50
  3.6 ms, p95 7.4 ms (types; 1.2 and 4.2 ms before the reviews' fixes read every file that uses
  the type's name for local classes), p50 9.6 ms, p95 76 ms at widely used types.
- **Left after LSP-03:** no `$/progress` or partial results for a long list (LSP's
  `partialResultToken`); `workspace/symbol` has no `resolve` step; `include_declaration` adds
  the declaration to `exact` (by file order) rather than first; hover on a same-package type in a
  supertype clause is `unresolved` until SEM-03; LSP-05's plugin and `.lsp.json`; DEC-06 at
  LSP-06.
- **Impact:** LSP capabilities (references, hover, documentSymbol, workspace/symbol,
  implementation); protocol (additive members and `jfl/documentSymbols`, no version change);
  application (the implementation query); daemon; fixtures (LSP transcripts, the fixture
  worktree); bench (`queries`).

#### LSP-04: Syntax diagnostics and the coordinator (diagnostics driver)
- **Depends on:** LSP-02, FORMAL-05. **Model:** deep. **Size:** L. **Parallel with:** LSP-03, LSP-05.
- **Cites:** plan §3.2, §7.3; ver §6; ADR 0007.
- The diagnostics coordinator in `jfl-application`: per document, a version, jobs started per
  version (syntax now, `javac` from SEM-05), results accepted only when not older than the newest
  published or pending version, publication through the proxy as `publishDiagnostics` with
  `version`; close publishes an empty set and nothing after. Model first: the `diagnostics`
  conformance driver with the testkit's scripted compiler; negative control: publish every result.
- **From FORMAL-05:** the driver's obligations are `doc/formal-models.md`'s "LSP-04's
  obligations" (the diagnostics section): results keyed by (document, open session, input
  epoch), the epoch bumped on every change of any input of the compile (a dependency's text
  included) and on every `didOpen`, never ordered by the LSP version; publish only a reply for
  the current epoch in the current session, after every such reply; the version tag of the text
  compiled, none when the disk has overtaken the overlay; close publishes an empty set and drops
  later replies; a crash re-queues what it lost and a timeout re-queues its document; the compile
  reads every input's winning text, overlays included, and the scripted compiler echoes inputs,
  session, epoch and incarnation; one publication is one epoch's whole set (a change for SEM-05's
  javac results beside the syntax ones goes through the model first); a coordinator the driver can
  step one action at a time. Each job records what javac actually read: the source files with
  content hashes, the negative lookups (package directories listed), the class folders, the
  classpath and `EnvironmentKey`; a change to any of them bumps the epoch, and the worker reads
  sources through a file manager the daemon controls, or records hashes, so a disk change between
  the server's read and javac's is detected. A document re-sent after a daemon restart keeps the
  client's version (never renumbered); `jfl diag` takes the views per-request stat and cookie
  before it waits. "Only open documents get diagnostics" depends on Claude Code sending `didOpen`
  for the files it edits, unverified until E0 (plan §9.2). The `proptest-state-machine` test also checks `EventuallyUpToDate`'s
  reduction: once edits and faults stop, every open document is up to date within a bounded
  number of steps.
- **Reuse considered:** none fits: the version-tagged publication rule is ours and modelled (ADR
  0007).
- **As built (LSP-04, first slice, 2026-11-24): the coordinator core and the model's driver.**
  `jfl_application::diagnostics::Coordinator<K>` (no I/O, never waits): per document an open
  session and an input epoch, bumped by the model's rules (every `didOpen`; every change of the
  winning text of a file the compile reads, found through a readers index); `start` records the
  job's session, epoch, version tag and the winning text of every input; `deliver` publishes a
  reply only for its document's current epoch in its current open session (`Delivery::Publish`,
  else `Stale`); `did_close` hands back the empty set to publish; `worker_lost` and `timed_out`
  re-queue a current compile; `needs_worker` asks for a spawn while a compile is pending; a
  transition the model does not enable is a `DiagnosticsError`. The overlay-or-disk choice
  compares the caller's stamps (`Text`: a disk text's mtime; an overlay stamped with the file's
  mtime when it arrived, as LSP-02's overlays are), and a compile with the disk ahead carries no
  version. What a compile reads is `track`ed (the syntax pass: the document alone). The testkit's
  `fakes::compiler::ScriptedWorker` runs jobs in any order, crashes and respawns, and its
  diagnostics echo session, epoch, incarnation and every input's text (`Echo`). The driver
  (`crates/jfl-conformance/src/diagnostics.rs`) observes all eleven variables exactly
  (`deny_unknown_fields`, derived `PartialEq`), the ghosts kept by the model's rules from what the
  coordinator returned; `diagnostics` moved from `PENDING` to `DRIVERS` (`PENDING` is empty).
  `just bench-diagnostics SIZE` (`crates/jfl-composition/benches/diagnostics.rs`): the in-process
  cycle from `did_change` through the syntax pass to the publication (`doc/bench/README.md`).
- **Decided (LSP-04):** the reference-machine test is plain `proptest`, not
  `proptest-state-machine` (IDX-09's and IDX-12's decision: its default features add 16 crates
  against the std-only proptest of `architecture.toml`).
- **Decided (LSP-04):** the negative control is a fault of the driver's shell, as the `views`
  control's lagging store is: it publishes the replies the coordinator returns as `Stale` too
  (plan §7.3's "publish every result"), and diverges at step 12 of
  `diagnostics-two-quick-edits-reverse-order` (and at step 6 of `diagnostics-close-during-compile`,
  where a reply is read after the close).
- **Decided (LSP-04):** the coordinator keeps a closed document's entry (its session and epoch
  counters, and the last version), so a reopened document never repeats a key; plan §5.9's bound
  on documents applies to it with the daemon's overlays (Left below). *Amended by the second
  slice:* the shell drops a closed document once no job names it (`Coordinator::forget_closed`,
  not a model action): with no job left, no reply can match the reopened document's restarted
  counters.
- **As built (LSP-04, second slice, 2026-11-24): the publication path.** The daemon
  (`jfl-composition`'s `daemon::diagnostics`, hooked into `daemon::host` and one arm of the run
  loop): a connection that sends `jfl/watchDiagnostics` gets a `Coordinator<FileUri>` of its open
  documents; every `jfl/didOpen`/`didChange`/`didClose` it sends is counted (`seq`) and handed on
  (the client's version as sent: obligation 11); the syntax pass runs on the blocking pool as the
  worker, compiling only the job's recorded input (`Work::compile`, obligation 7), its ranges
  counted in the watch's encoding on that very text through `jfl-domain`'s `LineIndex`; a
  finished compile comes back to the loop on a channel and its publication is queued on the
  connection's outbox like a reply (`try_send`: the loop never waits; a full outbox severs).
  Stamps are a counter, one per observation; the disk of an open document is read just before
  each overlay is applied and at every tick (stat, with git's racy rule), its content compared
  with the text seen last, so a shell edit is seen within a tick and wins, and an unchanged file
  never does. `jfl/publishDiagnostics` (daemon to proxy) carries the URI as sent, the version
  (none for the disk's content and a close's empty set), `seq` and the encoding. The proxy asks
  for the watch after every handshake, keeps publications aside whatever it was reading, and
  drops one whose `seq` is below its count at the document's last notification (it raced the
  client's newer text: `tests/pushed_diagnostics.rs`); a notification it could not send (no
  connection: an abandoned call, a daemon down) drops what it holds of the document until the next
  handshake re-sends it, and a close prunes it. `jfl lsp`'s link publishes the empty set itself at
  every close of a watched document, whether or not the close reached a daemon (the daemon's own is
  dropped). Attaching backs off after a failure (250 ms doubling to 30 s, deadlines compared at the
  next item, never a sleep). `jfl-adapter-lsp`'s `serve` hands the
  handler a `Notifier` (server-initiated notifications through the one writer, refused once the
  session ends); `jfl lsp`'s link waits on its queue and the daemon's connection at once
  (`jfl_adapter_ipc::Bell`, an anonymous socket pair the session rings) and forwards each
  publication as `textDocument/publishDiagnostics`. The transcript runner gained `await` (send
  nothing more until the server sent that message). From the slice-1 review: `worker_started`
  refuses a spawn with nothing pending; the driver observes the coordinator's worker and jobs
  against the scripted worker's (a coordinator that keeps a lost job diverges at the crash:
  `tests/replay.rs::should_diverge_when_the_coordinator_keeps_a_job_the_worker_lost`).
- **Decided (LSP-04, second slice):** one coordinator per watching connection, in the daemon host,
  not per view: overlays and publications belong to the connection (plan §4.4), and the syntax
  pass reads only the document. SEM-05's javac jobs read the view's other files and bind the view
  then.
- **Decided (LSP-04, second slice):** pushed diagnostics are opt-in per connection
  (`jfl/watchDiagnostics`), so a proxy of an older minor never reads a frame it does not expect and
  a daemon of an older minor ignores the watch; no protocol minor is bumped (pre-release, as
  LSP-02's `clamp`). The daemon counts ranges, not the proxy: only the daemon holds the text
  compiled (the disk's, when it overtook the overlay; an older overlay, when a newer change is in
  flight).
- **Decided (LSP-04, second slice):** `jfl lsp` pushes diagnostics only to a client whose
  `initialize` declares `textDocument.publishDiagnostics` (LSP 3.17's client capability), and
  then connects at the first `didOpen`; a client that declares nothing gets no notification it did
  not ask for. That Claude Code declares it is E0's to confirm (plan §9.2); if it does not, this
  changes to push always.
- **Accept:**
  - [x] `conformance-replay` green for `diagnostics`; the negative control fails at its step (the seven regression traces conform; generated: 100 traces at `0x2a`, 1,000 at `0x5eed`, 40,949 states; `tests/replay.rs::should_diverge_at_the_stale_reply_when_the_diagnostics_control_publishes_every_reply`, step 12; each of six coordinator mutants (publish every reply, track only the document's own file, a crash or a timeout that does not re-queue, the client's version on disk content, a reply published after the close) diverges and fails the reference machine)
  - [x] a transcript with two quick edits whose results arrive in reverse order publishes only the newer: forced in process, since a black-box transcript cannot order the replies (as LSP-02's cancellation): `crates/jfl-composition/src/daemon/diagnostics.rs::tests::should_publish_only_the_newest_when_two_quick_edits_reply_in_reverse_order` (the daemon's shell, the real coordinator and syntax pass, the publication frames) and `crates/jfl-application/tests/diagnostics_machine.rs::should_publish_only_the_newest_when_two_quick_edits_reply_in_reverse_order`; a publication that raced a newer change on the way to the client is dropped by the proxy (`crates/jfl-composition/tests/pushed_diagnostics.rs::should_drop_a_publication_when_it_is_older_than_the_documents_last_notification`); the black-box transcripts publish, edit and close in order (`fixtures/lsp/diagnostics-*.jsonl`)
  - [x] a `proptest-state-machine` test of the coordinator (open, edit, result, close in any order) against a reference machine (ADR 0007, amended; ver §6.4), over plain `proptest` (Decided above), with `EventuallyUpToDate`'s reduction (60 system moves after the random prefix, then nothing enabled and every open document up to date): `crates/jfl-application/tests/diagnostics_machine.rs`
  - [x] syntax errors in the corpus's `broken/` files are published with correct UTF-16 ranges: `fixtures/lsp/diagnostics-broken-syntax-errors.jsonl` and `diagnostics-broken-string-template.jsonl` (the ranges of `fixtures/java/summaries/orchard/broken/`, 0-based), and astral characters before an error in `diagnostics-position-encoding-utf16-astral.jsonl` and `-utf8.jsonl`
  - [x] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05): `just bench jfl-lsp small` and `medium` time a breaking `didChange` to its `publishDiagnostics` through `jfl lsp` (`jfl-lsp/<size>/diagnostics/p50`, `p95`, `largest_ms`; `doc/bench/README.md`); the in-process cycle stays `just bench-diagnostics SIZE`; no BENCH-05 case is about diagnostics yet
- **Left after LSP-04's second slice:**
  - `see_disk` from the view service's watcher and per-request stat (plan §4.3): today the daemon
    reads an open document's disk before each of its notifications and at every tick (2 s), so a
    shell edit is published within a tick, not at the watcher's event;
  - the coordinator's crash and timeout paths have no production use for the syntax pass (bounded
    work; a pass that fails replies with a `not-checked` warning instead of crashing a worker):
    SEM-05's javac workers use them, with plan §3.4's backoff;
  - obligations 2 and 8 (what javac read; one publication per epoch when javac's results join the
    syntax ones) and 12 (`jfl diag`) are SEM-05's;
  - the documents of one connection are bounded by what its client opens (each is forgotten once
    closed and no job names it); plan §5.9's cap on open documents and overlays is REL-02's;
  - protocol additions keep version 1.0 while nothing is released (`jfl/watchDiagnostics`,
    `jfl/publishDiagnostics`, as LSP-02's `clamp`); plan §6.6 says minors are additive, so the
    first release either bumps the minor for them or plan §6.6 records that pre-release additions
    keep 1.0 (the owner's call);
  - that Claude Code declares `textDocument.publishDiagnostics` in its `initialize` (else `jfl lsp`
    pushes it nothing) is E0's to confirm; it belongs on LSP-05's or LSP-06's Accept;
  - `jfl lsp`'s idle link wakes once an hour to look around (`IDLE_WAIT`), where an unbounded wait
    would do; harmless, left;
  - `jfl-conformance`'s pending path (a model read, not replayed) has no real pending model now:
    `tests/replay.rs::should_warn_of_each_pending_model_when_the_traces_are_replayed` passes over
    an empty list, and the read-only path of generated traces is untested until a model is pending
    again.
- **Impact:** LSP capabilities (diagnostics).

#### LSP-05: LSP plugin and `.lsp.json`
- **Depends on:** LSP-03. **Model:** standard. **Size:** M. **Parallel with:** LSP-04.
- **Cites:** plan §2.6; ADR 0034.
- The plugin, its `.lsp.json` and its docs neither hard-code nor advertise the `referencesMode`
  default (the owner, 2026-12-21): it is provisional until DEC-06 (LSP-03's `Ordering:`), and
  lives in one constant of the LSP adapter; a client that wants a mode names it in
  `initializationOptions.referencesMode`. The same holds for LSP-07's opt-in
  `initializationOptions.referencesLimit` (orchestrator, 2026-12-21, from LSP-07's review): the
  plugin sets no limit, since DEC-06 decides whether one ships.
  (2026-12-21, DEC-06: a limit ships, in the server; the plugin still sets neither option, since
  it relies on the server's defaults, and gains a skill for agents.)
- `plugin/lsp/` (the LSP-only plugin with `.lsp.json` using only the documented keys of plan §2.6;
  the CLI plugin of IDX-14 later carries the same entry); a test that checks `.lsp.json` against the
  documented key list; coexistence with `jdtls-lsp` investigated and
  written down in `doc/plugins.md` (which wins for `.java`, or that they cannot coexist).
- **Accept:**
  - [x] the key-list test passes and fails on a fixture with an unknown key
    (`crates/jfl-composition/tests/plugin.rs`:
    `should_use_only_documented_keys_when_the_lsp_plugin_s_lsp_json_is_read`,
    `should_report_the_key_when_an_lsp_json_has_an_undocumented_one` over
    `tests/fixtures/plugin/lsp-unknown-key.json`; the manifest's fields likewise)
  - [x] `doc/plugins.md` and the plugin README state the minimum Claude Code version the keys need (`requestTimeout` needs v2.1.288 or later, re-checked against the current plugins reference)
    (re-checked 2026-12-21 against the manifest reference's `lspServers` table, where
    `plugins-reference` now redirects: v2.1.288, and no other key the plugin sets has a note)
  - [ ] (owner) `claude plugin validate --strict` passes for the LSP plugin
    (steps in `doc/plugins.md`, "Owner-side checks (LSP-05)"; it passed in the sandbox on
    Claude Code 2.1.353, which does not read `.lsp.json`, so step 2 loads the plugin too)
  - [x] `doc/plugins.md` states the coexistence result and how it was checked
    (they cannot both serve `.java`: the first registered wins, an order not documented; from the
    components page, the official marketplace's `jdtls-lsp` entry and the 2.1.353 binary's
    strings; which one wins with both enabled is the owner's step 3)
  - [x] `.lsp.json`'s `extensionToLanguage` keys equal the registry's indexed extensions
    (`jfl_application::INDEXED_LANGUAGES`), with a test that fails when the two differ
    (`should_map_exactly_the_indexed_extensions_when_the_lsp_plugin_attaches_jfl`)
  - [x] `doc/plugins.md` says that a client which attaches jfl to other file types gets, by
    design, one `not-indexed` information diagnostic per such document (IDX-17 slice 3)
  - [x] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
    (no product code changed; `just bench jfl-lsp small` measures what the two timeouts bound:
    `initialize` 4.5 ms, definition p95 1.49 ms, diagnostics p95 3.6 ms, in `doc/plugins.md`; no
    real-corpus case applies to configuration files)
- **Left:**
  - the large tier's request behind a cold settle against `requestTimeout`'s 10 s: on LSP-06's
    Accept (`doc/plugins.md`);
  - LSP-04's open question, whether Claude Code declares `textDocument.publishDiagnostics`: the
    owner's step 2 in `doc/plugins.md`, and on LSP-06's (owner) smoke test;
  - no marketplace lists the plugin yet: it loads with `claude --plugin-dir plugin/lsp`
    (a `marketplace.json` belongs with the release, REL-06, or IDX-14's CLI plugin).
- **Impact:** distribution.

#### LSP-07: `references` list sizes: a limit, `possible` by proximity, the client's handling
- **Depends on:** LSP-03. **Model:** standard. **Size:** M. **Parallel with:** LSP-04, LSP-05.
- **Cites:** plan §2.1, §2.5; ADR 0014, ADR 0034.
- **Note (2026-12-21, DEC-06):** the opt-in limit became a default: a client that names no
  `referencesLimit` gets the 50 nearest, and `0`, read below as "no limit" for being invalid, is
  now the documented way to ask for every location; other invalid values mean the default. The
  text below is LSP-07 as it was built.
- **Why:** LSP-03's list sizes (`doc/bench/README.md`) put `superset` at about 9k, 33k and 90k
  tokens for common names (p50, p95, max) before SEM-03, while `exact` mode answers `[]` at p95.
  This card builds the middle way (a limit, and an order that keeps the likeliest under it) and
  checks what the client does with a long list; E0 (EVAL-04) measures it for
  DEC-06. Everything here can finish before M1.
- An opt-in `initializationOptions.referencesLimit` (a positive integer; no default, so a client
  that names none gets every location): `exact` is never cut, `possible` is cut to N after it, and
  the cut is said where LSP can say it (hover's status line counts; `window/showMessage` if the
  client shows it).
- `possible` ordered by proximity to the asked position: the same file, the same package, files
  importing the declaring type, then the rest (each group in file order), so a cut keeps the
  likeliest.
- A test of the client: whether Claude Code truncates an LSP result (and at what size), and
  whether it shows `window/showMessage` to the agent; the result recorded in `doc/plugins.md`.
- **Decided (LSP-07):** the proximity ranks come from the daemon, which alone holds each file's
  package and imports: `ReferencesParams::proximity` (written only when `true`) asks for them, and
  each `possible` hit then carries `proximity` (`same_file`, `same_package`,
  `imports_declaring_type`, `elsewhere`; written only when present, an unknown code kept as sent;
  `jfl.references.*.proximity.json`). Both additive, no version bump (as LSP-03's members). The
  envelope keeps its order by URI and range (the domain's rule, which every golden pins); the rank
  is a field of each hit (`jfl_domain::Proximity`), and `jfl lsp` orders by it, stably, a hit
  without a known rank last. A daemon that does not know the member answers unranked, and the
  list keeps the envelope's order: correct, only not nearest first. "Same package" is the asked
  file's; "imports the declaring type" is an import that names the target's declaring type or a
  type around it, a member or nested type of one (static or not), or its package on demand; with
  no target proved, no file imports it. Only an order: no hit is left out for its rank, and
  `complete` does not read it. `jfl lsp` asks for the ranks in `superset` mode only.
- **Decided (LSP-07):** `referencesLimit` is read at `initialize` as a positive integer
  (`Value::as_u64`, non-zero); anything else (`0`, negative, fractional, a string) is no limit,
  as an unknown `referencesMode` is the default: never a cut the client did not ask for. The cut
  is said by a `window/showMessage` warning (`MessageType` 2) sent before the result (not when
  the request was cancelled meanwhile), and in hover's counts line on the declaration, in
  `superset` mode only and worded as a bound ("may cut them: it sends at most N possible"),
  since hover's `possible` count includes candidates the references query reads and can drop. The warning is sent from the request's job through the
  session's notifier, so it precedes the reply; a session whose input has ended takes no more
  notifications (`serve` closes the notifier once the main loop ends), so a warning for a request
  still in flight at `exit` is dropped while its reply is still written: harmless, the client is
  leaving (the transcript waits for the warning, `await`).
- **Reuse considered:** none: the ranks need the daemon's summaries; `std`'s stable sort orders
  them.
- **Accept:**
  - [x] `referencesLimit` read once at `initialize`, absent means no cut; a transcript with and one without it (`fixtures/lsp/references-limit.jsonl`: limit 2, the declaration and the proved call kept, the two nearest of five possible sent, the `window/showMessage` warning before the result, hover's counts saying it may cut, a list within the limit uncut and unannounced; `fixtures/lsp/references-proximity.jsonl` without one sends all six; `translate::tests::should_read_the_references_limit_only_when_it_is_a_positive_integer`, since DEC-06 `should_read_the_references_limit_when_the_client_names_a_whole_number`, `::should_send_the_nearest_possible_hits_first_and_cut_only_them_when_a_limit_is_set`)
  - [x] `possible` in proximity order; a transcript pins each group's place (`fixtures/lsp/references-proximity.jsonl` over the fixture worktree's `src/demo/{near,a,b}/`: the files sort `a/`, `b/`, `near/Door`, `near/Porch` by URI and are sent `Door`, `Porch`, `b/Visitor` (imports `Door`), `a/Stranger`; asked at an unproved use in `Porch`, `Porch`, then `Door`, then the rest in file order; the ranks themselves, with static, nested-type and on-demand imports and a look-alike import, in `crates/jfl-composition/tests/definitions/references.rs::should_rank_possible_references_by_proximity_when_asked`; protocol goldens `jfl.references.request.proximity.json`, `jfl.references.response.proximity.json`, `tests/compat.rs::should_read_proximity_as_absent_when_it_is_not_sent_and_write_it_only_when_asked`)
  - [x] the client's truncation and `showMessage` handling recorded, with how it was checked (`doc/plugins.md`: from Claude Code's plugins and tools references, read 2026-12-21, and a static reading of the installed 2.1.353 binary's strings: `initializationOptions` is a documented key; bodies up to 32 MiB; no documented size limit for the LSP tool's results; no `window/showMessage` handler string found, so hover's counts say the cut too; the run that confirms it is the (owner) item below)
  - [ ] (owner) a Claude Code run on the small corpus confirms whether a long `findReferences` result is truncated (and at what size) and whether the `window/showMessage` warning reaches the agent (`doc/plugins.md`'s owner-side check)
  - [x] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects (`just bench-queries small`, below)
- **Done (this card's commit): the list sizes for DEC-06** (`just bench-queries small`,
  junit-framework, sandbox; the same 50 seeded picks as LSP-03; bytes are LSP's JSON with absolute
  `file:` URIs, about 4 bytes a token): references at common names (200+ sites), p50, p95, max:
  `exact` mode 2, 2, 456 bytes; `superset` 35.7, 134, 363 KB (about 9k, 33k, 90k tokens);
  `superset` with `referencesLimit` 25: 5.7, 6.3, 6.5 KB (about 1.4k and 1.6k tokens at p50 and
  p95; 37 of 50 answers cut), 50: 11.3, 12.3, 12.7 KB (about 2.8k and 3.1k; 34 cut), 100: 22.7,
  24.3, 24.6 KB (about 5.7k and 6.1k; 30 cut). Rare names (1 to 10 sites) are never cut (`possible` max 9). Where
  the common names' `possible` hits fall: the asked file p50 1, p95 60; its package p50 10, p95
  148; files importing the declaring type p50 0, p95 269, max 1,371; the rest p50 0, p95 486. The
  ranks cost nothing measurable: the query with and without them, in turns, p50 3.6 and 4.3 ms,
  p95 37 and 47 ms (common), p50 1.0 and 1.2 ms (rare); before this card 5.8 and 31 ms (common),
  1.3 and 3.4 ms (rare), the sandbox's noise.
- **Left after LSP-07:** the (owner) client check above; which limit E0 runs with is EVAL-04's
  and DEC-06's, not this card's (the bench reports 25, 50 and 100); the ranks are
  by file, not by distance inside the asked file or by the module graph (M3's project model could
  add "same module" between the package and the importers); `textDocument/implementation` keeps
  the envelope's order and no limit (its lists are short but for widely used types, p95 300;
  LSP-08);
  `Near::of` ranks each candidate, not each file, scanning its file's imports: a per-file memo is
  a one-liner if medium or large show a cost (LOW; measure on medium); files in the declaring
  type's own package, when it is not the asked file's, rank `elsewhere` though they need no
  import; an `import module` never counts as importing the declaring type.
- **Impact:** LSP capabilities (references, hover); protocol (two additive optional members, no
  version change); application (the references query's ranks); fixtures (LSP transcripts, the
  fixture worktree, protocol goldens); bench (`queries`).

#### LSP-08: `textDocument/implementation`: a limit for long lists
- **Depends on:** LSP-07, DEC-06's first half (ADR 0040). **Model:** standard. **Size:** S. **Parallel with:** any.
- **Cites:** plan §2.2, §2.5; ADR 0014, ADR 0040.
- **Why:** DEC-06 cut `textDocument/references` by default; `textDocument/implementation` still
  sends every location, in the envelope's order. Its lists are short but for widely used types:
  `possible` p95 and max 300 locations, about 73 KB of LSP JSON (`doc/bench/README.md`, LSP-03's
  sizes on small), several times what a cut references list costs.
- Decide from the sizes whether `possible` gets the same treatment (cut by default, nearest
  first, `exact` never cut), whether it shares `referencesLimit` or has its own option, and where
  the cut is said: hover's counts are of references, so a cut implementation list has no
  completeness channel but `window/showMessage` today. The ranks of LSP-07 are the references
  query's; the implementation query has none. Golden first.
- **Reuse considered:** `translate::references`' cut and `jfl_domain::Proximity`.
- **Accept:**
  - [ ] a transcript with more `possible` implementations than the limit, and one with no limit; `exact` whole in both
  - [ ] the cut is said where an agent can read it, or the card records why it cannot be
  - [ ] the implementation rows of `doc/bench/README.md` re-measured with the default
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** LSP capabilities (implementation).

#### LSP-09: Say it over LSP when a list missed sites
- **Depends on:** LSP-07. **Model:** standard. **Size:** S. **Parallel with:** any.
- **Cites:** plan §2.1, §2.5, §2.7; ADR 0014, ADR 0040.
- **Why:** found by DEC-06's review; older than DEC-06. `queries::references::collect` leaves out
  a candidate it cannot locate: its file was not read before the deadline, or moved on since the
  pin. The envelope says so (`complete=false`), but `daemon::lsp::answered` reports only the
  limit's cut, so the list looks whole; and hover, which counts other files' candidates unread
  (`counts_only`), can say `complete` for the same declaration. `textDocument/implementation`
  drops its envelope's completeness the same way.
- Decide how the carrier says it: the same `window/showMessage` warning as the cut (which the
  client may not show, LSP-07's (owner) check), a failed request the client may retry
  (`ContentModified` for a stale file), or the list with the reason where an agent reads it; and
  whether a reason that is true of nearly every answer (other JVM languages, implicit uses) is
  said or only one that dropped sites. Golden first where a transcript can force it, else in
  process (a scripted daemon's envelope).
- **Reuse considered:** `translate::references_message` and the envelope's
  `incomplete_because`.
- **Accept:**
  - [x] a references answer whose envelope says `deadline` or a stale module is not sent as a list that looks whole, or the card records why it must be; the same for implementations
  - [x] a list that missed nothing is announced by nothing new
  - [x] plan §2.5's limit and the LSP plugin's skill say what is then true
- **Widened** (2026-12-23, after the first field test): the first references of a new worktree were a handful, because nearly every file
  was still unread. The files that name the target are found and indexed first and the answer waits for them; when time runs
  out the request ends with an error that says to ask again. A short list that looks whole is worse than an error.
  - [x] `crates/jfl-composition/tests/daemon.rs::should_refuse_a_list_as_indexing_until_every_file_that_names_the_target_is_read_when_whole_is_asked`,
    `crates/jfl-composition/tests/lsp.rs::should_ask_again_and_let_others_by_when_the_daemon_is_still_indexing`
  - [x] no lookup that ran out of time is taken for "nothing left": `Missed` and `ListName` have no default, and
    `crates/jfl-composition/tests/definitions/references.rs::should_send_no_list_short_without_saying_so_when_the_deadline_passes_at_any_reading`,
    `views::tests::should_send_no_short_list_when_every_lookup_runs_out_of_time`
  - [x] a refusal ends, or says that asking again does not help (`ErrorCode::NoList`):
    `views::tests::should_ask_again_only_while_the_index_catches_up_when_a_list_missed_hits`
  - [x] implementations of a type declared outside the view are looked for by its name, never `[]`:
    `crates/jfl-composition/tests/definitions/implementations.rs::should_list_what_writes_its_name_as_possible_when_the_type_is_declared_outside_the_index`
  - [x] a waiting list holds no thread, and another request waits for one list at most:
    `crates/jfl-composition/tests/lsp.rs::should_answer_a_definition_after_one_list_when_many_lists_wait` and
    `::should_answer_a_definition_after_one_list_when_many_lists_wait_on_a_settled_view`
  - [x] a daemon older than the flag gives no list that may be short:
    `lsp::tests::should_refuse_a_list_that_may_be_short_when_the_daemon_is_older_than_the_flag`
- **As built (2026-12-23):** `PositionParams::whole` (protocol 1.4) asks for a list or an error, so the error is `jfl lsp`'s alone and the CLI keeps
  its labelled envelope. The list is refused only for hits it knows it misses; a cut, a cap and reasons true of nearly every answer are said
  where they were. Implementations wait for the whole view, since a subtype's subtype writes neither the target's name nor one
  known in advance; following the names found so far would take a scan for each level. Both lists read every text before the first proof:
  without it a very common name would have been refused every time. No model change (`doc/formal-models.md`).
- **Reuse:** `memchr`, in the tree through `ignore`; `rg`'s own crates are not in the tree and were not added.
- **Impact:** LSP capabilities (references, implementation); protocol 1.4, additive.

#### LSP-10: `workspace/symbol` without a rescan
- **Depends on:** LSP-03. **Model:** deep. **Size:** S. **Parallel with:** any.
- **Cites:** plan §1.7, §4.3; ADR 0007, ADR 0014.
- **Why:** LSP-06 measured `workspace/symbol` at p95 378 ms on large and 107 ms on medium, against
  50 ms on large. `jfl/symbols` binds its view through `WORKSPACE_PROBE`, a name no index holds;
  `ViewRegistry::request_start` finds no entry that proves it unchanged, so every request marks it
  dirty and waits for a new generation. Each request publishes two: the build for the dirty path
  finds it inadmissible and asks for a rescan, which lists the whole worktree and publishes again.
  The search is about 10 ms of it.
- A request that names no file: bound to the view, its `HEAD` and index stat'ed and its cookie waited
  for as any other's, with no file to prove. The views model first (ADR 0007): what certifies such a
  request is a change of its rule.
- **Reuse considered:** the registry's own pin and cookie.
- **Accept:**
  - [x] the views model, its scenario and the driver first; a workspace-symbol request on an unchanged
    view publishes no generation (test): `requestStart` on a view's name, `views-request-on-a-view`,
    `crates/jfl-application/tests/view_service.rs::should_publish_nothing_when_an_unchanged_view_is_asked_without_a_file`
  - [x] a file created, edited or removed before the request is in the answer, or the answer is
    incomplete: `should_hold_each_change_when_a_view_is_asked_without_a_file_right_after_it` (watched,
    hints lost, unwatched),
    `should_hold_a_change_made_while_the_watch_was_lost_when_a_view_is_asked_without_a_file`, and
    through a real daemon
    `crates/jfl-composition/tests/m1_gate.rs::should_answer_with_each_change_or_say_incomplete_when_asked_right_after_it`
  - [x] `just bench jfl-lsp large`: `symbol/p95` within 50 ms: 25 ms (`doc/bench/README.md`)
- **As built (2026-12-22):** the card's diagnosis held. `ViewService::request_on_view` starts a
  request with no file (`ViewRegistry::request_start_on_view`): `HEAD` and the index stat'ed, the
  cookie waited for, no path marked dirty. It rescans, as before, when `HEAD` or the index moved, the
  view is unwatched or uncertain, or the last listing left gaps. The pin's rule for `complete` is
  unchanged.
  - **What the rescan hid.** It also saw changes no event tells of, which requests on a file already
    missed under `complete=true` (reproduced on main with references). Two rules cover them for every
    request, since the review found that a rule per case left cases out:
    - every directory a scan admits is covered by the watch, or the watch is lost (watched again, then
      scanned): a nested root or a build's output that joins the view, hidden by an ignore file before
      or not;
    - what else decides the view is stat'ed before each pin (`ViewService::untold`): tracked files
      the listing leaves out, files with more than one name, files mounted alone, ignore files read
      through a link, a second name or a mount, nested roots' `.git`. At most 4,096 a pin
      (`UNHEARD_CAP`); past it never complete, with a reason of its own, and each pin takes the next.
  - Beside them: `info/exclude` in the Git stat set, `ctime` and the link count in `FileStat`, a
    directory made a repository hinted as that directory, a link replaced by a real file or directory
    heard, and a tracked file left out when its ignored directory becomes a repository.
  - **Weighed:** watching the directories of tracked output files instead of stat'ing them. Every
    directory above them would need a watch too, so that a replaced one is heard, and a build then
    raises a rescan for each directory it makes; a stat costs about 1 µs.
  - `jfl/symbols` is the only method that names no file.
- **Open:**
  - ADR 0041 (accepted by the owner, 2026-12-23): what `complete` covers, and a write in place through a hard link made
    after the last stat, which is still a wrong `complete=true`. IDX-31 and IDX-32 come from it.
  - A request on a file the view does not hold (ignored, or not Java) still rescans each time.
- **Impact:** speed; `complete=true` is right or withheld where changes with no event made it wrong,
  ADR 0041's limits apart. Protocol: one reason added to `incomplete_because` (text, plan §6.6).

#### LSP-11: Say in hover why the reference counts are incomplete
- **Depends on:** LSP-03. **Blocks:** LSP-06. **Model:** standard. **Size:** S. **Parallel with:** any.
- **Cites:** plan §2.1, §2.2, §2.5; ADR 0014.
- **Why:** found by EVAL-13's probe on junit-framework (154 `.kt` files): hover on a declaration says
  `` `exact` `` and then `references: 12 exact, 3 possible, incomplete`, with no reason anywhere. The status
  line's reasons are the definition's, which is proved and so complete; the counts have their own, and
  `ReferenceSummary` carries only the bit. An agent cannot tell "Kotlin files are not read", which lasts,
  from "still indexing", which a second question settles.
- The counts carry their reasons (an optional field, a protocol minor) and hover says them beside the
  counts: `incomplete: 154 files in other languages not indexed`. Golden first. A reason the status line
  already gives need not be said twice.
- **Reuse considered:** `incomplete_because` and its wording (`IncompleteReason`'s `Display`).
- **Accept:**
  - [x] a hover whose counts are incomplete says why, with a Kotlin file in the view and while indexing (goldens): `fixtures/lsp/hover-other-languages.jsonl`, `jfl.hover.response.counts`; which reasons pass while a view is indexed, `jfl-lang-java`'s `tests/queries.rs::should_say_which_reasons_pass_when_the_counts_are_incomplete`
  - [x] a daemon of the older minor, which sends no reason, is still read (compat test): `should_read_the_counts_without_reasons_when_a_daemon_of_1_1_answers`
  - [x] the plugin's skill says how to read it, and the probe reads the counts' reasons
- **Done:** `ReferenceSummary.reasons` (protocol 1.2), each reason with `passing`. Hover writes the lasting
  ones first and the passing ones after `for now`; the status line's reasons, when all of one sort, are
  `as above`, and are named again when they are of both.
  - "Partly indexed" is two things: files not read yet (passes) and files no indexer can read (lasts), in
    the same words. `Answer::progress` tells them apart.
  - "Changes seen and not yet indexed" and "watcher lost events" never clear on a view that is not watched
    (overlay, network and FUSE filesystems, macOS past the watch budget), nor the first in a read-only
    worktree, whose cookie cannot be written: both last there (the review, 2026-12-22).
  - `filesystem not watched` counts as lasting though a watch may come back: a wrong `for now` would
    have an agent ask for ever.
  - The status line itself does not mark its reasons; on a declaration the counts line does it for both.
  - `schema_version` stays 1.0: no carrier prints a result before the CLI (M2).
- **Open:** the project model (M3) gives reasons that name other modules than the hover's own; hover must
  then count them rather than name them (plan §2.5).
- **Impact:** protocol (an additive field, minor 1.2); hover's text.

#### LSP-12: Answer for a declaration inside a body
- **Depends on:** LSP-11, LSP-06 (after M1). **Model:** standard. **Size:** M. **Parallel with:** any.
- **Cites:** plan §2.1, §2.2, §2.5; ADR 0014.
- **Why:** found by LSP-11's review with EVAL-13's probe. A declaration inside a body (a local class and its
  members, an anonymous class's method, a parameter, a local variable) has no symbol identity, so the index
  keeps none (`extract.rs`), the query says `NoSymbol`, and `jfl lsp` answers `null` for hover and for
  references, as for whitespace. A null list reads as "no usages", against plan §2.1: no empty answer
  without a completeness statement.
- **First half:** hover says the declaration is local and not indexed. Not done in LSP-11: the query knows
  only that no indexed name is at the position, which is as true of a keyword, a comment or a string, so
  telling them apart needs the file's syntax tree, a new question to the indexer. Only a position with no
  symbol pays for that parse.
- **Second half, weighed:** references from that same tree. A local variable's or a parameter's scope is
  one block, so its uses are all in the file and could be `exact` and complete. A local class's members and
  an anonymous class's overrides can be reached through a supertype elsewhere, so they need the superset
  or stay incomplete.
- Decide how references says it over LSP when it has nothing to list (LSP-09 has the same question). The same for a list that is short: the calls of a
  field's accessors that the deadline or the allowance for proofs left out are said in the envelope alone (PROJ-06's S3).
- **Reuse considered:** `SyntaxIndexer::site_syntax`, which already parses the request's file for a site.
- **Accept:**
  - [ ] hover on each kind above says it is local and not indexed, or describes it; on a keyword, a comment and a string it is still `null` (transcript)
  - [ ] references on each is a list proved whole, or says it is not; never a bare empty answer
  - [ ] a shadowed local variable's uses are not mixed with the outer one's, if references are answered
  - [ ] hover's cost on a position with no symbol is measured on small
- **Impact:** hover and references over LSP; perhaps a protocol minor.

#### LSP-13: Hover never says `complete` while the client holds unsaved text
- **Depends on:** LSP-06 (after M1). **Model:** deep. **Size:** S. **Parallel with:** any.
- **Cites:** plan §2.1, §2.5, §4; ADR 0014; `doc/eval/m1.md`, "What LSP cannot carry".
- **Why:** LSP-06's review. `U.java` is open and `t.mm(1)` is typed, not saved. Hover on `mm` says `0 exact, 0 possible,
  complete`, and references send `[]` with no error. `ContentModified` is raised only when a hit already lies in the changed
  document (`crates/jfl-composition/src/daemon/views.rs`, `overlay_differs`), and a new use is no hit. Claude Code writes to
  the disk first, so it meets this rarely; an editor meets it at once.
- Withhold `complete` for a connection while one of its open documents differs from the disk, with a reason that passes
  ("unsaved changes in N files"). Another connection's answers do not change. **Weigh** indexing the open text instead, so that the
  answer is right rather than withheld: more work, and an input of the generation (model first, ADR 0007).
- **The same for a file of another JVM language** (IDX-34's review): a Kotlin file open in the editor with a use typed and not saved leaves hover
  `complete`, right after and at rest. Its text differs from the disk's, so it withholds the word as an open Java document does.
- References cannot say it (LSP-09 has the same question): decide between an answer with nothing said and `ContentModified`.
- **Reuse considered:** `OpenDocuments` and `overlay_differs`, which already find the differing documents.
- **Accept:**
  - [ ] a transcript: a caller typed and not saved, hover not `complete` and says why; `complete` again once it is saved or closed
  - [ ] the same with a use already in the disk's text
  - [ ] the same with the caller typed in a Kotlin file
  - [ ] another connection to the same worktree still gets `complete`
  - [ ] the plugin's skill still says what `complete` covers
- **Impact:** hover over LSP.

#### LSP-14: An import is counted once in hover
- **Depends on:** LSP-06 (after M1). **Model:** standard. **Size:** S. **Parallel with:** any.
- **Cites:** plan §2.1, §2.5; ver §7.2.
- **Why:** LSP-06's review. Hover's count for a type can exceed the list with `referencesLimit` 0: 6 possible for 5 on
  junit-framework's `WebClient`, and too many on 849 of its types. `imports_naming`
  (`crates/jfl-lang-java/src/references.rs`) matches every segment of an import, the last one too, which is a site
  already; the module comment of `crates/jfl-application/src/queries/references.rs` says only those before the last.
  Too many, never too few. But the skill tells an agent to grep when the list is shorter than the counts, so it costs a needless grep.
- Two types were opened and one import explains each; the test decides whether that is all of it.
- **Reuse considered:** the references query, which already drops the duplicate from its list.
- **Accept:**
  - [x] for every type of the fixture projects, hover's counts equal the length of the whole list:
    `crates/jfl-composition/tests/definitions/references.rs::should_count_in_hover_what_the_list_holds_when_any_type_of_the_fixtures_is_asked`
  - [x] an import that names the type twice (`import a.T.T;`) keeps both; the javac differential still passes
  - [x] the same comparison over small, by count, in this card: of junit-framework's 1,755 types with a header a line
    search finds, asked through `jfl lsp` with `referencesLimit` 0, hover's counts differed from the list on 680 before and on none after
- **As built (2026-12-23):** the last segment was all of it. `imports_naming` gives an import once per qualifier of the name.
  The first field test met the same double count. Hover's line about the list also said only how many `possible` are sent; it now
  says that every hit proved exact is sent as well (ADR 0040), since hover reads no other file and counts as possible what the list
  may prove. The same commit repairs `crates/jfl-adapter-fs/tests/ignores.rs` for a disk that ignores case (macOS's), where two of its
  file names are one and `x/.GIT` is a `.git`; no such disk is in CI, so it was tried with the file names such a disk keeps.
- **Impact:** hover's counts; perhaps protocol goldens.

#### LSP-15: A position is asked of the text that answers it
- **Depends on:** LSP-06 (after M1). **Model:** deep. **Size:** S. **Parallel with:** any.
- **Cites:** plan §2.3, §4.4; ADR 0014; ver §7.5.
- **Why:** the first field test, 2026-12-23. Claude Code opens a file with its text when it first asks about it and never
  says a shell's edits. Once a shell had added a line above a class, hover and references on it answered nothing.
  `jfl lsp` cut the asked column to the line's end in its own copy of the document, and the daemon looked the cut column up
  in the disk's text. Where the old line ended inside another name, that name was answered, by hover as `exact` and
  `complete`: a wrong `complete=true` over LSP.
- The session sends the position as the client gave it; the daemon clamps on the text it answers from (LSP-02's `clamp`), as
  it did for files not open.
- **Reuse considered:** `PositionParams::clamp`. The session's own `Document::clamp` has no caller left and is removed.
- **Accept:**
  - [x] after a shell's edit of an open file each request answers for the name at the position on the disk:
    `crates/jfl-cli/tests/lsp_daemon.rs::should_answer_for_the_name_asked_about_when_a_line_was_added_above_it_on_the_disk_alone`
  - [x] such faults are searched for: seeded sessions through `jfl lsp`, documents opened as Claude Code opens them (ver §7.5,
    `just fuzz-documents`); with the old session its first seed fails at the fourth step
- **As built (2026-12-23):** no model change: `views.qnt` holds neither positions nor overlays. A line past the end of an open
  document is now the daemon's `PositionOutOfRange` (-32012, plan §2.3's typed error), as it was for a file not open, where the
  session said `InvalidParams`.
- **Impact:** LSP answers on open documents that a shell changed.

#### LSP-16: An open document is dated when the client says it
- **Depends on:** LSP-15. **Model:** deep. **Size:** S. **Parallel with:** any.
- **Cites:** plan §3.2, §4.4, §5.2, §6.6; ADR 0014; ver §7.5; `doc/formal-models.md`, LSP-04's obligations.
- **Why:** found beside LSP-15. The daemon dated an open document's text by the file's mtime when the text reached it. A text that
  waited for the daemon's start, or was sent again to another daemon (a restart, or the session's own reconnect after a call
  passed its deadline), got the time of a disk write that had already replaced it. Every question on it was then refused as
  `ContentModified` until the client edited it, and **diagnostics said "no problems", at the client's version, for a file broken on disk**.
  A file of an older time moved into place was refused the same way, since only a later time counted as a write.
- The session looks at the file when the client's message arrives and sends its mtime with the text; the daemon compares for
  equality. The diagnostics give a text the disk has overtaken an older stamp than the disk's.
- **Weighed:** the daemon comparing texts alone (it cannot tell an unsaved buffer from an old one); ctime or the inode beside the mtime
  (a `chmod` or a link would then beat an unsaved buffer).
- **Reuse considered:** `DidOpenParams` and `DidChangeParams`, with one optional field.
- **Accept:**
  - [x] a shell's write before the daemon gets the text, or before it is restarted, is answered from the disk:
    `crates/jfl-cli/tests/lsp_daemon.rs::should_answer_from_the_disk_when_the_daemon_was_killed_after_a_shell_wrote_an_open_document`, and
    both, with files of an older time moved into place, in ver §7.5's sessions
  - [x] an unsaved buffer is still refused after a restart: `…::should_answer_from_a_restarted_daemon_with_the_open_documents_when_the_daemon_was_killed`
  - [x] diagnostics tell the disk's error, with no version: `crates/jfl-composition/tests/pushed_diagnostics.rs::should_publish_the_disk_s_error_when_a_shell_broke_the_file_before_a_daemon_got_the_client_s_text`
  - [x] an older proxy, which sends no time, is served as before (the daemon looks itself), and an older daemon ignores the
    field: protocol 1.3, `crates/jfl-protocol/tests/compat.rs::should_read_documents_without_the_disk_seen_when_a_proxy_of_1_2_sends_them`
- **As built:** a client that saves its own text changes the mtime, and the disk wins with the same text. No model change: `daemon.qnt` holds
  document names only, and `diagnostics.qnt` already orders texts by when they were written, which the daemon now does too.
- **Left:** a write within the same tick of the file system's clock as the client's message, or between the client's read of the file and
  its message, leaves two texts under one time. The document is then refused until the client says it again; never answered wrong.
- **Impact:** protocol (an additive field, minor 1.3); diagnostics and navigation on documents a shell changed.

#### LSP-17: `workspace/symbol` searches the worktree last asked about
- **Depends on:** LSP-06. **Model:** standard. **Size:** S. **Parallel with:** any.
- **Cites:** plan §2.5, §4.1.
- **Why:** the first field test, 2026-12-23. A session's root is the main checkout, and its agents work in worktrees below it.
  `workspaceSymbol` always searched the root, so an agent got the main checkout's symbols and none of its own.
- The request names no document. Claude Code's strings (2.1.357) show a file parameter on every operation and that a file is
  opened when it is not open yet, so what the server knows is which document was last opened, changed or asked about.
- **Reuse considered:** `jfl/symbols` takes any directory of a worktree already; no protocol change.
- **Accept:**
  - [x] the last document's worktree is searched, the root's before any document or when that one is in no worktree:
    `crates/jfl-composition/tests/lsp.rs::should_search_the_worktree_of_the_document_last_asked_about_when_symbols_are_asked`,
    `crates/jfl-cli/tests/lsp_daemon.rs::should_find_symbols_in_the_worktree_of_the_file_last_asked_about_when_it_is_not_the_root_s`
  - [x] plan §2.5 and the plugin's skill say that agents of one session who ask in turn can get each other's worktree
  - [ ] (owner) `workspaceSymbol` asked in Claude Code from two worktrees of one session, on a file not open and on one already open
- **Impact:** LSP capabilities (`workspace/symbol`).

#### LSP-18: Keep proofs per generation
- **Depends on:** LSP-09. **Model:** deep. **Size:** M. **Parallel with:** any.
- **Cites:** plan §2.5, §2.7, §4.3; ADR 0014, ADR 0031.
- **Why:** found by LSP-09's review. A references list of a very common name spends its 2 s on proofs, and what is not proved by
  then is sent as `possible`, most of it cut by `referencesLimit`. Asking again starts from nothing, so the list never settles.
  Since LSP-09 every text is read before the first proof, so under load fewer proofs are made than before, though no place is missed.
- Measured on a synthetic repository of 20,003 files, a class used in most of them, settled, six runs a row, proved hits before
  LSP-09 and with it:

  | Burners beside it | Before | With LSP-09 |
  |:--|:--|:--|
  | 4 | 1,915 to 2,062 | 1,751 to 1,937 |
  | 8 | 2,107 to 2,197 | 1,611 to 1,923 |
  | 16 | 1,748 to 1,977 | 1,539 to 1,829 |

  One list said "1,772 exact and the 50 nearest of 18,228 possible", where before it said "of 11,209": the count is now the whole.
  References of a common name took 1,570 ms against 1,483 (+6 %, 12 runs).
- **Scope:** the proofs made for a target in one generation are kept, bounded in number and bytes, and asking again goes on from them;
  a new generation starts afresh. No proof is carried from one generation to another here.
- **Reuse considered:** `QueryCache`, which the daemon holds beside the view service and which keeps each view's snapshot for its
  generation, but no proofs.
- **Accept:**
  - [ ] asked again on a settled view, the list of a very common name has more proofs each time, until none is cut short
  - [ ] a proof is never used in another generation than its own (a test that changes the file it rests on)
  - [ ] the memory kept is bounded, measured part by part in `doc/bench/README.md`
  - [ ] the table above measured again; the freshness and query rows of plan §1.7 no slower than `bench-gate` allows
- **Impact:** speed; memory.

#### LSP-19: What a client sees of every reason an answer may be short
- **Depends on:** LSP-09, LSP-17. **Model:** standard. **Size:** S. **Parallel with:** any.
- **Cites:** plan §2.1, §2.3, §2.5; ver §2; ADR 0014.
- **Why:** the first field test, 2026-12-23: the daemon knew why an answer was short or incomplete, and on the way to the client
  the reason was dropped. No test asked, since each looked at one method and one reason.
- **Reuse considered:** the in-memory pipe and the session, link and wire conversions of the product; no new dependency.
- **Accept:**
  - [x] one table says what the client sees of every `IncompleteReason` for every method served, and each cell is run from the daemon's
    answer to the client's bytes (`daemon::lsp::losses::should_show_the_client_each_reason_or_say_why_not_when_an_answer_is_incomplete`);
    a cell in which nothing is seen says why
  - [x] the same for every `Missed`: the list, `ServerCancelled` or `RequestFailed`, with its words
    (`daemon::lsp::losses::should_send_no_list_and_say_what_to_do_when_the_list_missed_hits`)
  - [x] a new reason, a new `Missed` or a new method does not compile until it has its cells; `Views::unindexed` has no wildcard over
    what was asked either
  - [x] found by the table: `workspace/symbol` and `documentSymbol` called themselves complete though a file did not parse and had lost
    declarations (`tests/definitions/references.rs::should_say_syntax_errors_of_symbols_when_a_file_that_does_not_parse_lost_one`)
- **As built:** the reasons that reach no client though they matter are marked `Gap` in the table and are LSP-21's.
- **Impact:** symbols are no longer called complete in a view with a file that does not parse.

#### LSP-20: Replay sessions as Claude Code has them
- **Depends on:** LSP-14, LSP-16, LSP-17, IDX-56. **Model:** standard. **Size:** S. **Parallel with:** any.
- **Cites:** plan §2.3 to §2.5, §4.1, §4.4, §5.1; ver §7.5, §7.7.
- **Why:** the first field test, 2026-12-23, found faults that every test had passed, because the tests asked as no real client does.
- **What Claude Code does.** Observed: it opens a file with its text when it first asks about it, says nothing of a shell's edits, asks at positions
  of the disk's text, and asks one session about files of other worktrees. Reported (plan §5.1): one `jfl lsp` per subagent. Assumed: it never closes a file, sends no
  `workspace/didChangeWatchedFiles`, asks several questions at once, and says its own edit by `didChange` with the whole text and `didSave`
  after the disk has it. Its public documentation (read 2026-12-24) says nothing of these notifications.
- **Reuse considered:** `Live` and the worlds of `lsp_daemon.rs`. No new dependency.
- **Accept:**
  - [x] sessions over several worktrees, a subagent's file in another worktree than the root, shell edits, a daemon killed after one:
    `crates/jfl-cli/tests/claude_code/mod.rs::should_answer_each_agent_from_the_disk_of_the_worktree_it_asks_about_when_only_shells_edit`;
    red without LSP-14's, LSP-16's or LSP-17's fix
  - [x] clients that never stop asking, a cold start among them, each answered and each with a whole worktree within a count of its own answers:
    `…::daemon_or_jvm::should_answer_every_agent_and_index_every_worktree_when_none_of_them_stops_asking`; red without IDX-56's step after a question
- **Not caught here:** IDX-56's order of views (the one asked about last first). By path instead, each worktree still becomes whole within the count;
  `crates/jfl-application/tests/view_service.rs::should_read_a_slice_of_the_view_asked_about_last_when_two_have_deferred_files` pins it.
- **Known limits, not tested as faults:** the first list of a very common name (LSP-18), and first questions that pass their deadline at nine new
  worktrees of a large repository.
- **Impact:** tests only.

#### LSP-21: Say when symbols, an outline or implementations are not whole
- **Depends on:** LSP-19. **Model:** deep. **Size:** M. **Parallel with:** any.
- **Cites:** plan §2.1, §2.5; ADR 0014.
- **Why:** LSP-19's table. Three answers look whole and are not, and nothing says so:
  - `workspace/symbol`: a short list or `[]` while the view is partly indexed or stale, when time ran out, at the cap of 100, for a
    query over the length limit, and where a file does not parse or is of another JVM language.
  - `textDocument/documentSymbol`: `[]` for a file that jfl cannot index or has not read.
  - `textDocument/implementation`: cut at 20,000 candidates.
- **Scope:** as for references (LSP-09): what asking again would mend is waited for and then refused with `ServerCancelled`; what it would not
  mend is said, or refused with `RequestFailed`. What is true of nearly every answer stays unsaid. Protocol fields are additive.
- **Reuse considered:** `Missed`, `refused` and the link's waiting lists.
- **Accept:**
  - [x] no cell of LSP-19's table is a `Gap` that names this card
  - [x] a search of a view still being indexed is never answered `[]`, nor with a list that lacks the very name asked for
    (`views::tests::should_never_send_an_empty_search_of_a_view_not_wholly_read_when_whole_is_asked`; reworded 2026-12-24: once the name is
    found it is sent, though another declaration of it may still be missing, and a message says so)
  - [x] the refusal names up to five like names with their files, and an empty query neither waits nor fails
    (`…::should_name_five_at_most_of_the_names_found_when_the_very_name_was_not`)
  - [x] an empty search of a view wholly read is an error only when a file that is not searched may write the name
    (`…::should_refuse_an_empty_search_only_when_a_file_not_searched_writes_the_name`)
  - [x] no outline of a file that was not read (`…::should_say_why_there_is_no_outline_when_the_document_is_not_indexed`)
  - [x] asked first in a cold worktree through the real `jfl lsp`
    (`crates/jfl-cli/tests/claude_code/mod.rs::daemon_or_jvm::should_find_the_class_or_say_to_ask_again_when_a_search_is_the_first_question_in_a_worktree`)
  - [x] the latency of a first search, before and after, on small and medium (`doc/bench/README.md`)
- **Decided:** hits with a message, not a refusal, once the very name is found (plan §2.5 says why). What Claude Code does with an
  error and with a message, observed and assumed, is in `doc/plugins.md`.
- **Known limits:** a prefix search in a worktree that takes longer than 5 s to index (large does) is refused until it is indexed; in an empty search, the files that are not searched are looked through for the query as a whole word, so a prefix of a name they
  declare is not noticed; an outline of a file that does not parse may lack declarations, which its pushed diagnostics tell.
- **Impact:** agents no longer read a missing symbol as "it does not exist". Protocol 1.5 (`whole` on `jfl/symbols` and
  `jfl/documentSymbols`). LSP capabilities (`workspace/symbol`, `documentSymbol`, `implementation`).

#### LSP-22: Refuse an empty list of implementations that another language's file contradicts
- **Depends on:** LSP-21. **Model:** standard. **Size:** S. **Parallel with:** any.
- **Cites:** plan §2.1, §2.5; ADR 0014, ADR 0043.
- **Why:** an audit of what LSP-21 left. An implementations list that lacks a Kotlin or a generated subtype looks whole, and LSP-19's table said that hover tells: it does not always.
- **Hover's `complete` is true, and the fault was in our text.** With `Sub extends Base` in Java and `class K : Sub()` in Kotlin, hover on `Base` counts one reference, `complete`. `K.kt` never writes `Base`, so no
  reference is missing; it is the list of implementations that lacks `K`, and its envelope says so (`complete=false`). Nothing is to be fixed in the counts: the table and the skill read them as if they spoke of subtypes. So it is with generated code.
- **Scope:**
  1. An empty list is `RequestFailed` when a file of another language is *seen* to extend the type or one below it, and for a method to override one of its name. Protocol unchanged: `whole` asks for it, so the CLI keeps the labelled envelope.
  2. A local class spelled with Unicode escapes is said by `window/showMessage`.
  3. The table's two cells give the true reason; it has no `Gap` left, so that value is gone.
  4. The skill says what no list has, what an empty search means, and what an outline leaves out.
- **Seen, not doubted:** what withholds `complete` counts every doubt (`Header::may_name`: a function that returns the type, an import above the name, any AspectJ file). As a reason to refuse, that would be wrong most of the time. `Header::extends`
  reads back from the name to the word that declares the type, and says yes only inside its list of supertypes. Kotlin and Groovy have such a reading, by the words outside their comments.
- **Known limits:**
  - a Scala, Xtend or Clojure subtype still leaves `[]`, with nothing said, as before;
  - a Groovy property that implements a getter, and an override that is written otherwise than Kotlin's `override fun name(` or Groovy's `type name(…) {`, are not seen: `[]`, as before;
  - a type is known by its simple name: a Kotlin class that extends another library's type of that name refuses the list wrongly. So does, for a method, an override of that name in another class of the same file.
- **Measured** (every type and method of the corpora whose list is empty, not only the 400 that `bench-complete` samples; its samples refuse none):
  - small: 0 of 3,061 types and 0 of 12,264 methods;
  - medium: 6 of 13,587 types and 7 of 66,723 methods, each read against its file. Two of the 13 are wrong: `SecurityManager` and its `allowAccessTo` in `framework-docs`, which declares that interface once in Java and
    once in Kotlin, under one full name; the Kotlin object implements the Kotlin one. The other 11 are right: five Java types that a Groovy script or a Kotlin test extends, and six methods that these override.
  - The first rule for methods, "the file writes the name", refused 7 of small's methods, all wrong: a Kotlin test class that calls the assertions it inherits. The second, "declares a method of it", refused 11 of medium's 18 wrongly
    (a class of the same name with its own methods, and a test class beside the subtype). Hence `override`. The figures for medium are the second rule's over everything, asked again by the last rule, which is narrower, of all that the second had refused.
- **Stays `[]`:** a search for a name that is used here and declared elsewhere (a library's or a generated type). It is true, and the skill says how to read it; PROJ-05 and PROJ-09 will give an answer.
- **Not refused:** a list with a hit, and an empty one that only generated code may contradict: which processors write subtypes is in no table, so every class in a file with Lombok would be refused. PROJ-09 finds the generated class.
- **Stop rule:** if more than a quarter of small's empty lists would be refused (`just bench-complete small`), the refusal does not land.
- **Reuse considered:** `Header`, the names of other languages' files, `Missed`, `refused`.
- **Accept:**
  - [x] hover's counts complete and the implementations not, for the program above: `tests/definitions/other_languages.rs::should_keep_hover_s_counts_complete_when_only_a_subtype_of_a_subtype_is_in_another_language`
  - [x] the share of empty lists refused, on small and medium, each refusal read against its file, and how many are wrong because the type extended is another of the same name
  - [x] an error only for an empty list that a file contradicts: `…::should_miss_an_implementation_only_when_a_file_is_seen_to_extend_the_type`, `…::should_send_the_list_when_it_has_one_implementation_or_nothing_can_extend_the_type`,
    `views::tests::should_refuse_no_implementations_only_when_a_file_of_another_language_extends_the_type`, and over LSP `fixtures/lsp/implementation.jsonl`
  - [x] `supertypes::tests::should_see_a_supertype_only_when_it_is_in_the_list_of_a_type_s_header`, `…::should_see_a_method_only_when_it_is_declared_with_a_body`
  - [x] no `Gap` in the table
  - [x] planted faults, each caught by a named test (14): every doubt counted, a list with a hit refused, the method's name not asked, a call of it taken for one, Kotlin's `override` not asked, a closed type asked
  - [x] runs on the bench corpus: `just bench jfl-instructions small`, against 4e7276e on the same machine: `open` +0.24 %, `name_tables` +0.01 %, no other above +0.01 %; and the figures above
- **Impact:** LSP `textDocument/implementation`: an error where `[]` was probably wrong. The names of other languages' files are read again once.

#### LSP-06: ⛳ M1 gate suite and the blocking bench gate
- **Depends on:** BENCH-04 (the workflow, its runner class and its history; found missing 2026-12-22), LSP-03, LSP-04, LSP-05, LSP-07, IDX-19 (the cold index, orchestrator 2026-11-25), IDX-21 (macOS's 21-root ceiling, 2026-12-21), IDX-22 (a mount inside a watched view, a known `complete=true` hole, orchestrator 2026-12-21), IDX-30 (a deleted worktree's view is never freed, orchestrator 2026-12-22), IDX-32 (the change fuzzer, orchestrator 2026-12-22), IDX-41 (a `.gitignore` that is a link, a known `complete=true` hole, IDX-39's review, 2026-12-22), IDX-42 (braces in a `.gitignore`, the same, IDX-41's review, 2026-12-22), IDX-43 (`core.ignoreCase`, the same, on macOS by default, 2026-12-22), LSP-11 (hover's unexplained `incomplete`, EVAL-13, 2026-12-22), the owner's word on ADR 0041 (LSP-10; accepted 2026-12-23). DEC-06's first half, the `referencesMode` default, is decided (2026-12-21) and no longer waits for E0, nor this card on it. **Model:** deep. **Size:** M. **Parallel with:** none.
- **Cites:** plan §1.7, §10.1; ver §7.2, §10, §11; ADR 0014, ADR 0017, ADR 0031, ADR 0034.
- The M1 gate as tests, through `jfl lsp` (ADR 0034): the envelope on 50 golden cases (protocol
  goldens, and their LSP mapping); the completeness mutation test adding a caller in each module
  of each multi-module fixture; 10 concurrent worktrees (linked, under `.claude/worktrees/`)
  queried in parallel with no cross-view result and no duplicate workspace symbol; freshness under
  shell edits (`git checkout`, `git stash`, `sed -i`, `rm`) answered correctly without `sync`; the
  LSP conformance suite; `initialize` latency from the benchmark; the M1 rows of plan §1.7
  measured on the corpus through `jfl lsp`, with the `jfl-bench` runners that need a product:
  freshness lag (edit a file, time until the next request sees it) and the marginal cost of 1, 3
  and 10 linked worktrees. `bench.yml`'s `bench-gate` becomes blocking: from here a tracked metric
  that regresses by more than 10 % on its fixed runner class fails the run on `main`, and a red
  `bench-gate` is fixed like red CI. The tracked metrics are the eleven BENCH-04 measured steady:
  `jfl-instructions/small/` `index`, `walk`, `open`, `name_tables`, `definition`, `hover`, `references`,
  `symbols`, and `jfl-worktrees/medium/` `rss_base_peak`, `rss_base`, `rss_per_worktree/10`; latencies and
  index times are reported only. It stays out of `ci.yml`, `check` and `land.sh` (fnd §9).
  `doc/eval/m1.md` lists the gate items and their tests.
- **Slice 1 (2026-12-22): the gate as tests, the M1 rows measured, the gate's comparison.**
  - `crates/jfl-composition/tests/m1_gate.rs` asks a real daemon through its protocol and through
    `jfl lsp`; no wrong `complete=true` was found. The completeness oracle adds a use in each module of
    `tools/jfl-bench`'s multi-module fixture, the only one until PROJ's.
  - `jfl-bench` gains the `jfl-worktrees` suite, the other operations and the settle in `jfl-lsp`,
    and `gate`, the comparison `bench-gate` will run.
  - **Three rows of plan §1.7 are over budget here** (`doc/eval/m1.md`): `workspace/symbol` (closed by LSP-10), and
    the memory of an extra worktree (within since IDX-29) and of the large tier (still over; the owner
    waived it for M1 on 2026-12-22, BOOT-08, so this card does not wait for it).
  - **`bench-gate` is not switched on:** BENCH-04 had not built `bench.yml`, and with the metrics of then
    the 10 % rule fails unchanged code in 82 % of comparisons on this VM.
- **Slice 2 (2026-12-22): `bench-gate` blocks.** `block` is the default of `mode`, after seven stored runs of
  unchanged code on four CPU models, no warning in the six that had a baseline, and both planted runs. A failed run is not stored, so
  a regression keeps `main` red until it is fixed, reverted or accepted by the owner (`doc/bench/README.md`,
  "When `bench-gate` is red"). The cold rows on the runner: medium within, **large over** (IDX-33). Its large
  opens were not cold, since the bench dropped the page cache without a `sync`; it now calls it.
- **Creep: option 2, decided 2026-12-22** by the orchestrator, under the owner's standing words, on an advisor's recommendation;
  BENCH-07 builds it, and until then creep warns. The gate needs no fixed point to block; failing on creep does, and
  a fixed point is a second budget for each metric beside plan §1.7. The options were:
  1. **leave it a warning** against the best five-run median of the last fifty stored runs. Costs nothing;
     creep slower than 10 % in fifty runs shows only in the chart;
  2. **fail against values recorded at the last ⛳** (chosen): the medians of the last five stored runs,
     committed to the repository at each checkpoint, moved only there or with a regression the owner accepts.
     Bounds what may add up between two checkpoints to 10 %; costs a file and a step of the checkpoint;
  3. **fail on the present warning**, the moving window. No file, but a regression the owner accepted
     would keep failing until the better runs have left the window, so it needs an exception list.
- **Slice 3 (2026-12-22): the evidence for the checkpoint.** Every push since slice 2 ran in `block`, fifteen of them with its own, all green. IDX-22, 30, 32,
  39, 41, 42, 43 and LSP-11 are in, and `doc/eval/m1.md` names their tests. The cold rows are recorded by processor, and there medium is not
  within its budget everywhere, as slice 2 had it. The field-test probe ran on the three corpora: nothing wrong, and almost nothing `complete`.
- **Its review (2026-12-22)** found no wrong number, and two ways to a wrong `complete` that `doc/eval/m1.md` did not name: Java that Git ignores,
  generated code first of all (a premise for the owner), and hover beside unsaved text (LSP-13). It checked 106,942 uses that javac binds on
  junit-framework's code under `complete`, and none was missing.
- **Decided by the owner, 2026-12-23** (`doc/eval/m1.md`, "For the checkpoint", 1 to 5): ADR 0041 accepted; `complete` covers the
  view's files (ADR 0043, built by IDX-52); BENCH-05's cases move to SEM-07; E0 comes after M1 (EVAL-04) and DEC-02 is a
  one-page memo after the field test; the reference machine is the owner's Mac, idle, and the cold rows do not hold M1.
  **M1 has not passed:** the first field test (2026-12-23) found blocking faults, and the second, short round has not been run.
- **Work goes on without the second round** (the owner, 2026-12-25): this card and decision 7 stay open on it, and no task that names this card waits for it (`doc/eval/m1.md`, "Evidence so far").
- **Remains, in `doc/eval/m1.md`, "For the checkpoint":** the owner's decisions 6 and 7 and runs. For the orchestrator: the ⛳ review, and
  recording creep's first values (BENCH-07).
- **Reuse considered:** the goldens of IDX-10, the oracle of IDX-11 and the transcript client of LSP-01,
  extended; `jfl-bench compare`'s band has no direction, history or rerun, so `gate` is its own.
- **Accept:**
  - [x] every automatable gate item has a passing test named in `doc/eval/m1.md`
  - [x] whether creep (`doc/bench/README.md`) fails too, and against what: against values recorded at each ⛳, first at this one
    (orchestrator, 2026-12-22; built by BENCH-07, a warning until then)
  - [x] `bench-gate` blocks on `main` (`tools/jfl-architecture/tests/bench_workflow.rs::should_block_when_a_push_or_a_plain_dispatch_starts_it`) and fails a planted 20 % regression that reproduces (run 51004009201)
  - [ ] the M1 rows of plan §1.7 measured (done in the sandbox, `doc/eval/m1.md`), with the reference-machine run (owner) where the sandbox differs: the cold large row does, on the bench runner
  - [ ] the full syntax index of medium after a page-cache drop on the bench runner within 2.5 s, confirming IDX-19's sandbox median (2,289 ms, 8 % headroom): ticked on run 51006859317 (2,227, 2,289 and 2,346 ms, a Xeon 6975P-C) and **open again**: within on both Xeons and the EPYC 9V45, **over on the EPYC 7763 (3.3 to 3.4 s) and 9V74 (2.9 s)**; in the sandbox, 2026-12-22, a median of 2,171 ms
  - [ ] the same of large, measured against its 13 s (IDX-19 projects 8.4 to 14 s): **open**. After IDX-33 and IDX-45, by processor (`doc/eval/m1.md`): 12.8 and 12.9 s on the Xeon 6975P-C, 13.0 s on the EPYC 9V45, **over** on the Xeon 6973P-C (13.4 s), the EPYC 9V74 (16.4 s) and the EPYC 7763 (20.3 and 21.0 s). In the sandbox a median of 11,847 ms (one of three 13,122), before both
  - [ ] (owner) a real Claude Code smoke test with shell edits across 3 worktrees using the LSP plugin,
    recording whether Claude Code declares `textDocument.publishDiagnostics` in its `initialize`
    (LSP-04's open question; else `jfl lsp` pushes it no diagnostics; `doc/plugins.md`, LSP-05's
    owner step 2)
  - [x] the large tier's request queued behind a cold open's settle, measured through `jfl lsp`
    against the LSP plugin's `requestTimeout` of 10 s (plan §2.6, LSP-05's "Left"; medium's settle
    is 2.45 s, IDX-19); over it, the plan's timeout or the settle changes, by the owner's call (at most 0.54 s of the 10 s
    on large, in the sandbox, for a hover, the only request timed: a request waits behind one slice of the settle, not all of it;
    `just bench jfl-lsp large`'s `settle_request_max_ms`)
  - [ ] (owner) the field test (`tools/field-test/SCENARIOS.md`; decision 7 of `doc/eval/m1.md`, open), its aggregates in `doc/eval/m1.md`. Its scenario I stands in for E0, which is EVAL-04's, after M1 (the owner, 2026-12-23)
  - [x] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects. The real-corpus cases (BENCH-05), which do not exist, moved to M4's gate, SEM-07 (the owner, 2026-12-23). What there is on real repositories, and what it cannot see: `doc/eval/m1.md`, "Real repositories"
- **Impact:** none.

### Lane PREC: precision from source alone, before the CLI

What the resolver there is (`jfl-lang-java`) can prove, and offer, without a project model (ADR 0044, the owner,
2026-12-23). It runs after M1 and before lane PROJ (ADR 0047), one card at a time and in the order given below the rules, PREC-09 left for after the CLI; the memory lane is the
other lane. One exception: PROJ-06, lane PROJ's first card, needs nothing after PREC-03 and may start before the rest. Rules for every card:

- **`exact` only with evidence, and nothing leaves the superset.** A new proof is a row of `prove.rs`'s `ALLOWLIST`, with
  the javac differential for it (`crates/jfl-composition/tests/definitions/`), its ways to be wrong each a refused case.
- **No new field in the summaries.** What a proof needs from the use's own file is read from the tree the query parses
  already (`JavaSiteSyntax`). So the store's format is the memory lane's alone, and the lanes meet only in the names of
  the types IDX-23 renames: it runs beside PREC-01 or PREC-02 only, and a later card starts from it or before it.
- **A type that leaves the view ends the proof.** A supertype that is not in the view may declare the member or the type.
- **Shares before and after**, on small, medium and large, against javac (PREC-02): uses proved, definitions answered,
  and uses of another class among a references list's first 50.

Measured at e0a58e7 on 2026-12-23, in the sandbox under load, on uses that javac binds to a declaration of the view
(small with most of its libraries on javac's classpath, the others with none, so theirs are weaker):

| | small | medium | large |
|:--|--:|--:|--:|
| definitions answered over LSP, all right | 27 % | 32 % | 12 % |
| references proved, of all uses of 400 random declarations | 15 % | 21 % | 12 % |
| the same, 100 methods whose name is used 200 times or more | 12 % | 5 % | 0.1 % |
| of their first lists, uses of another class of the view | 45 % | 55 % | 33 % |

**The order from 2026-12-25** (the orchestrator, by the measurement below): PREC-10 and PREC-11, then PREC-05, PREC-13, PREC-06, PROJ-06's second step, PROJ-03, PROJ-04
and PROJ-07, then **a new measurement** before anything else is chosen among libraries' supertypes (PROJ-08), overloads told apart by their arguments' types and
receivers that are calls. The last two have no card. PREC-07 and PREC-08 order what is not proved and are not in it.
**Since 2026-12-29** what is wrong comes before what is missing: PREC-20, PREC-21, PREC-22, PREC-26, PREC-23. Then what the Gradle model gives back: PROJ-02's first step and PROJ-08, and after them PROJ-12.

What stops a proof was counted at 75c8de5: 60,000 uses drawn evenly from all files of each repository, of which javac binds 37,202 (fineract), 39,773 (small) and 40,914 (medium) to a
declaration of the view. Per cent of those proved by definition, each row on top of the one above, and the points it adds:

| | fineract | small | medium |
|:--|--:|--:|--:|
| at 75c8de5 | 22.3 | 47.6 | 52.1 |
| PREC-10 and PREC-11 | 53.5 (+31.2) | 53.1 (+5.5) | 59.8 (+7.8) |
| PREC-05 | 60.9 (+7.4) | 57.5 (+4.4) | 68.6 (+8.8) |
| PREC-06 | 66.3 (+5.4) | 61.6 (+4.0) | 72.6 (+4.1) |
| PROJ-06, step 2 | 73.3 (+6.9) | 61.6 | 72.6 |
| the JDK's supertypes | 76.7 (+3.5) | 63.8 (+2.2) | 78.3 (+5.7) |

**From PREC-05 on the figures are upper bounds**: the refusal was switched off, and the rule that replaces it will refuse some. PREC-05's took the receiver's type from javac, PREC-06's took a lambda and a `switch` for
plain code, PROJ-06's took Lombok to add nothing, the JDK's took its types to be empty (which gave 3 wrong proofs on medium). Of the first row, 23.3 points on fineract are PREC-10's, for one
file of that repository's build. **Not to be mixed with lane PROJ's older table:** that is a prototype's, over other uses, and its first row refuses every file that names Lombok, which PROJ-06's first
step no longer does.

#### PREC-01: A likely definition over LSP
- **Depends on:** LSP-06. **Model:** deep. **Size:** S. **Parallel with:** PREC-02, IDX-23.
- **Cites:** plan §2.2, §2.5; ADR 0014, ADR 0045.
- **Why:** the query often holds one candidate that the scope rules bind, and `translate::definition` drops it. A build
  that sent up to five candidates, those by name alone included, answered 83, 80 and 67 % of the definitions of small, medium and large.
- **Scope:** where nothing is proved, send what the scope rules bind (one declaration, or a type's overloads), five at most.
  **Not** what only shares the name, as a call on a local or a field has it: in the same measurement a third of the answers to
  those on small were wrong, against one in 26 of the rest. PREC-05 answers them by the receiver's written type.
- **Hover on the use says so**: `likely, not proved: <reason>` where it says `unresolved` today, so that LSP has a place that
  tells the two apart. The envelope does not change, and `complete` stays false for such a target.
- **`new T(…)` gives the constructor** when `T` is only a candidate too and its argument count leaves one; else `T`
  (the orchestrator, 2026-12-24). It is the one candidate of the envelope that changes. Implementations asked there stay `T`'s.
- The plugin's skill says that a definition can be a likely one, and that hover tells.
- **Reuse considered:** the scope rules' candidates and `Unproved`'s two reasons; nothing new.
- **Accept:**
  - [x] transcripts, golden first: a likely definition, a proved one sent alone, more than five, and a name-only candidate, both `[]`:
    `fixtures/lsp/definition-likely.jsonl`
  - [x] hover's words for each (the same transcript), and `jfl/definition`'s envelope unchanged (its goldens did not move), but for `new T(…)`:
    the same transcript, and `crates/jfl-lang-java/tests/queries.rs::should_offer_only_the_constructors_the_arity_leaves_when_a_bound_type_is_created`
  - [x] definitions answered, right and wrong on the three tiers, library names included; wrong ones among the likely at most 4 %
    (the orchestrator, 2026-12-24): 1.5, 0.4 and 0.6 % (`doc/bench/README.md`, "Likely definitions")
  - [x] the plugin's skill and plan §2.5 say it, each claim with its test:
    `crates/jfl-composition/tests/plugin.rs::should_say_hover_tells_a_likely_definition_when_the_lsp_plugin_s_skill_guides_an_agent`
  - [x] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects (the same section); BENCH-05's cases do not exist yet
- **Left:** `new R(…)` of a record with another constructor beside its canonical one offers only the declared ones; `super(…)` in
  a class named like its superclass offers its own; and a name in a nested class whose supertype is not in the view offers the outer
  class's member, which the supertype's may hide (`leafName()` in a `Builder`). A call there is offered the only method of its name even
  where the argument count does not fit (`get()` for `get(K)`), so for that one a check of the count would do. They are nearly all
  of the wrong ones `just precision` finds: 6, 12 and 83 of about 50,000 likely answers a corpus. All are candidates, never proofs.
- **Impact:** LSP capabilities (definition); hover's status line; `jfl/definition`'s candidate for `new T(…)`; the plugin's skill.

#### PREC-02: The shares, measured against javac by one recipe
- **Depends on:** LSP-06. **Model:** standard. **Size:** M. **Parallel with:** PREC-01.
- **Cites:** plan §1.7; ver §7, §10; ADR 0031, ADR 0044.
- **Why:** every card of this lane reports the same shares, and a wrong `exact` must be seen on real code, not only on fixtures.
  It is also the first guard against a product that gets less useful (the orchestrator, 2026-12-24): `bench-gate` holds speed only.
- `just precision <corpus>`: javac's bindings of the corpus's sources, attributed with errors
  (`tools/javac-bindings/CorpusBindings.java`), then all of small's uses and declarations, or a sample with a fixed seed, asked in process and translated
  as `jfl lsp` does (`crates/jfl-composition/benches/precision.rs`): the shares, and **every `exact` that javac binds elsewhere and every
  `complete` list without a use that javac knows, listed**.
- **It gates on small** (the orchestrator, 2026-12-24; the card said "never gates"): `bench.yml`'s job `precision`, on every push,
  holds each figure to its pin in `tools/jfl-bench/precision/small.json`. Worse by more than the allowance fails; better asks for the pin to
  be moved in the same commit. Only the owner accepts a worse product, but for a small fall in `complete` that prevents a wrong one (`doc/bench/README.md`, "When `precision` is red"). Medium and large are run by hand.
- **No figure depends on the machine:** in the run no deadline can pass. So an answer that a real deadline cuts is not seen here.
- **javac has no library of the corpus** (the card asked for them on small). Twenty JARs, 20 MB, would be fetched on every run to judge
  about 16,000 places more on small, most of them library names; and recorded bindings would commit positions of an EPL-2.0 repository, which
  `doc/bench-corpus.md` rules out. What javac cannot judge without them is left out of the shares and counted, a call among overloads with an unknown type included.
- **Reuse considered:** `tools/javac-bindings` (its fixtures' oracle stays: it refuses a source with errors, by design), the bench's
  view service and `Ask`; `jfl-bench gate` compares with a history, which figures without noise do not need; a `scip-java` index needs the corpus built (BENCH-05).
- **Accept:**
  - [x] the recipe on small, medium and large, with the machine named, its rows in `doc/bench/README.md` ("Usefulness against javac")
  - [x] no wrong `exact` and no false `complete` found on the three. On small and medium that includes proofs at variables, type variables and
    packages, and the proofs javac cannot judge are counted (21 and 770 on small, beside 28,933 held)
  - [x] the same figures from two runs, one of them on a busy machine
  - [x] a drop in any figure fails, a rise asks for the pin: `tools/jfl-bench/src/precision.rs::should_fail_when_any_one_figure_is_worse_by_more_than_its_allowance`
    and `::should_give_the_pin_to_write_when_a_figure_got_better`; the job runs on every push:
    `tools/jfl-architecture/tests/bench_workflow.rs::should_fail_on_a_drop_in_usefulness_when_a_push_lands`
  - [x] planted wrong proofs, one at a variable among them, and a planted false `complete` are listed, and fail (`just precision small plant`)
  - [x] the job's first run on `main` is green, and its time is in `doc/bench/README.md`: af2602c, 3 min 17 s
- **Left:** a likely definition names the field that a variable shadows, at 6 uses on small and 7 on medium: a pattern variable, or a
  variable used inside an anonymous class. PREC-05 and PREC-06 must not prove there.
- **Impact:** CI (`precision`, outside `Required`).

#### PREC-03: Prove `Type.member`, single static imports and the import's own name
- **Depends on:** PREC-02. **Model:** deep. **Size:** M. **Parallel with:** IDX-36.
- **Cites:** plan §1.7, §2.1, §5.6; ver §7; ADR 0014, ADR 0044. JLS 6.4.1, 6.4.2, 6.5.2, 7.5.1, 7.5.3, 15.12.1.
- **Scope:** three constructs: a member behind a type's name; a name or call bound by a single static import; the type a
  single-type import names. First commit: the import's own name, the smallest.
- **Refused, each a case:** a variable, parameter, pattern or field of the qualifier's name, inherited ones included (6.4.2);
  a member that the owner or an enclosing type may inherit from outside the view; two static imports of one name; a method of an
  enclosing type before a static import's (15.12.1); a type declared twice in the view; an owner that Lombok changes.
- **With the first envelope goldens that move**, the words of a likely candidate: hover and `why` say "matched by name and arity (bound by scope
  rules read from syntax, not proved)" of a field or a type too, which has no arity (`WhyPossible::NameAndArity`'s words; the code stays).
- **The time allowance for the proofs starts here** (ADR 0044): a fixed part of the request's time, nearest files first,
  checked before each file's parse and in each lookup. A use it does not reach stays `possible` and says so; it never makes the list
  incomplete.
- **Accept:**
  - [x] each construct in `ALLOWLIST`, with the javac differential and every refusal above: the project `tests/fixtures/javac/proofs`, whose lines
    say what is proved and what refused, and views that no compilation shows (`tests/definitions/proofs.rs`)
  - [x] no wrong `exact` under `just precision` on the three tiers; the shares before and after (`doc/bench/README.md`, "Since then")
  - [x] the allowance's edge: what is reached is `exact`, the rest `possible` with the reason, and the whole list the same:
    `tests/definitions/references.rs::should_prove_the_nearest_files_when_the_allowance_reaches_no_more`. It counts what is parsed and
    reads no clock (the orchestrator, 2026-12-24), so there is no fake one; the 2 s deadline is still read before each parse and in each lookup
  - [x] references within plan §1.7's 300 ms p95 on medium, common names included, and widely used types, a new row of `just bench-queries`
  - [x] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects (the same section); BENCH-05's cases do not exist yet
- **Done:** random programs against javac hold the proofs too (`just proof-programs`, ver §7.6): no wrong proof in 3,497 programs with 20,544 proofs.
- **The allowance is 4 MiB of files parsed, in place of "about 100 ms"** (the orchestrator, 2026-12-24): counting bytes gives the same answer on every machine and under
  every load; it stays inside plan §1.7's 300 ms on medium; and 2 MiB leaves seventeen times as many places of widely used types unchecked (7,699 for 445).
- **`bench-gate`, `jfl-instructions/small/references`:** proving more parses more files. The first commit alone reads 4,807,220,419 for 4,234,434,102 (+13.5 %), and the second read
  4,746,649,103 (+12.1 %) before its last change, both over the gate's 10 %. The owner accepted that on 2026-12-23, for this one metric: searches on very common names may
  get slower inside the 300 ms row with a fixed allowance (DEC-06, ADR 0044), and the suite asks only names with 200 uses or more. **It is not needed:** profiled, nearly all of the
  files parsed could prove nothing, so the tables are now asked first for bare names too (`Resolver::may_be_member`), and the two commits together read
  1,632,598,222 (-61 %), with `definition` -81 % and `hover` -88 %. They land in one push, since the gate judges its last commit.
- **What is asked of the tables is bounded by the file and not by its sites** (the review's R1): each question once, one step budget and the deadline for all the sites
  of a file (`jfl-lang-java`'s `resolve::tests::should_ask_once_for_all_sites_when_they_ask_the_same_of_a_file`); what is cut goes to the proof, which says so
  (`should_say_that_no_use_was_checked_when_the_deadline_passes_while_the_file_is_looked_up`). A definition asks for one site, with a budget and the deadline of its own.
- **Left:** a member type behind a type's name (`Outer.Inner`), a call with type arguments (`Type.<T>of()`), and any name imported on demand stay `possible`.
  So does `Type` itself in `Type.of()` as a use of the type, which the same evidence would prove.
- **Impact:** more `exact`; speed (references on common names).

#### PREC-04: Prove types of the same package
- **Depends on:** PREC-03. **Model:** deep. **Size:** M. **Parallel with:** IDX-36.
- **Cites:** plan §2.1, §5.6; ver §7; ADR 0014, ADR 0044. JLS 6.4.1, 7.3, 7.4.
- **Scope, two commits:** **1.** a type declared in the same directory; **2.** a type of a test's package in `src/main` of
  the same module. The second rests on Gradle's layout, not on the language; whether that is evidence was
  referred by the owner to the advisor, 2026-12-24; accepted on its recommendation (ADR 0046).
  **Since PREC-21 it is no evidence:** the second makes an answer likely (ADR 0049), and what is said below of its proofs is as it was.
- **Refused:** a member type of that name that an enclosing type declares, or may inherit from outside the view; a type
  parameter or a local type; a single-type import of the name; a package's type declared twice; another module's directory.
- **Accept:**
  - [x] the differential with each refusal, among them a type in another directory of the package and a class whose supertype is not in the view: the package `d` of
    `tests/fixtures/javac/proofs`, and the views of `tests/definitions/proofs.rs`; the random programs of `just proof-programs` have the construct too
  - [x] no wrong `exact` under `just precision` on the three tiers; the shares before and after (`doc/bench/README.md`, "Since then"), `just bench-complete` beside it
  - [x] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects (the same section); BENCH-05's cases do not exist yet
- **Done, the first commit:** the type is proved when its file is in the use's directory, both files' `package` is the directory's last names, and the view declares the qualified
  name once, wherever. Also refused: a file of another language beside it that may declare the name (`OtherSources::may_declare_beside`), or that cannot be read as names; and a static
  import of the name. The premise, which `denoted` states: the files of one directory are compiled together.
- **It proves supertypes too**, so a class whose supertypes are beside it has a known hierarchy: more methods are proved, and more reference lists `complete`.
- **Done, the second commit:** the main type a test names is proved for the exact pair `X/src/main/java` and `X/src/test/java`, each file in its package's directory, and the
  qualified name declared once in the whole view, by package and name (`Resolver::laid_out`). Its evidence is of its own kind, `standard source layout`, in the envelope and its
  `why`, in hover (`exact by standard source layout`) and in `just precision`, which counts it apart. The premise is one sentence of plan §2.1.
  - Refused, each a view of `tests/definitions/layout.rs`: another module's main, main that names a test's type, `java21` alone, and a second declaration in `java21`, `main22`, `testFixtures`
    or a sample project; a file of another language anywhere that may declare the name, and any file below `X/src`, Java or not, that is unread or cannot be read. One elsewhere refuses
    nothing: medium has 13 of other languages, and would have no proof.
  - `just proof-programs` asks its programs a second time laid out as main and test sources, and holds them to javac.
  - **A definition proved so says `complete` too:** definitions `complete` on small 31.48 % before and 31.50 % after, on large 16.56 % and 16.58 %; medium 0 and 0.
  - **References' `complete` does not move:** a list of uses or implementations asked at a use that the layout alone proves says `target known only by the standard source layout`, and
    no hierarchy is closed by the layout.
  - **It gains on medium and next to nothing elsewhere:** definitions proved 49.0 to 52.1 % on medium (3.1 points by the layout), but 47.51 to 47.54 % on small and 22.62 to 22.65 % on large.
    On large 10,730 of the 11,132 files below `src/test/java` have a class that extends another, 5,247 of them the one test base class, which extends a library's. Such a class may
    inherit a member type of any name, so none of its package's types is proved until libraries are read (PROJ-03, PROJ-08). Small keeps its tests in modules of their own.
- **Done, the third commit, three holes of one shape:** what a name means was taken from the files that the tables hold, and from no other.
  - **A wrong `exact`.** An import's proof is now refused when a Java file that has no summary, unreadable or still to be read, is named `T.java` for the top-level type `T` that the
    import names or reaches into, and when a file of another language is seen to declare that type (`Resolver::imported`). The file's name is enough because javac refuses a public type
    in a file of another name; an import of the file's own package may name a type that is not public, and any such file refuses it. One rule serves single-type and static imports,
    the type before a member's name, and a supertype.
  - **A wrong `complete`.** `class Sub extends Base implements Quiet`, with `Quiet` imported: Java's `p.Quiet` is empty, and a second `p.Quiet` of another source set, in Kotlin, extends
    `Runnable`. A build that has the second lets the JDK call `Base.run`, and the references of `Base.run` said `complete`. The same by a static import of a nested type (both
    `denoted`), and for `class Base implements Quiet` (`Resolver::resolve_type`). Each of the three was compiled and run with the second `Quiet` in Java (javac 21), in Kotlin (2.0.21)
    and in Groovy (3.0.24), and each prints `Base.run`. Scala rests on its rules: no compiler of it was run.
  - **Both, from a parameter's type.** `Base.accept(Date)` in main and `Sub.accept(Date)` among the tests, both with `import java.util.*`: a `q.Date` of the tests, in Kotlin or Groovy, is
    what `Sub` means (JLS 6.4.1), so `Sub.accept` is an overload, and `List.of(new java.util.Date()).forEach(new X())`, `X` below `Sub`, runs `Base.accept` (both compiled and run). The
    references of `Base.accept` said `complete`, and `Sub.accept` was an `exact` implementation. Two methods are now taken to have such a parameter alike only when no file of another
    language is seen to declare the type in the package or in one imported on demand, and every Java file is read (`Resolver::same_outside`); two files of the package's one directory
    are compiled together and ask nothing.
  - **Seen to declare** (`OtherNames::declares`): the name stands where a type may be declared, or the file's own name makes the class, and the file's `package` names the type's package.
    Where the package is not told (Scala, Clojure, a comment or an escape in the clause), the file must hold each word of its name; a file that was read and cannot be told apart
    declares every type. Kotlin's names for a file's class are made as it makes them (`my-utils.kt`: `My_utilsKt`; a script `s1.kts`: `S1`), and `JvmName` with anything but one plain
    string (a constant, a template, an escape) may name any type of the file's package.
  - **None is taken** from a BeanShell script or a page, which no Java file is compiled against, nor from a build script. Gradle compiles `buildSrc/src/main/groovy/my.gradle` (a
    precompiled script plugin) into the build's classes, but refuses a `package` in it, and no import names a type of no package. What a Kotlin one declares is inside its script's class.
  - What the narrower readings were worth on small, before IDX-52: a name in any header, whatever the package, 20.55 % of definitions and 85.29 % of references `complete`, for 31.50 % and
    86.35 %; a declared name and the words of the package 30.94 % and 86.35 %. On IDX-52, which follows the types a file declares, every word behind a quote for a name that `JvmName` gives:
    references `complete` 83.31 %, for 85.64 %; and an aspect's names followed there, `GeneratedSourcesUnknown` on up to three times as many answers of medium. As it is, neither falls (`doc/bench/README.md`, "Since then").
  - The cases: `tests/definitions/unread.rs`, and the unit tests of `OtherNames::declares` and `OtherSources::seen_to_declare`. **Left as premises,** of `exact` alone, since a view with an
    unread file is never `complete`: a file of another language that is unread, or that the listing only counted (PROJ-02). **Of both:** a package with the qualified name of a type; a
    compiler that takes a public type from a file of any name; `JvmName` by a name that another file gives it (`typealias`: IDX-52's `with_aliases` takes every name that a file with
    the two words declares for one, too coarse for a proof); a Java file that imports the class of a precompiled Kotlin script, or the plugin's that Gradle writes beside it, by a name
    that a type of the view has.
- **Left:** implementations do not use a layout proof, so an edge from a test to a main type stays `possible`; other source sets of a module; a directory below no directory of
  its package's names. PROJ-02 checks each layout proof against the build's own source sets and replaces the premise.
- **Impact:** more `exact`; more `complete` references of methods; the envelope: `evidence` and `why` on a hit proved by the layout (additive, protocol 1.6).

#### PREC-05: Prove members behind a receiver whose type is written
- **Depends on:** PREC-04, PREC-11. **Model:** deep. **Size:** M. **Parallel with:** IDX-37.
- **Cites:** plan §2.1, §5.6; ver §7; ADR 0014, ADR 0044. JLS 4.4, 6.3, 6.4, 8.2, 8.4.8, 14.4, 14.30.
- **Scope:** receivers that are a local, a parameter or a field with its type written, `var` with `new T(...)`, and
  `new T(...)` or a cast itself. `JavaSiteSyntax` gains the receiver and the declaration that binds it: the one whose scope holds the
  use, found in the tree that the query parses anyway. A field's type is in its declaration's `signature`, for every file, and is resolved
  where the field is declared. **The summary keeps no type of a local or a parameter**: that would spare no parse, and take 17 to 27 MiB on large.
- **In three landings:** locals and parameters; fields; `new`, a cast and `var` with `new`.
- **`provable` is told the target** (the orchestrator, 2026-12-25): a file is parsed for a use behind a value only where the written type may have it. Asked by the member's
  name alone, a query for references reads up to 2.7 times the text on medium. It reads the type beside the value's name in the file, or what follows `= new` for a `var`.
  **What is lost, in a file parsed for nothing else:** a proof that a use is another's (PREC-07 weighs it). Such a use stays `possible`: `exact` is lost and never `complete`'s truth. Of a field the filter
  asks the tables, not the text, so a use behind one that is inherited or imported statically is proved among the references too.
- **Refused:** a lambda's untyped parameter, a pattern variable, `var` with any other initializer; an array; a type parameter
  (its bound is not the type of a member), also one of the file that declares the field; an enum constant, for which no type is written; a type whose hierarchy leaves the view, even where a method of the name is found in it. A field that
  the type itself declares hides any above (JLS 8.3) and is proved.
- **Each a wrong `exact` if it is missed** (the review of the plan, each run with javac 21):
  - `@Getter(lazy = true)` makes the field an `AtomicReference`, so `x.get()` is that one's. A field is refused whose signature has both words, `Getter` and `lazy`, or a `\` before
    the type: Java reads `@G\u0065tter(l\u0061zy = true)` as the same. It is the one feature of Lombok 1.18.38 that changes the type of a written field or parameter (its handlers' code
    sets a variable's type there and for `val` and `var` alone, and no key of a `lombok.config` does); `val` is refused by name.
  - `new T(…) { … }.m()` may be the body's own `m`, as a direct receiver and behind a `var`. A cast of one, `((T) new T(…) { … }).m()`, is `T`'s.
  - `((A & B) o).m()` and `catch (A | B e)`: the grammar has a `type` field for each bound, so they are counted; the first alone looks like a plain type.
  - `for (var x : new T())` has a `value` as a declarator and a resource have, and `x` is not a `T`: `var` of a declarator or a resource only.
  - `outer.new T()` names a member of what is before `new`; behind `.` and as a `var`'s initializer it is refused.
  - A field's name comes off its signature before the type is read: `Box<T> es` read whole is `Boxes`.
- **What a type does not inherit is passed by, for a method:** a private one, and a package's own seen from another package (JLS 8.2, 8.4.8). A field that is not
  inherited ends the lookup all the same: javac reports it and goes no further.
- Where the receiver's type is known but the member is not proved, its candidates are PREC-13's.
- **Left by PREC-03:** a comment or type arguments close before a qualified name (`/* … */ this.cache`, `Type.<T>of()`) make the text scanner (`scan::before`) miss its
  receiver, so 7 names of 43,919 on small that could be proved stay `possible`, 142 of 264,527 on medium.
- **What Lombok does to a call that this card would prove** (found for PROJ-06, run with 1.18.38): in a type with `@ExtensionMethod`, the types nested in it included, a call `t.say()` goes to the extension's static method **even where the type of `t`
  declares `say()`**, and so does `super.say()`; not with `suppressBaseMethods = false`. No call in such a type is proved by its receiver. To be shown by a case of the differential.
- **`lombok.fieldDefaults.defaultFinal = true`** makes a field with a constant initializer a constant, in files that never name Lombok too, and `f(b ? x : 'a')` then takes `f(char)` where it took `f(int)`. It matters once an overload is chosen by the types of the
  arguments: that proof has to ask `jfl_application::lombok_config` for this key first (IDX-68).
- **`f(T::new)` with one overload for a `Supplier` and one for a `Function`** binds without Lombok and is ambiguous with a constructor that Lombok adds to `T`. A proof by the type of an argument has to ask whether `T` may have more constructors (PROJ-06).
- **The first landing, locals and parameters** (2026-12-26):
  - The variable is the one whose scope holds the use, found walking out in the tree; the type is the one written for it. `types_of` reads the text once for each value's name, and pays for it from the lookup's budget
    (`resolve::tests::should_stop_reading_the_text_when_many_values_have_a_member_of_one_name`).
  - Cases against javac: `tests/fixtures/javac/proofs/b/Receivers.java`, `ReceiverMembers.java`, `Varargs.java`; `ReceiverFields.java` and `ReceiverMade.java` hold what the next two landings are to prove.
  - Random programs (`proof_receivers.rs`): of 868 members behind a dot 405 are proved, 1 without the rule. `just proof-programs fuzz` over 1,138 others: no wrong proof.
  - In the places of PREC-06 (`ReceiverPlaces.java`): proved behind a local of a lambda, a `switch`'s group or rule, or an initializer, in a group after its own too, and behind a lambda's parameter whose type is written. Refused behind one without a type,
    a pattern's variable, in a rule read past its arrow, and where a type of the initializer or the callable has the type's name.
  - Thirty-three planted faults: thirty caught, and three that change no answer, since a second check refuses the same places.
  - Definitions proved: small 56.5 to 59.1 %, medium 63.2 to 68.8 %, lombok 58.1 to 60.2 %; no wrong proof and no wrong `complete`. The 29 new proofs on lombok that javac cannot judge were read, and all are right: each value's type
    is written, is the view's only one of its name and has no parent, and one method of the name takes that number of arguments. `just bench-complete small` finds no place missed.
  - Instructions on small: `references` +0.9 %, the others within 0.2 %. Places asked for the first time: +6.6 % for `definition` and +9.7 % for `hover`, for 27 more files parsed in 1,000 (`doc/bench/README.md`).
  - The differential of references counts the `run` lines of a recording that it holds against an answer: one whose place or constructor is not found fails.
  - Goldens of LSP that change by what is proved: the call on a local in both `position-encoding` transcripts, and two of `Shape#area`'s calls in `references-mode-exact`. Beside each stays a case that is not proved
    (`worktree/src/demo/Chain.java`, `m.area()` in `shape/Use.java`), and an empty list.
- **The second landing, fields** (2026-12-28):
  - `x.m` where no variable of the callable is named `x`, and `this.x.m`: the field is proved as a bare name is, its type read from its declaration's `signature` and proved in the field's file, among the types around the field. After `this` a variable of
    the name is never looked at. A record's component is read as a field is.
  - **A field with `@Getter(lazy = true)` proves nothing behind it**, for its type is then another. (Any `@Getter` in the type refused before PROJ-06's S1.)
  - Cases against javac: `ReceiverFields.java`, and in the view's other shapes `proofs.rs` (a field whose type means another type where it is used, one of another module, a parent outside the view, `val`, `@ExtensionMethod`, and code that does not compile yet: `this.x.m` where only the class around or a static import has an `x`);
    `lombok_members::should_refuse_a_member_behind_a_field_when_lombok_may_change_the_field_s_type`.
  - Random programs (`proof_fields.rs`): fields declared in one package and used in another where `A` and `B` are other types, in classes inside classes, with type variables by the types' names, annotated too. Of 663 names behind a dot 304 are proved, 179 without the
    rule, nearly all of those the `x` of `this.x`. `just proof-programs fuzz` over 1,264 others: no wrong proof, no use missing.
  - **A type variable with an annotation** (`class H<@N T extends B>`) was read by the annotation's name, and `T x` taken for a class `T` (the review). The clause is read past annotations and their strings now, and one that
    cannot be followed counts as declaring the name (`scan::tests::should_find_a_type_parameter_when_annotations_stand_in_the_clause`).
  - Twenty-seven planted faults: twenty-three caught. Three change no answer, since a second check refuses the same places: a constant's type read (its signature has none), a type looked for before the field or after `this`
    (`provable` and `type_before_dot` ask for the field first). One, the filter without its target, only has more files parsed.
  - Definitions proved: small 59.1 to 59.9 %, medium 68.8 to 71.0 %, lombok 60.2 to 63.0 %; no wrong proof and no wrong `complete`. 701 proofs are new on lombok that javac without Lombok does not judge. A script that shares no code with the product
    confirmed 688 of them from the sources (the field's written type, one type of the name, one method that takes that number of arguments; four have a parent that was looked at too), and the other 13 were read; all are right.
  - Instructions on small: `references` +1.0 %, the others within 0.4 %. Asked for the first time, with everything since PREC-11: +8.0 % for `definition` and +8.9 % for `hover` (`doc/bench/README.md`, corrected on 2026-12-28).
  - Golden first: `fixtures/lsp/definition-behind-a-value.jsonl`, whose other four places are the third landing's and what stays unproved. In the gate of M1 three answers prove more: `refs.field.text-block-and-comment`, `refs.method.comments-and-strings` and
    `refs.gate.unproved-use`, which asks at a call behind a field and now names its method.
- **The third landing, `new`, a cast and `var`** (on PREC-14):
  - The type is read from the value itself: `T` of `new T(…).m`, of `((T) o).m`, and of `var x = new T(…)` in a declarator, a loop's header or a resource. It is then proved as one written before a variable is. A value whose text says no one class
    type has no qualifier among the facts, so nothing is looked up for it.
  - `provable` reads the same back from the dot, at most 4,096 bytes of the value, and 512 behind the `=` of a `var`: past a longer one the use stays `possible`. A comment in it may be misread, and then a proof is lost, or a file parsed for nothing.
  - **What is cut of a file (PREC-14) needs nothing new**: the value, its class body and the `var` stand in the member that holds the use, which is kept whole.
  - Cases against javac: `ReceiverMade.java`; in the view's other shapes `proofs.rs` (`@ExtensionMethod`, a parent outside the view, a type that Lombok may add to, one declared twice), and
    `proofs::should_prove_a_use_in_both_directions_when_new_or_a_cast_says_the_type_before_it` for the references. Eight more lines in each class of `proof_receivers.rs`.
  - Golden first: `fixtures/lsp/definition-behind-a-value.jsonl`, three of whose places are proved now.
  - **A reading that is asked for each place of a text has a bound of its own** (the review: `var x=new A<` 20,000 times in a comment took 6.3 s). Looked at for this, in `scan.rs`, `part.rs` and `resolve/`, and held by a count of the bytes read,
    for 27 tokens repeated in the code and in a comment (`scan::tests::should_read_no_more_than_a_window_when_a_token_is_repeated`, `should_read_a_window_for_each_place_when_the_types_of_a_repeated_name_are_asked`):
    - *A window:* `type_made` and `first_type_end` 512 bytes, `type_of_value` 4,096 for the value and as much before it, `Code::supertype_clause` 2,048.
    - *Linear in all, each byte belonging to one place:* `before`, `before_dot`, `bodies`, `identifiers`. *One pass over a file:* `Code::new`, `declared_names`; in `part.rs` `joined` and `apart`, and `stands_alone` looks at the bytes beside a cut.
    - *Asked for the one name of a question:* `scope`, `dotted_ending_at`, `is_case_label`, `is_element_key`, `followed_by_method_ref`.
    - **Five older ones have no bound: IDX-77.**
  - `(new T()).m`, `new T().f.m` and a `var` made from either stay unproved: no name or value there says the type by itself.
  - **Safe and not proved, for a later card** (the review), counted by a rough reading of the text on small, medium and lombok, beside 295, 1,861 and 6,132 members behind a plain `new`: `new p.T()` with a package before the type 0, 7 and 25; `o.new In()` 1, 0 and 0;
    a cast in doubled parentheses 0, 0 and 0; `(new T()).m` 0, 6 and 0. Not worth a rule by themselves.
  - Random programs: of 1,181 names behind a dot in the gate's 519 are proved, 413 without the rule. Of `just proof-programs fuzz` over 2,264 others 100,066 of 142,667 names are proved, none wrongly, and no use is missing. The review asked 192 more, with 27,438 proofs: none wrong.
  - Twenty-two planted faults, all caught: the class body, `outer.new`, the first of two bounds, the `var` of a loop, a type variable, each proof lost, and each bound of the text readings.
  - Definitions proved: small 59.9 to 60.1 %, medium 71.0 to 71.2 %, lombok 68.9 to 69.1 %; common methods' uses 30.4 to 30.7 %, 25.7 to 26.1 % and 24.3 to 25.3 %. No wrong proof and no wrong `complete`.
  - Time (`doc/bench/README.md`): a first `definition` is 70 % and a first `hover` 72 % below the commit before PREC-06. A place that this step proves costs 0.07 ms more than before. **156 of 1,032 such places are parsed in vain**, 0.27 ms each, since `provable` does not ask whether
    the name of the type is proved where it is used (a parent outside the view may have a type of it, or the package is another module's too). To ask it first would spare them, and the same behind a variable; not done here.
- **Accept:**
  - [x] the differential by kind of receiver, with each refusal, a shadowed field and two locals of one name in sibling blocks among them
  - [x] no wrong `exact` under `just precision` on the three tiers; the shares before and after
  - [x] a use of the target that is proved by definition is proved among its references too, behind an inherited field as well
    (`proofs::should_prove_a_use_in_both_directions_when_the_field_before_it_is_inherited`)
  - [x] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** more `exact`; definitions behind a receiver.

#### PREC-14: A name's facts from a parse of its member, not of its file
- **Depends on:** PREC-05's second landing; its third lands after this. **Model:** deep. **Size:** S. **Parallel with:** nothing that changes `scopes.rs`.
- **Cites:** plan §1.7, §2.7, §5.6; ver §7; ADR 0014, ADR 0015, ADR 0031.
- **Why:** of a definition that parses its file, the parse is 80 % of the time (598 of 744 ms for 381 of the 1,000 cold places of small), and each rule that proves more parses more files.
- **Scope:** tree-sitter is given the text without what holds no name asked for (`set_included_ranges`; the offsets stay the file's). What to cut is read from the summary in
  `jfl_application::part`, and the port takes it beside the names; `references` parses once for all the members of a file that hold one.
  1. Start with the whole file, and follow the types whose range holds a name.
  2. Cut each other member of those types, each other type of the file and each import without a name, with its Javadoc.
  3. Never cut an enum's constant or a record's component: commas part them.
  4. **Cut only what ends in `}` or `;` and has white space, `{`, `}`, `;`, a comment or an end of the text on both sides.** The lexer reads on from one range into the next, and nothing else is known not to grow together. A line comment that is still open
     before a member would take what follows, but then the member is in the comment and is none.
  5. When more than half would be left, the whole is parsed: it answers for the file's other names too.
- **The whole file is parsed** where the summary does not tell: a name outside of the types and imports, a method without a class, ranges that overlap or do not nest. A file with a syntax error has no facts today either, and is not parsed for them.
- **Why a part gives the whole's facts.** The grammar has members, types and imports as plain repetitions and no external scanner, so without one of them the parser meets the rest in the same states. **A range may be wrong with no error**:
  the grammar reads the label in `case A + B -> y -> y` past its arrow (IDX-75). The range is then still what this grammar took for one member, by the same tables (the summary's key holds the grammar's version), so whatever it took goes or
  stays as one, and what is kept is read as in the whole, misread or not. A cut that this is not true of leaves a syntax error, and a tree with one gives no facts. So a wrong range ends in a refusal or in the same facts, never in others. This is
  an argument; the differential decides.
- **At most 256 cuts, the largest** (the review): the parser looks through all its ranges at each token, and no budget counts that. 100,000 members with a comment after each took 5.4 s for the whole file's 0.6 s. Of the 2.6 million names of small, medium
  and lombok none needs more than 190 cuts (`Opcodes.java`), and the median is 3.
- **The cache of trees** holds a tree by the text and what was parsed of it. Neither the texts, each counted once, nor the parts come over its 1 MiB. A kept tree of the whole does not answer for a part: were a part ever refused where the whole is not,
  the answer would depend on what was asked before.
- **Reuse considered:** the member's text parsed by itself (the types around it would have to be built a second time, from the summary); a larger cache (a first ask finds nothing in it); trees kept from the indexing (11 to 14 times the text in memory).
- **Accept:**
  - [x] the differential, for good: every name of a file has the facts of the whole from its part, alone and with the others of its name. In the gate over the fixtures, the recorded programs and drawn layouts (`jfl-adapter-java`'s
    `tests/parts.rs`, `definitions/parts.rs`), a misread member first, last, cut and kept among them; over every file of the corpus in `just precision`, small held to 0 and medium by hand; lombok once, for its time.
    No name of 2.5 million on the three tiers has other facts or none. Once more, with other seeds: 60,000 drawn layouts, 849 random programs against javac
  - [x] no pin of `just precision` worse on the three tiers: no share moves
  - [x] planted faults: a constant cut, a header cut, the neighbours not looked at, the syntax error ignored, two parts mixed up in the cache. Of 26, 21 are caught. Five change no answer: the byte before a member and its last one not looked at (what stands
    before a member ends in one of the allowed bytes, and the grammar ends each so), a tree with an error taken (no part has one), no range left (only when no name is asked), and the lines of the ranges (the facts read bytes)
  - [x] the 1,000 cold places of small: -70 % for `definition` and -71 % for `hover` against 71cfc49; `just bench jfl-instructions small`: `references` -44 % and `definition` -39 % against the commit before (`doc/bench/README.md`)
- **Stop:** other facts anywhere, unless one general rule sends such places to the whole; after the first build, parts above 25 % of the whole files' parse time or more than 0.1 % of the places without facts that they have today; in the end, PREC-05's third landing on
  top of this must be below 71cfc49 for `definition` and `hover`.
- **Impact:** the time of a first `definition`, `hover` and `references` in a file; no answer.

#### PREC-15: No proof where javac takes the method that is overridden by its erasure
- **Depends on:** PREC-04. **Model:** deep. **Size:** S. **Parallel with:** any that leaves `resolve.rs` alone.
- **Cites:** plan §2.1; ver §7; ADR 0014; JLS 8.4.2, 8.4.8, 15.12.2.5. **A wrong `exact`, and with it a wrong `complete`.**
- **Why:** `class B<T> { public void f(T v) {} }`, `class S<T> extends B<T> { public void f(Object v) {} }`: javac binds `p.f(1)` on an `S<Integer>` to `B.f`. The answer was `S.f`, `exact` and `complete`, and `S.f`'s references had the call as `exact`. Found by the review of PROJ-06.
- **How:** a summary has the parameter types erased, so `f(T)` and `f(Object)` were the same there, and the method above was left out as overridden. It is overridden, and `S.f` runs. But javac asks which signature is the more specific with the receiver's type arguments in it, and that is `B.f`'s.
- **How far it goes,** by javac 21: it leaves the method above out only where that is an instance method, a class has the one below, and the two have the same parameters on the receiver's type, or the one below has the other's erasure. Two static methods and two interfaces' methods both stay. So it may take the one above for a variable of the class, for a variable of the method with a bound, for type arguments over none, and where a raw type erases one of the two alone.
- **Decided:** the one above is left out only where the two are certain to be the same on every receiver, which is so in two cases; otherwise both stay, neither is proved and both are possible. (A list of the dangerous shapes came first and leaked in four versions.)
  - Both write plain types alone, the same ones: no type argument, no type variable, no inner class.
  - No type around either has type parameters, both write the same, own type parameters and bounds included, and each name in it is the same plain type on both sides. javac changes a member's type only by the parameters of the type that has it, so a raw type on the way changes neither.
- **Not read:** the receiver's type arguments. What is written is read from the method's signature, which the summary has; no source is read again.
- **Left out:** the same parameters in a generic type (PREC-17), type parameters that are renamed, and a local or anonymous class, which no summary has.
- **What was looked at and holds:** `complete` of references and of implementations: the call was among the possible references of `B.f`, and `S.f` does implement `B.f`.
- **Why the random programs had not found it:** they had one generic type, and no method that takes its variable.
- **What it costs:** nothing on small and lombok. On medium definitions proved fall by 0.07 points (71.04 to 70.97 %), references proved by 0.02, common methods proved by 0.26 (25.75 to 25.49 %) and definitions by layout by 0.06. No wrong proof and no false `complete`. The three have no such call that was proved wrong either, so only the fixtures and the random programs show the fault.
- **Reuse considered:** the scan of a signature that finds type parameters and a field's type; no dependency.
- **Accept:**
  - [x] each form against javac's bindings: `tests/fixtures/javac/proofs/b/Erased.java`
  - [x] random programs of such methods (`tests/definitions/erased_generator.rs`), in the gate and outside it
  - [x] each of 33 planted faults is caught but four, which change no answer: two shortcuts before what says the same (no parameters, a primitive), a signature that cannot be read, which the next step refuses too, and a name behind type arguments, which then resolves to nothing
  - [x] the implementations of both methods: `tests/definitions/implementations.rs::should_list_the_override_when_a_method_overrides_another_by_its_erasure`
  - [x] what it costs in proofs on small, medium and lombok
  - [x] the tests over the recorded programs have room again, with this card's programs among them: one grammar for all the indexers of a test, whose queries were compiled for each world and each summary (four fifths of the time), and the comparison of parts in four tests, each world in one of them
    (`tests/definitions/parts.rs::should_ask_each_world_once_when_the_shares_are_taken_together`). The longest of `definitions` is now `proofs::should_match_javac_when_any_name_or_declaration_of_the_project_is_asked`
- **Impact:** fewer wrong `exact` and `complete`; no protocol change, and no source is read again.

#### PREC-16: Prove a method over a generic parent's by the arguments of the `extends` clause
- **Depends on:** PREC-15. **Model:** deep. **Size:** M. **Parallel with:** any that leaves `resolve.rs` alone.
- **Cites:** plan §2.1; ver §7; ADR 0014; JLS 8.4.2, 8.4.8.
- **Why:** `class OrderHandler extends Handler<Order> { void handle(Order o) }` over `handle(T)`: a call on an `OrderHandler` is not proved, before PREC-15 as after it. The erased parameters are `Order` and `Object`, and nothing says that one overrides the other, so both are possible. A handler, a converter, a repository and a comparator are written this way.
- **How:** read the type arguments that the `extends` or `implements` clause writes, put them for the parent's variables along the chain, and compare what comes out with what the child writes. The references and the implementations of both methods ask the same question.
- **What it would add at most,** counted with javac: the uses bound to a method that overrides one of the view with other erased parameters.

  | Corpus | Such uses | Of the uses judged | Of the uses of methods | Methods declared so |
  |:--|--:|--:|--:|--:|
  | small | 11 | 0.01 % | 0.03 % | 88 |
  | medium | 450 | 0.05 % | 0.2 % | 488 |
  | lombok | 38 | 0.02 % | 0.1 % | 28 |

  Few of these methods are called on their own class: 4 of the 88 on small, 113 of the 488 on medium. So this comes late in the lane, by these figures; what it may bring to the implementations of the parents' methods is not counted.
- **Accept:**
  - [ ] each form against javac's bindings, a raw parent, a variable passed on and swapped, a bound, and two levels among them
  - [ ] random programs of `tests/definitions/erased_generator.rs` whose child writes the argument
  - [ ] the shares of `just precision` on small, medium and lombok
- **Impact:** more `exact` and `complete`; no protocol change.

#### PREC-17: Prove a method that overrides one of a generic type with the same parameters
- **Depends on:** PREC-15. **Model:** deep. **Size:** M. **Parallel with:** any that leaves `resolve.rs` alone.
- **Cites:** plan §2.1; ver §7; ADR 0014; JLS 4.8, 8.4.2, 15.12.2.5.
- **Why:** `class Text extends Converter<String> { boolean canWrite(Class<?> type) }` over the same `canWrite` of `Converter<T>`: PREC-15 proves neither, because a raw type may erase one of the two and not the other. On most receivers no raw type is there, and `Text`'s is meant.
- **How:** a proof that no type between the receiver and the two methods is raw, by the `extends` and `implements` clauses and the receiver's own type as written; then the same text with the variables passed on unchanged is the same method. PREC-16 needs the same clauses read.
- **What it would add at most,** counted with javac: the uses bound to a method over one of the view with the same erased parameters, where one of the two is in a generic type and a variable or type arguments are written.

  | Corpus | Such uses | Of the uses judged |
  |:--|--:|--:|
  | small | 3 | 0.00 % |
  | medium | 997 | 0.11 % |
  | lombok | 57 | 0.03 % |

- **Accept:**
  - [ ] each form against javac's bindings, a raw receiver, a raw parent at each level and two interfaces among them
  - [ ] random programs of `tests/definitions/erased_generator.rs`, in the gate and outside it, none wrong
  - [ ] the shares of `just precision` on small, medium and lombok
- **Impact:** more `exact` and `complete`; no protocol change.

#### PREC-18: A likely definition that the call does not fit is withheld where an unread type is above
- **Depends on:** PREC-01. **Model:** deep. **Size:** S. **Parallel with:** any that leaves `resolve.rs` alone.
- **Cites:** plan §2.2, §2.5; ver §7; ADR 0014, ADR 0045; JLS 5.3, 15.12.2.
- **Why:** on large, 7.35 % of the likely definitions (2,786 of 37,922) are of another place than javac's, not 0.09 %. `just precision` gives javac no library, and
  javac then leaves `same("a", "b")` unbound where the one overload it sees does not take it. An answer at an unbound use counts neither right nor wrong, so these were in no figure. With Lucene's and JUnit 4's JARs (PROJ-08's trial, 2026-12-29) 2,751 of them go to a library. All but
  three of those name one test base class that writes overloads of four methods beside the ones it inherits, so **the figure is of large, and of one class in it.**
- **Scope:** a call is offered none of its candidates when none of them can take it: by the number of arguments, a variable-arity method's too, or by an argument that is one literal
  alone and whose parameter's written type takes no such literal, widened or boxed. `null` fits every type but a primitive. One overload that fits is enough, and then all are
  offered as before. **What is not known fits:** any other argument, a parameter of a type variable, a signature or a text that cannot be followed.
- **Only where a type that is not read may have the method:** one above, one that a static import names, or an anonymous class around the call. Where all is read, no other method can be
  meant, and the candidates are help while the call is being written. **An anonymous class counts as not read,** though every type above it may be: no summary holds its own methods, and
  a `check(int)` of its own is what `check(1)` calls. To tell the two apart takes its supertype and its methods from the text; not worth it for a call that does not compile. **Not `new T(…)`:** a constructor is not inherited.
- **Definition and hover alone.** References ask the same resolver and do not ask this: a use left out there is a use lost. Nothing becomes `exact` or `complete`: the answer is empty,
  says that the target is not resolved, and hover says `unresolved`.
- **Weighed and left: withholding every candidate with an unread type above.** It needs no rule about arguments and removes all 2,751, but 12,731 right answers with them: 9.5 points of the
  definitions answered on large, 1.9 on lombok, 1.5 on medium and 1.0 on small. A JAR that is read does the same at the price of 78 (PROJ-11). **Do not try it again without a new reason.**
- **Reuse considered:** `applicable` and `written_parameters`, which the proofs use; `scan`'s reading of literals; nothing new.
- **Measured** with the resolver, each answer against the one before it (`doc/bench/README.md`, "Likely definitions that a call does not fit"):

  | | wrong before | wrong after | right ones lost |
  |:--|--:|--:|--:|
  | large, javac with the JARs | 2,786 (7.35 %) | 1,482 (4.05 %) | 0 |
  | medium | 6 | 2 | 0 |
  | small, javac with 19 of its libraries | 6 | 6 | 0 |
  | lombok | 1 | 1 | 0 |

- **Left:** what is wrong on large now passes variables and calls, whose types this does not know. PROJ-11 removes those.
- **Large misses PREC-01's limit of 4 % by 0.05,** with a judge that has the libraries. The limit was set with one that had none, and it stays as it is: PROJ-11 is what brings large below it.
- **Accept:**
  - [x] golden first: `fixtures/lsp/definition-misfit.jsonl`, `[]` and hover's words beside a call that fits
  - [x] each kind of argument, and what is not known: `crates/jfl-composition/tests/definitions/unfit.rs`, `should_offer_no_method_when_the_call_fits_none_and_an_unread_type_is_above`
  - [x] offered as before where all is read, an import on demand too; withheld in an anonymous class: `unfit.rs`, `should_offer_what_an_import_on_demand_names_when_its_type_is_read`,
    `should_withhold_what_does_not_fit_when_an_anonymous_class_is_around`
  - [x] the literals' table is javac 21's, for all 8 kinds and 38 types (run by hand); the kinds of it: `resolve::fit::tests::should_take_a_literal_when_the_type_may_hold_it`
  - [x] references keep the use: `unfit.rs`, `should_keep_a_use_among_the_references_when_its_definition_is_withheld`
  - [x] no right likely definition lost on the four corpora, and no other figure of small, medium and lombok moved
- **Impact:** LSP capabilities (definition), hover's status line and `jfl/definition`'s candidates, for such a call.

#### PREC-19: `just precision` counts the answers it cannot judge, and gives javac large's libraries
- **Depends on:** PREC-18. **Model:** standard. **Size:** S. **Parallel with:** any.
- **Cites:** ver §7, §10; fnd §7, §8; ADR 0031; `doc/bench-corpus.md`.
- **Why:** where a library is missing, javac leaves a call unbound, and an answer at an unbound use counts neither right nor wrong. So the judge without the libraries saw 35 of the 2,786
  wrong likely definitions on large (PREC-18), and nothing in its report said that it had not seen the others.
- **First, with no download: count what the judge cannot judge.** On every corpus, the likely answers at uses that javac left unbound, as a share of all likely answers, reported and pinned beside
  `likely_wrong`. A judge that knows too little then shows itself, on medium and lombok too, whose libraries are not to be fetched now. **Pinned for small and lombok alone:** CI does not ask medium and large, so a pin there would hold nothing; their
  report says it.
- **Measured 2026-12-29** (`doc/bench/README.md`): 15.4 % of small's likely answers are not judged, 4.4 of medium's, 4.1 of lombok's, and 12.3 of large's with the three JARs. **Two things this says about our figures:**
  - **javac keeps no binding for a name in a static import,** whatever is on its class path: 2,104 of small's 3,345 and 944 of lombok's 1,071. Nineteen libraries took small from 15.4 to 15.2 only. So the test of the share is a project of its own with one library,
    not small with one less;
  - **one method makes up 83 % of large's:** one of its test base, whose argument is a matcher of Hamcrest.
- **Second, still with no download: the oracle binds a static import's name** to the members that the named class has by it. It moves pins, so it is a commit of its own that names each. **With it, a guess of javac's is no binding any more:** it drops an overload whose
  parameter it takes for the same because a type is unknown, and 647 uses on small were judged by the one that was left.
- **Then the libraries:** `just precision large` puts these on javac's class path, with `-proc:none`. They are read as data and never run:

  | File, from Maven Central | Bytes | SHA-256 |
  |:--|--:|:--|
  | `lucene-test-framework-10.5.2.jar` | 11,427,429 | `9f921ef06262b64edaf0f54c61957924614b8fe852260639ab2e61e5607adc8c` |
  | `lucene-core-10.5.2.jar` | 4,749,314 | `39210e1024da5c31d1ad7571d622ebb122a8c4e23ff42e9bc380124973d8c635` |
  | `junit-4.13.2.jar` | 384,581 | `8e495b634469d64fb8acfa3495a065cbacc8a0fff55ce1e31007be4c16dc57d3` |

  **`hamcrest-3.0.jar`** comes with them (SHA-256 `5d66b6a4a680755cb6ed7cb104fa7835ef644667586ff0737adeb977c39ecdbc`, by large's own verification file; its size is written down once it was fetched; 429 on 2026-12-30). Without it most of large's gap stayed as long as jfl had no JARs; with them it withholds that method, and 0.7 % of its likely answers are not judged.
  `randomizedtesting-runner-2.8.2.jar` is to be added once it could be fetched (429 on 2026-12-29). Nothing of it is above the test base; without it javac leaves 264,872 uses unbound, for 566,780 with no JAR.
- **How they get there:** a script like `scripts/lombok-fetch.sh`, with a table of files in place of one: each checked before it is moved into place and again on each call, never
  committed. In CI the same `actions/cache` steps, keyed by the script's hash, so a run downloads only after a version was moved. Maven Central refused three files asked within
  two minutes, so the script waits between files.
- **When CI runs it:** not on every push, and nothing is promised for `bench.yml` yet. It clones large, and javac needs 8 GB of heap: one dispatch finds out whether the runner has the time and the memory. If it has, a choice of the dispatch, for
  definitions alone, before a card of lane PREC or PROJ that changes what is answered lands. The references of large take about an hour more, and no JAR moved them by much: another class's places among the first 50 are 40.9 % for 40.8, and 68.8 % for 66.3 of
  the common methods.
- **What the other corpora lack**, not to be chased now: uses that javac cannot bind, and what the files that hold most of them import.

  | | uses not bound | likely definitions with an unread type above | libraries |
  |:--|--:|--:|:--|
  | small | 43,805 | 986 of 18,442 | AssertJ, JSpecify, API Guardian, Mockito, OpenTest4J |
  | medium | 388,176 | 2,078 of 14,796 | JUnit Jupiter, AssertJ, JSpecify, Mockito, Reactor, Jakarta Servlet |
  | lombok | 80,896 | 2,594 of 16,253 | JUnit Jupiter, Mockito, Spring, Swagger, Jakarta Persistence, Jakarta REST |

  Small with 19 of its libraries (23,500 uses still not bound) shows no wrong one more. Medium and lombok are not checked: at most the third column could be wrong.
  Their versions come from BOMs, one of medium's a snapshot, so a pin has to be found first.
- **Accept:**
  - [ ] the share of likely answers at unbound uses is in the report of every corpus, and pinned for small and lombok; it rises when a library is taken from javac's class path (`just precision small`, by `tools/javac-bindings/library`)
  - [ ] a static import's name is judged, one of several overloads too; the pins that this moves are named in its commit
  - [ ] `just precision large` has the libraries, and its first lines say which; a file that is not the pinned one is refused (the script's self-test)
  - [ ] 35 wrong likely definitions on large again (1,482 before PROJ-11), or what moved them. By hand on 2026-12-30, after PREC-21, with the three JARs: 35 of 35,188, and 31 of 35,646 with the oracle that binds static imports, of another draw
  - [ ] `doc/bench/README.md` says for each corpus which libraries javac had
- **Impact:** none on the product.

#### PREC-20: Nothing is proved from what a file with a syntax error may lack
- **Depends on:** PREC-15. **Model:** deep. **Size:** M. **Parallel with:** none; it goes before what else touches `resolve.rs`.
- **Cites:** plan §2.1, §5.5, §5.6; ver §7.6; ADR 0014. JLS 6.5, 7.3, 7.6, 8, 14; JEP 512.
- **Why:** an error in one file gave wrong proofs in others. **1.** The parser's recovery loses members or moves them into another type, and a lookup took what was lost for not declared: the `m` of the class above was `exact`. `complete` was withheld.
  **2.** The grammar takes more than Java, so a brace in the wrong place was often no error at all, and the wrong `exact` came with `complete: true`.
- **The first: one question, where every lookup passes** (`Resolver::may_add`). A type whose file has a syntax error is as open as one that the view does not have. A proof is held to it at both ends, in one place, whatever rule led there (`Resolver::prove`): nothing is proved in such a file, and of what it
  declares only the type at its top that is named as the file. An override in or of such a file is `possible`, and a type that it may have lost counts as one of a file still to be read (`Answer::other_sources`).
- **What the cached JARs say of the types above a use** (PROJ-11) is not known by way of such a file: a method that it seems to have hides none of a library's.
- **The second: where Java has each construct, as an allowlist** (`jfl-adapter-java`'s `strict.rs`), asked in the walk that reads a file. What stands elsewhere marks the file as one with a syntax error; it publishes no diagnostic.
  Of the tokens, those the grammar takes more widely and that could so swallow a declaration are held to Java's too: a character literal, a string over a line's end, a string template, and a body in an annotation's arguments. Comments, text blocks and names are read as Java does.
- **A compact source file** (JEP 512: methods in no class, no package, a `main`) is no error, and marks nothing. A brace in the wrong place makes one of a file without a package that has a `main`, and may have moved a method to the type around its own, or a type into a method. **So of such a file it is known which methods
  it declares, by name and parameter count, and not which type has which** (`Snapshot::may_lack`, asked by every place that would take a member's or a type's place for an answer). Nothing is proved in it. Implementations of a method list each of its name and parameter count there, whatever type it is in, as `possible`; they are not `complete`
  when the method asked about is one of those, or when a type stands in a body of such a file, where the summary has nothing of it but that it is there (`FileSummary::types_in_bodies`; `MembersUnplaced`, additive). No request reads such a file to find that out. References are looked for by name, so they lose none.
- **Stored summaries are made again,** once: they may lack the mark.
- **Known limits,** each read as Java though javac 21's parser refuses it: a `;` between imports, which every javac before 21 takes and which loses nothing; `throws int`, where a type of the language's own stands for an exception; `_` as a name; and the harmless texts of PREC-24. The parts of a broken file that are whole are PROJ-12.
- **Reuse considered:** the parser's own errors, which are not there for the second; javac's parser needs a JVM (ADR 0015).
- **Accept:**
  - [x] a case for each kind of break, each wrong before: `tests/definitions/broken.rs`; each rule of the allowlist, both ways: `strict::tests`
  - [x] random breaks of one file, javac's parser the judge: no `exact` that the whole file does not have, and no `complete`: `tests/fixtures/javac/broken.tsv` in the gate, `just broken-programs` for others
  - [x] one brace or two moved in a file with nested types that is a compact source file then: no `exact` that the whole file does not have, and nothing of its answer lost from one that is `complete`: `tests/fixtures/javac/compact.tsv` in the gate, `just broken-programs` for others
  - [x] files that are valid and that `jfl` takes for broken, on small, medium, lombok and large: none of 52,258
  - [x] no figure of `just precision` moves on small, medium and lombok; `just bench jfl-instructions` before and after (`doc/bench/README.md`)
- **Impact:** fewer proofs while a file has a syntax error; `MembersUnplaced` in `incomplete_because` (additive); every file is read once more after the update.

#### PREC-21: No `exact` rests on the standard source layout alone
- **Depends on:** PREC-20. **Model:** deep. **Size:** M. **Parallel with:** none; it goes before what else touches `resolve.rs`.
- **Cites:** plan §2.1, §2.2; ver §7; ADR 0014, ADR 0045, ADR 0049.
- **Decided by the owner, 2026-12-29:** "If certain can be wrong we shouldn't give wrong answers", and of the layout: "Yes, make them likely until Gradle confirms".
- **What changes:** what ADR 0046 proved is likely. A definition sends it and says `possible`, `the build has not confirmed it (standard source layout)`; hover says `likely, not proved` and describes the declaration;
  references list it so, before what only shares the name. Asked at such a use, a list is of the likely target: nothing in it is `exact` and it is not `complete`. A definition by the layout was `complete` before, and is not now.
- **What stays:** the rule and its cases (`Resolver::laid_out`), for PROJ-02 to confirm. The resolver says `Evidence::Build(Premise::StandardLayout)`, and `Snapshot::unconfirmed` alone decides what that is worth, for a definition, a list's uses and a hierarchy alike: another premise is one
  more value of `Premise`, and the model turns one into a proof there. Where the resolver binds a hit given the premise alone, its reason names the premise.
- **A list over LSP** sends these uses after the `exact` ones and before every other `possible` one, however near. The default limit neither cuts nor counts them. A `referencesLimit` that the client names does, for it is documented as the most `possible` locations sent; `referencesMode: exact` leaves them out.
- **Protocol 1.10:** the reason `build_unconfirmed`. An older proxy gets `name_and_arity` with the same words, which it takes for likely too. `evidence` and `why` of an `exact` hit can still be read, and this build sends neither.
- **`complete` falls, by the owner's decision above** (`definitions_complete`, in points): small 0.05, lombok 1.49 against the run before, medium none (no answer is `complete` there), large not measured before. It comes by a decision of its own, so the checkpoint lists it apart from the falls that prevent a wrong `complete`.
- **While versions differ** an older proxy may cut these uses, and an older daemon's are still `exact` (`version.rs`, 1.10).
- **What it costs is in `doc/bench/README.md`.** That these answers agree with javac there says nothing of the layout: that javac is given every file of the view at once and no library, so it takes the same for granted.
- **Reuse considered:** ADR 0045's likely definition and `Outcome::Unproved`; nothing new.
- **Accept:**
  - [x] goldens first: a definition and a list at such a use, the version, and an older proxy's reading (`tests/compat.rs`)
  - [x] definition, references, implementations, hover and `complete`, each a test that fails before (`tests/definitions/layout.rs`); the random programs still hold what the layout says to javac
  - [x] `just precision` on the four sizes: only the figures that the layout had move, no wrong proof and no wrong `complete`; the pins that move are named with old and new value in the commit
- **Impact:** fewer `exact`, the same places; `--json` schema (additive: a reason; `evidence` is no longer sent); hover's status line; the plugin's skill.

#### PREC-22: Nothing is proved where a tool other than Lombok changes written classes
- **Depends on:** PREC-21. **Model:** deep. **Size:** S. **Parallel with:** none that touches `resolve.rs`. Right after PREC-21: it is a wrong `exact`.
- **Cites:** plan §2.1, §5.6, §5.7; ver §7; ADR 0014, ADR 0049.
- **Why:** every proof, and every `complete` list of a member, takes for granted that a written class has the members and the supertypes that its file shows, Lombok's apart. An annotation processor cannot change that by the API it has. A javac plugin can (Manifold adds
  members to classes, the JDK's too), and so can AspectJ's `@DeclareParents` written in a Java file, which gives a class a supertype. A member of the added supertype or extension may then be what a name means: a wrong `exact`, and a wrong `complete`, with nothing said.
- **Without the model, two kinds of signs** (decided at intake, 2026-12-29):
  - **A plugin of javac may change any class, so nothing is proved in the view:** `-Xplugin:` in a build file (Gradle's scripts, build logic in Kotlin or Groovy, `pom.xml`) with a name that is not
    on the allowlist, or with none that can be read; the file `META-INF/services/com.sun.source.util.Plugin`; an import from Manifold. The allowlist has Error Prone alone: it is a plugin too, and only reports.
  - **AspectJ changes what it compiles, so nothing is proved by the classes of that project:** one whose build file, or one above it, turns AspectJ's compiler on, or that has `.aj` files itself, **and** only where a file of the
    view, in whatever project, adds to a class: `declare parents`, a member declared into another type, `@DeclareParents`, `@DeclareMixin`. An `.aj` file that cannot be read for certain counts as one that does.
    A library of AspectJ's (`aspectjweaver`) is no sign, nor is `@Aspect` with advice alone.
    An aspect in AspectJ's own syntax in a `.java` file is a syntax error to Java's parser, so there any such file counts as one that adds, as does one that is not read (another encoding, too large, not yet). While a file is being typed, that project then has leads for proofs.
- **`.aj` files went in** beside the card's first scope: they do the same as `@DeclareParents`, and took `complete` alone.
- **What a class is called stays proved** (`import a.A` from another project): neither tool renames or moves a class.
- **No compiler confirmed it.** AspectJ's is not on the machine that ran this and none was fetched, by the coordinator's decision: the rule only refuses, so its documentation is enough. The cases of
  `tests/definitions/class_tools.rs` hold the answers to that documentation, and not to a compiler as Lombok's do.
- **The signs are a list, and so incomplete.** A plugin that a convention plugin outside the view turns on, a processor that reaches into javac as Lombok does and is not known, and a tool that rewrites class files after javac and is compiled against show none of them; nor does a plugin that Java code in
  `buildSrc`, a version catalog, `gradle.properties` or a machine's settings names. Plan §2.1 says so.
- **With the model (PROJ-02, PROJ-08): an allowlist.** What is on the processor path and among the compiler's arguments is known to leave written classes alone, or nothing is proved in that source set. The signs then only add to it.
- **An answer says why** it is not proved, in a reason of its own, so that a user of such a repository is not left to guess.
- **Measured, 2026-12-29:** medium alone shows a sign. One of its projects turns AspectJ's compiler on and holds 13 `.aj` files, three of which `declare parents`; it is the only one refused. What that costs:
  `definitions_proved` 64.74 to 64.53, `references_proved` 59.18 to 59.07, `common_methods_proved` as before; no wrong proof before or after. Small and lombok: every figure as before. Large shows no sign by its files and was not run.
- **What the listing has more:** `pom.xml` and `com.sun.source.util.Plugin`, read as text for their signs alone. They name nothing, take `complete` from no answer and are no source; a symbol search does not count them. One that is not UTF-8 is read for its ASCII words all the same.
- **Reuse considered:** `processors.rs` for how annotations are told by import; `OtherSources`, which already keeps an AspectJ file (`.aj`) from every proof's `complete`; the listing, for build files and services.
- **Accept:**
  - [x] a case for each sign that is a wrong `exact` and a wrong `complete` today, AspectJ's judged by its compiler if it can be had as Lombok's JAR is, else by its documentation and said so (by its documentation)
  - [ ] a view without a sign answers as before, on the four sizes of `just precision` (small and lombok do; large is open)
  - [x] a sign that comes or goes with an edit moves the answers of the next generation (test)
  - [x] `just bench-complete medium-without-aspectj` holds its pins: not run when the card landed, and red on `main` (`doc/bench/README.md`, "PREC-22")
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** fewer `exact` and `complete` in repositories with such a tool, none elsewhere.

#### PREC-26: An import is likely where a cached JAR or a `resources` directory speaks against it, and `Enum`'s and `Record`'s members
- **Depends on:** PREC-21, PROJ-11. **Model:** deep. **Size:** M. **Parallel with:** none that touches `resolve.rs`. After PREC-22 and before PREC-23.
- **Cites:** plan §2.1, §5.7, §5.8, §11; ver §7; ADR 0014, ADR 0047, ADR 0049.
- **Decided by the owner, 2026-12-29** (ADR 0049, "Yes, use the middle way"): an import of a full name that the view declares once stays `exact` inside one build without a model, except in the two cases below. The files of one directory and `Object`'s members stay `exact`.
- **Why:** the build may compile the importing file against another class of that name, and then the `exact` is wrong. In these two cases something in reach says so.
- **What becomes likely,** each a value of `Premise`, so that the model confirms it at one place:
  - **a cached JAR has a class of the full name.** The build may take that one: a published version of the repository's own library, or a copy of a class made to replace a library's;
  - **the declaring file lies below a `resources` directory.** It is mostly data for a test and no part of what is compiled;
  - **what rests on the lists of `Enum`'s and `Record`'s members** (`resolve.rs`), as the JDK's table does (PROJ-07): a later JDK may add one.
- **One function for every lookup by a qualified name:** imports, static ones and those on demand, full names, supertypes. It is asked here first, and PREC-23 adds its question to it. A case for each way in.
- **The JARs only take away.** The reader is PROJ-11's; no `exact`, no `complete` and no candidate comes from a JAR. A request looks once in a table in memory and reads no file.
- **What the reader lacks for it:** it keeps the packages of each JAR, and names of the types above the view's. Here it has to say which of the names that the view declares a JAR has. The JAR's directory lists its classes, so none is opened for this, and only names of packages that the view declares are kept. Under PROJ-11's caps.
- **Until the first look at the caches has ended, an import is likely**, for nobody has asked yet; with no cache that is at once. The look follows the settling of the view: 0.11 to 0.17 s for the directories of 1,237 JARs with files in memory (PROJ-11), not measured on a cold disk.
  A later look leaves the table before it in force until it ends. `status` says whether the first has ended. **At intake:** how many answers this touches after a start, and whether they are better `exact` in that time; the coordinator decides on the figure.
- **What it does not see,** each in plan §2.1: a library that this machine never downloaded, so a fresh clone and a cloud session have the exception with no check; a JAR that is unread or over the caps, which counts as having no class (one empty JAR would otherwise make every import likely) and is counted in `status`;
  a JAR outside the two caches. A table read before a build fetched a new version stays until the next look.
- **The answer then depends on the machine:** the same commit is `exact` on one and likely on another. The reason names the premise, so it can be told.
- **To measure first:** what each of the three costs on the four sizes, apart from one another, before any pin moves. **Above 0.3 points of `definitions_proved` or `references_proved` on one size: stop, and tell the coordinator.**
  Two things may make it dear: a repository whose own published JARs are in the cache, for a tool or an older version of itself, has nearly all its types in one; and enums are common. The corpora have no cache of their own, so each size is measured with two
  made for it and both are reported: one with third-party JARs alone, and one that also has the repository's own published JARs of an older version.
- **Left by the review of PREC-22, its texts:** `ClassesMayBeChanged` is said too while a build file is only not read yet, or cannot be read, and the reason should tell those apart; `implementation_message` says it at every list of such a view, against its own doc; the
  plugin's `SKILL.md` explains `the build has not confirmed it` by the source layout alone. This card adds premises to the same texts.
- **Reuse considered:** PROJ-11's `LibraryFiles`, `LibraryIndexer` and table; PREC-21's `Premise` and `Snapshot::unconfirmed`.
- **Accept:**
  - [ ] a case that fails today for each refusal, a wrong `exact` and a wrong `complete`: a cached JAR with the name, a declaring file below `resources`, a name that `Enum` or `Record` may have; and one for each way in
  - [ ] with no cache, and with a cache that lacks the name, an import answers as before (test); no answer is `exact` or `complete` because of a JAR (test)
  - [ ] before the first look ends, and when a later look finds the name or no longer does, the answers follow (test)
  - [ ] a request opens no JAR (test)
  - [ ] `just precision` on the four sizes before and after, each cost apart; no wrong proof, no wrong `complete`
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** fewer `exact`, the same places; `--json` schema (additive: values of a reason's text; `status`).

#### PREC-23: An import into another build of the same worktree is refused
- **Depends on:** PREC-21. **Model:** deep. **Size:** S. **Parallel with:** none that touches `resolve.rs`. After PREC-26.
- **Cites:** plan §2.1, §4.1; ver §7; ADR 0014, ADR 0049.
- **Why:** one worktree often holds several Gradle builds: samples, included builds, `buildSrc`, builds for tests of a plugin. A sample that imports the library's type is usually compiled against a published version of it, and not against the file beside it. The import is
  proved to be the view's type all the same: a wrong `exact`, mostly the same class at another version.
- **Scope:** a proof by an import is refused where the nearest `settings.gradle` or `settings.gradle.kts` at or above the two files is not the same one. The type is then likely, for the build may include the other (`includeBuild`): a premise about the build, so one more value of `Premise`.
- **At intake:** `buildSrc` without a settings file of its own, which is a build by itself; a settings file that is only a fixture below `src/test/resources`, which must not cut its directory off if no Java source is compiled there; whether an import on demand, a full name and a supertype go
  through the same place (`Resolver::denoted`), since the refusal has to hold for each; and that `complete` of a list asked at the declaration does not depend on it.
- **To measure:** how many proofs of the four sizes cross such a border, and which kind of build they are in.
- **Reuse considered:** the rule that tells build logic from sources (`source_tree`), which looks for settings files already; ADR 0049's `Premise`.
- **Accept:**
  - [ ] a view of each kind above, with and without the border; each that is `exact` today and may be wrong is likely after
  - [ ] a settings file that comes or goes moves the answers of the next generation (test)
  - [ ] `just precision` on the four sizes before and after; what moves is crossings alone
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** fewer `exact` across the builds of one worktree.

#### PREC-24: The mark of a broken file is javac's parser's, also where it costs nothing
- **Depends on:** PREC-20. **Model:** standard. **Size:** S. **Parallel with:** any.
- **Cites:** plan §2.1; ver §7.6. JLS 3.10, 4.3, 8.1, 8.6, 9.7, 14.4, 15.11.
- **Why:** javac's parser refuses these and `jfl` does not mark them. None was found to swallow or move a declaration, so no answer is wrong by them; a reader who is told that no file has a syntax error is told too much.
- **Scope:** `class record` and the other names that a type may not have; `var` where it may not be, and two variables in one `var`; `super.super.f()`; `throws int`; `int... a[]`; `case 1, default`; `@Target(ElementType.since = "6.0")`; `transitive` twice in a module; numbers
  that Java has not (`0o17`, a hexadecimal fraction without an exponent). The other way round: a file that ends in Ctrl-Z (JLS 3.5) is valid, and the parser reports it.
- **Reuse considered:** `strict.rs` and its tables of texts; `just broken-programs`.
- **Accept:**
  - [ ] each text both ways in `strict::tests`; none of the corpora's files that javac reads is marked
  - [ ] `just bench jfl-instructions small` before and after
- **Impact:** `complete` is withheld from a view with such a file.

#### PREC-25: `status` names the files with a syntax error
- **Depends on:** PREC-20. **Model:** standard. **Size:** S. **Parallel with:** any that does not change the protocol.
- **Cites:** plan §2.1, §3; ADR 0014.
- **Why:** an answer says that a file of the view has a syntax error, and one such file takes `complete` from every answer. For what the parser reports the file has a diagnostic; for what only `strict.rs` finds, nothing says which file it is.
- **Scope:** the paths of a view's files with a syntax error in `status`, the first few and the count, those without a diagnostic said to be so. Where in the file, if the walk can say it at no cost.
- **Reuse considered:** the count is in `Snapshot::syntax_error_files`; `status` lists the view's states already.
- **Accept:**
  - [ ] golden first: `status` of a view with one file of each kind, and with more than are listed
  - [ ] the paths leave when the file is mended
- **Impact:** `status` (additive).

#### PREC-27: A static import's name with more than five overloads leads somewhere
- **Depends on:** PREC-19. **Model:** standard. **Size:** S. **Parallel with:** any that does not touch `likely_definition`.
- **Cites:** plan §2.1, §2.3; ver §7; ADR 0014, ADR 0045. JLS 7.5.3.
- **Why:** on small, `jfl lsp` answers nothing at 460 of the 1,131 names in static imports of several members (`importing_several_answered` 59.33 %; PREC-19). **The resolver finds the members each time:** the envelope has them all as `overload_not_proved`.
  The 460 are those with six or more, and `MAX_LIKELY` sends five at most. The longest list has 93.
- **The bound is for another case.** Of a call's overloads one is meant, and a long list says too little. An import of the name means **every** accessible static member of that name (7.5.3), so none of them is a wrong place, and all are of one class, or of those above it.
- **At intake, by what an agent does with it:** the first of them in the declaring file, five of them, or all. One place already names the file and the class; 93 fill the answer. And whether such a name is only likely: where the class and those above it are
  in the view and read, all that it may name is known. `exact` would be a change of what the envelope claims, so it needs its own cases, and is not needed for this card.
- **Kept:** at a call the bound stays as it is. What the envelope, `--json` and hover say does not change if places are only cut for LSP.
- **Reuse considered:** `Envelope::likely_definition` and its twin in the protocol, which have to agree; PREC-19's rows `imports` of the oracle.
- **Accept:**
  - [ ] a static import's name of two, five, six and many overloads leads to one that it names; a call of the same overloads answers as before (tests; the LSP transcript first)
  - [ ] `importing_several_answered` on small and lombok before and after, no likely answer there of another place; the pin moves up
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** more likely definitions over LSP, at imports alone.

#### PREC-13: A value's type is known and its member is not: the type's own are likely
- **Depends on:** PREC-05, PREC-01. **Model:** deep. **Size:** S. **Parallel with:** IDX-37.
- **Cites:** plan §2.2, §2.5; ver §7; ADR 0014, ADR 0045.
- **Why:** behind a value whose type is proved, a definition names no place at all today when the member is not: Lombok or a parent outside the view may add
  one, or two overloads take the arguments' number.
- **Scope:** the members of that type by the name, those that take the number of arguments first, are `possible` in place of every member of the view by the name, and likely
  over LSP by PREC-01's rule. The resolver's `prove` answers "proved" or "of this type, not proved". Nothing becomes `exact`, and `complete` stays as it is.
- **Reuse considered:** `Outcome::Overloads` and `Unproved`, the likely definition of PREC-01; nothing new.
- **Accept:**
  - [ ] golden first: `other.tip(1)` of `fixtures/lsp/definition-likely.jsonl`, `[]` today, and hover's words
  - [ ] wrong ones among the likely at most 4 % on small, medium and lombok, as PREC-01 has it; the shares answered before and after
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** LSP capabilities (definition); hover's status line; `jfl/definition`'s candidates behind a value.

#### PREC-06: Prove inside lambdas, `switch` and initializers
- **Depends on:** PREC-05. **Model:** deep. **Size:** S. **Parallel with:** any of the memory lane.
- **Cites:** plan §5.6; ver §7; ADR 0014, ADR 0044. JLS 6.3, 8.6, 8.7, 14.11.1, 15.27.2.
- **Scope:** the places `scopes::KINDS` refuses today, for the constructs already proved: a lambda's body, a `switch`'s rules
  and groups, field and static initializers. Anonymous and local classes stay refused.
- **Refused:** a `case` label's name, which is a constant of the selector's enum (14.11.1) and not what the scope says; a
  lambda's parameter of the name; a pattern's variable; every name in a `switch` rule whose label the grammar read past its arrow (IDX-75); an enum constant's arguments; `$value` and `actualValue` in a field's
  initializer, which Lombok's lazy getter puts among its own locals of those names. javac refuses most uses of the second, but not one where a constant makes the place unreachable (`false ? actualValue : 1`).
- **Done before PREC-05** (it needs nothing of it).
- **Accept:**
  - [x] the differential for each place and refusal: `Lambdas.java`, `Switches.java`, `Labels.java`, `Initializers.java` and `Places.java` in `fixtures/javac/proofs/b`, `lombok_members.rs`, and the random programs, with
    composed labels and guards before lambdas (once 1,489 more: 10,773 names proved, none wrong). No wrong `exact` and no false `complete` under `just precision`; definitions proved: small 53.2 to 56.5 %,
    medium 59.9 to 63.2 %, lombok 53.6 to 58.1 %. The other shares, each place's own and the cost are in `doc/bench/README.md`. 21 planted
    faults are caught, two of them only after a test was added
  - [x] `just bench jfl-instructions small`: `references` -0.9 %, the others as before. The real corpora are the three of `just precision`
- **Impact:** more `exact`.

#### PREC-07: Uses proved to be another declaration's come last
- **Depends on:** PREC-03; best after PREC-06. **Model:** deep. **Size:** S. **Parallel with:** any of the memory lane.
- **Cites:** plan §2.2, §2.5; ADR 0014, ADR 0040, ADR 0044.
- **Scope:** `possible` in this order: what may be the target, nearest first; then what the resolver proves to be another
  declaration's, which it says today and does not use for the order. An override and an overload of the target count with the first.
  The qualifier's own text (another type's name before the dot) decides between equals only if measured to help: alone it moved little.
- Nothing is left out: the counts, the list without a limit and `complete` stay as they are. Whether LSP leaves such uses out
  is the owner's question, not decided.
- **Accept:**
  - [ ] a transcript whose limit cuts the proved strangers first; with `referencesLimit` 0 the same locations as before
  - [ ] uses of another class among the first 50, before and after, on the three tiers
  - [ ] the order is one for one generation when the allowance is not reached, and said in plan §2.5 when it is
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** LSP capabilities (the order of references).

#### PREC-08: Implementations that extend another type of the name come last; the lane's last measurement
- **Depends on:** PREC-04, PREC-07. **Model:** deep. **Size:** S. **Parallel with:** any of the memory lane.
- **Cites:** plan §2.2; ADR 0014, ADR 0044; LSP-08's card.
- **Scope:** a class whose header is proved to name another type is said to, and goes last with everything that is in
  the closure only through it. Same-package headers are proved by PREC-04. LSP-08's limit then cuts those first.
- **The lane's end:** `just precision` on the three tiers beside this lane's table, and SEM-03's list sizes (`exact` is never
  cut), to the owner with DEC-06's criteria. Then lane PROJ starts (ADR 0047).
- **Accept:**
  - [ ] a golden with two interfaces of one name and the classes of both, a class reached by both ways among them
  - [ ] the shares and the list sizes in `doc/bench/README.md`, before the lane and after
  - [ ] the completeness oracle passes for implementations; the list is the same set as before
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** LSP capabilities (the order of implementations).

#### PREC-09: Overrides and overloads told apart in references
- **Depends on:** PREC-06, PREC-07; IDX-15, since it comes after the CLI (ADR 0047): it orders and explains, and proves no use more. **Model:** deep. **Size:** M. **Parallel with:** any.
- **Cites:** plan §2.2; ver §7; ADR 0014, ADR 0044; SEM-03's and DEC-06's cards. JLS 8.4.2, 8.4.8.1, 15.12.2.
- **Scope:** a call proved to bind to an override, or to the method the target overrides, stays `possible`, says which, and
  follows the target's own; a call proved to have another overload's number of arguments goes with PREC-07's last. A varargs overload
  takes any number from its fixed ones less one; overloads of one number are never told apart here (boxing and subtyping
  need the arguments' types).
- **Accept:**
  - [ ] the differential for overrides through a class and an interface, a varargs overload and two of one number
  - [ ] uses of another class among the first 50, before and after, on the three tiers
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** references' reasons and order; perhaps a protocol minor.

#### PREC-10: A build script's file, or one with an escape, no longer speaks for every type
- **Depends on:** PREC-04. **Model:** deep. **Size:** S. **Parallel with:** PREC-11.
- **Cites:** plan §2.1; ver §7; ADR 0014.
- **Why:** a file of another language whose names cannot be read is taken to declare every type, and an import of such a type is not proved. On fineract one Groovy file under `buildSrc`, with `\\p{Lu}` in a
  string, ends the proof of every import: 23.3 points of all definitions. Nothing showed it for weeks.
- **Scope:**
  1. `OtherSources::seen_to_declare` asks only the files that can see the file that imports, as `complete` does already (`seeing`). What it said is kept apart for a path in build logic. Where two files are
     compared, a file that either sees counts.
  2. A backslash before a letter or a `_` hides no name, in Groovy and BeanShell, where it was tried.
  3. `just precision` gives the share proved of the names in imports by itself (`imports_proved`), pinned.
  4. **Found by the first three:** with the import proved, `A.B.C` of a class `A` that Lombok adds to was answered with `B` for `C` and for `D`: 16 of 22 new likely answers of another place on lombok. The
     rest of the name is now followed as a candidate, so the likely answer is the type asked for or none.
- **The premise of the first** is Gradle's: what `buildSrc` makes is on the class path of the build's scripts, not of its projects. It is the one that `seeing` rests on, and nothing is widened. **Only a
  `buildSrc` falls under it**, the root's or that of a directory with a settings file. The sources of an included build, a `build-logic` directory's among them, are seen by every file, as before: such a build may
  give a library to the projects. A build in which `buildSrc` and a project compile one directory breaks the premise, for `complete` as well.
- **The rule of the second:** a backslash can hide a name only where a literal drops it or reads a character from what follows. That is `\u`, an octal digit, a line's end, and a character that stands
  for itself, of which only punctuation does. Before any other letter a quoted string is refused by the compiler, and a slashy and a dollar-slashy string keep the backslash, so the
  text is never the name without it. One exception, harmless (the review): after a placeholder Groovy 3.0.24 drops the text from there to the backslash, so `"${1}fo\poo"` is `1poo`, and `poo` is a name that the reader finds. Tried with each printable character in each kind of literal: Groovy 3.0.24 and BeanShell 2.0b6, both of the installed Gradle 8.14.3. **Every other language stays as it was**:
  Scala, Clojure, JSP, Groovy's server pages, Xtend, JTE and AspectJ.
- **To check when downloads are allowed, with a verified release:** Groovy 2.5, 4 and 5, which were not tried with one, though the rule is applied to every Groovy file; then Scala, Clojure and JSP, which would gain by it.
- **Still hidden, though harmless:** a digit in a slashy string (`/(a)\1/`), as the reader does not know which kind of string it is in, and a backslash before a letter beyond ASCII.
- **Reuse considered:** `seeing` and `in_build_logic` as they are; a lexer of Groovy's strings, which would free the digit too and is not needed for this file.
- **Accept:**
  - [x] a use in build logic still counts a file there, one in the sources does not: `tests/definitions/unread.rs::should_ask_a_file_of_another_language_for_an_import_only_when_the_importing_file_sees_it`,
    with a Groovy class of a Java type's name in the sources, in `buildSrc` and in an included build, asked in both orders of one view; two overriding methods likewise, in
    `::should_not_take_two_methods_for_one_when_a_type_of_the_package_may_shadow_their_parameter_s`
  - [x] each escape added stands for no character of a name: `other_names::tests::should_name_nothing_and_every_target_when_a_name_may_be_hidden`. Beside it, 40,000 random Groovy files of strings and
    backslashes, once, of which 3.0.24 compiles 16,629: in none that is read was a class that the compiler made or a method that the run called missed
  - [x] each of these tests failed before its part; twelve planted faults are caught, three of them only after a test was added: what was said for `buildSrc` kept for all, one of
    two compared files asked alone, and a name behind a type that may hold others taken for proved
  - [x] no wrong `exact` and no false `complete` under `just precision` on small, medium and lombok; the shares before and after in `doc/bench/README.md`. Of the new proofs on lombok the 23 that only the reading with
    Lombok judges and 30 of the 45 at uses that javac cannot bind were read in the source, and are right: by the number of arguments, or an import of the one type of its name
  - [x] a likely answer is never the type before the one asked for: `tests/definitions/unread.rs::should_offer_only_the_type_asked_for_when_one_before_it_in_a_name_may_hold_others`
  - [x] `just bench jfl-instructions small`, before and with it: `hover` +0.22 %, `references` +0.07 %, `definition` and `symbols` +0.02 %, the others less
- **Left:** where a class has one written constructor for the arguments' number and Lombok or a record adds another, a proved import makes the likely answer that constructor, where it was the class, which is right: 6 uses on
  lombok (PREC-12).
- **Impact:** more `exact`, and more of what rests on it. The names of files of other languages are read again once (`NAMES_VERSION`). `just precision` has a new pinned figure.

#### PREC-12: The class beside its constructor where another may have been added
- **Depends on:** PREC-10. **Model:** standard. **Size:** XS. **Parallel with:** PREC-11.
- **Cites:** plan §2.1; ADR 0014, ADR 0045.
- **Why:** a constructor that Lombok or a record adds is in no file, and its place is its class. Where a written one takes as many arguments, the likely definition was that one alone, and wrong when the added one is called.
- **Scope:** the class and the written constructors that the number of arguments leaves are both offered, `possible` as before; the class alone where they are more than a likely definition holds. Nothing more is proved. A record adds
  its canonical constructor only where it writes none, and only for as many arguments as it has components.
- **Acceptance:**
  - [x] a class with an added constructor, a record, too many written ones, and a class to which nothing is added, by a proved and by a likely import:
    `tests/definitions/lombok_members.rs::should_offer_the_class_beside_its_constructor_when_another_may_have_been_added`
  - [x] `just precision lombok`: likely answers of another place 10 to 1 of 37,232, uses of a constructor answered right 96.8 to 97.8 %, of all definitions 72.45 to 72.48 %; every proof and `complete` as before; small did not move
- **Impact:** a likely definition of such a creation has two places where it had one. No proof changes.

#### PREC-11: Prove the type before a dot, `this.x` beside a variable `x`, and through an interface reached twice
- **Depends on:** PREC-04. **Model:** deep. **Size:** M. **Parallel with:** PREC-10.
- **Cites:** plan §2.1, §5.6; ver §7; ADR 0014, ADR 0044. JLS 6.4.2, 6.5.1, 6.5.2, 8.3, 8.4.8, 8.5, 9.4.1, 15.11.1, 15.12.1.
- **Scope, a commit each:**
  1. **`Money` of `Money.of(…)`** (6.5.2): a field of the name, else the type that is proved already to prove `of`. **Refused:** a variable of the name anywhere in the callable; a field that a type around may
     inherit from outside the view, that Lombok may add (a logger, by the name a `lombok.config` gives it) or that a static import may name. A package of the name is meant after the type (6.4.2). In `Money.this` and
     `Money.super` only a type is meant, however long the name is (6.5.1): refused. `outer.new Inner()` names no type in scope (15.9.1):
     refused, `this.new Inner()` with it.
  2. **`this.x`** is a member whatever a variable is called (15.11.1), and so is `this.x()`. **Refused:** in a lambda, an anonymous or a local class; a member that may come from outside the view.
  3. **An interface reached by two paths** gives its members once (8.3, 8.4.8, 8.5, 9.4.1). **Refused:** a method that one path overrides where the overridden one was met first; a method of
     a class beside an interface's that it does not override; fields of two interfaces; a type below itself.
- **Found on the way, each a wrong `exact` before this card, each fixed by itself first:** `this` of `A.B.this` taken for the innermost type's; the type of `a.new Inner()` looked up in scope; an `int...` overridden by an
  `int[]` dropped, though it alone takes the arguments of some calls. The last was found by the random programs of the third rule.
- **Its cost** (`doc/bench/README.md`, "What PREC-11 costs"): the first rule parses at more places, and the bench's round no longer fitted the 16 trees kept: `definition` +162 %. So nothing is parsed where a field may
  hide the name, and up to 64 trees are kept, within the same 1 MiB of text.
- **Accept:**
  - [x] the differential for each rule and refusal: `tests/definitions/proofs.rs` over `fixtures/java/definitions/proofs.tsv`, and the gate's rows. Random programs against javac with all three: the recorded ones
    (`just proof-programs check`), and once 2,021 more (1,474 of them lattices of interfaces) with 19,977 names proved, none wrong. 27 planted faults are caught, three of them only after a test was added
  - [x] no wrong `exact` and no false `complete` under `just precision`; definitions proved: small 47.5 to 53.2 %, medium 52.1 to 59.9 %, lombok 45.8 to 53.6 %. The other shares are in `doc/bench/README.md`
  - [x] `just bench jfl-instructions small`, before and with it: `definition` +3.3 %, `hover` +0.6 %, `references` -7.9 %, the others within 0.3 %. The real corpora are the three of `just precision`
  - [x] no parse where a field may hide the name: `resolve::tests::should_not_ask_for_a_parse_when_a_name_before_a_dot_may_be_a_field_s`; definition and hover at 1,050 random places of small answer the same to the last field
    with and without it
- **Impact:** more `exact`. Up to about 12 MiB more memory in trees kept, under the same bound.

### Lane CLI: M2, the JSON CLI carrier

The second carrier (ADR 0034), after lanes PREC and PROJ (ADR 0044, ADR 0047): the `jfl` subcommands with the full envelope, the CLI plugin with
`bin/` and the skill, `AGENTS.md` and cloud sessions. The cards keep their IDX ids from plan v3.1
so citations stay valid; IDX-15 is M2's gate.

#### IDX-13: `jfl` CLI: subcommands, output, `--json`, exit codes, `jfl impls`
- **Depends on:** LSP-06, IDX-34 (its completeness rule first, so that the last line and the goldens are written once; orchestrator, 2026-12-22), PREC-08 and PROJ-05 (lanes PREC and PROJ come first: ADR 0044, ADR 0047). **Model:** standard. **Size:** L, in two steps. **Parallel with:** the memory lane (IDX-23, IDX-36, IDX-37, IDX-38).
- **Cites:** plan §2.3, §2.4; ver §2, §4; ADR 0034, ADR 0040, ADR 0042.
- **Two steps, a commit each** (DEC-06, the owner, 2026-12-22): **1.** `refs`, `sym`, `status`, with the output, exit
  codes, schema and `daemon` they need; **2.** `def`, `hover`, `impls`, and `sync` last. `sync` is not taught to agents
  (IDX-14). IDX-27, which the schema needed, is done.
- **A name in place of a position** (DEC-06), for `refs` and `def`: `Type#member`, or a `sym` query that matches one
  symbol. An ambiguous name lists the candidates and exits `1`; it never picks one.
- **The last line** of every compact answer holds the counts, `complete` and, when it is not, why, at every
  step of the shrink ladder. The compact output is what the skill teaches; `--json` stays and is never cut.
- `jfl-cli`: `def`, `refs`, `hover`, `sym`, `impls` (over LSP-03's implementation query), `status`, `sync`, `daemon` with `--json`,
  `--exact-only`, `--state-dir`; `file:line:col` parsing (1-based, byte columns); compact output
  grouped by file, `exact` first, shrinking when oversized (below); exit codes of plan §2.4. `--json` goldens
  first (`insta` JSON snapshots with redactions; the JSON Schema generated by `schemars`, committed
  and checked). The `e2e-tests` stage joins the CI job LSP-01's `lsp-conformance` started.
- **The shrink ladder** (DEC-06, the owner, 2026-12-21; plan §2.4): an oversized compact answer
  goes from one line per hit to counts per file, then to a total, always labelled with the step
  and what it left out, `exact` and `possible` counted apart and `complete` stated at every step.
  `--json` is never cut. The CLI is the complete interface LSP's cut lists point to. The sizes at
  which it steps are this card's to measure and record in plan §2.4.
- **Note (IDX-03 review, L4):** a decoded `WireEnvelope` keeps the daemon's `schema_version`; a
  printer that re-encodes it after dropping a newer minor's unknown members must write
  `SCHEMA_VERSION`, or forward the daemon's bytes unchanged.
- **Note (IDX-27):** schema v1 publishes every enum that has an `other` variant (`SymbolKind`,
  `DiagnosticSource`, `Severity`, `WireTargetStatus`, `Operation`) as open: known values listed,
  any string valid. `schemars` closes them by default, and a later value would then fail a strict
  v1 validator. `--kind` can take `type` as well as `class`, always written `class`.
- **Reuse considered:** `clap`, `schemars`, `insta`, `assert_cmd`, `trycmd`; LSAP's compact "Showing
  2 of 12" output as an idea.
- **Accept:**
  - [ ] e2e tests with `assert_cmd` over copies of the fixture projects for each subcommand and exit code
  - [ ] `--json` goldens for every subcommand; compact output goldens for `refs` at each step of the shrink ladder, each labelled; `--json` of the same answers whole
  - [ ] the first command against a stopped daemon spawns it and answers (e2e)
  - [ ] `refs` and `def` by name: `Type#member`, a unique query, an ambiguous one (the candidates, exit `1`) and an unknown one (exit `1`), each e2e; a name and its position give the same answer
  - [ ] every compact golden ends with the line of counts, `complete` and why
  - [ ] `jfl impls` e2e and golden; for the same position the `--json` envelope and the LSP carrier's answer agree (a test comparing carriers)
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** CLI (v1); `--json` schema (v1).

#### IDX-14: CLI plugin, skill, `AGENTS.md` and cloud setup
- **Depends on:** IDX-13. **Model:** standard. **Size:** M. **Parallel with:** none.
- **Cites:** plan §2.4, §2.6; ADR 0034.
- `plugin/cli/` (the CLI plugin: manifest, `bin/jfl` launcher, LSP-05's `.lsp.json` entry, `skills/jfl/SKILL.md` telling an
  agent when to prefer `jfl refs` over grep and how to read the compact output and its last line, `complete`
  included), `AGENTS.md` at the
  root (for agents that use `jfl`: commands, names in place of positions, completeness, freshness; not `sync`,
  DEC-06, since a request checks freshness itself),
  and `doc/cloud-setup.md` with a setup-script snippet that installs a release binary for cloud
  sessions. Every behavioural claim in the skill and `AGENTS.md` names the test that pins it.
  The LSP plugin's skill (`plugin/lsp/skills/navigate/`, DEC-06) says "grep for the name" where
  its list may be cut; with the CLI shipped, both plugins' text says `jfl refs` there.
- **Reuse considered:** the documented Claude Code plugin schema and `claude plugin validate`;
  LSAP's agent-shaped output and Code-Index-MCP's `index_unavailable` honesty pattern as ideas.
- **Accept:**
  - [ ] the plugin directory validates with the Claude Code plugin schema (a test of the manifest's keys against the documented list)
  - [ ] every command in `AGENTS.md` and the skill runs in an e2e test
  - [ ] (owner) the CLI plugin installed in a local Claude Code session and `jfl refs` used by an agent; the skill installed in a cloud session through the setup script
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** distribution.

#### IDX-15: ⛳ M2 gate: the CLI carrier
- **Depends on:** IDX-14. **Model:** standard. **Size:** M. **Parallel with:** none.
- **Cites:** plan §1.7, §10.2; ver §10, §11; ADR 0014, ADR 0031, ADR 0034.
- The M2 gate as tests, written down in `doc/eval/m2.md`: the 50 golden envelope cases of LSP-06
  through `jfl … --json`, agreeing with the LSP carrier; every subcommand and exit code e2e; the
  CLI rows of plan §1.7 (`jfl def`, `hover`, `refs`, `sym` end to end) measured on the corpus and
  tracked by `bench-gate`, which has blocked since LSP-06.
- **Accept:**
  - [ ] every automatable gate item has a passing test named in `doc/eval/m2.md`
  - [ ] the CLI rows of plan §1.7 measured, with the reference-machine run (owner) where the sandbox differs
  - [ ] the share of `complete` answers on small and medium (IDX-34's metric) in `doc/eval/m2.md`
  - [ ] (owner) the E0 task subset run with the CLI plugin; aggregates in `doc/eval/m2.md`. E0's first run is EVAL-04's, after M1: this is a rerun only if that has been done
  - [ ] (owner) the cloud-session check of IDX-14 done
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** none.

#### IDX-35: Incoming calls: `prepareCallHierarchy`, `incomingCalls` and `jfl calls --incoming`
- **Depends on:** IDX-15; next after it (DEC-06, ADR 0042; moved up from M5, split from REL-01, which keeps
  outgoing calls). E0's share of call hierarchy may move it (DEC-06's card). **Model:** standard. **Size:** M.
  **Parallel with:** PREC-09.
- **Cites:** plan §2.2, §2.4, §2.5; ADR 0014, ADR 0040, ADR 0042.
- Who calls this: the references query kept to call sites, each with the declaration that encloses it, `exact` and
  `possible` as references have them, and calls that may arrive by virtual dispatch marked. `jfl/calls` is in
  the protocol already; the query, the two LSP methods and the subcommand are new.
- **Outgoing calls are refused, with the reason**, until REL-01: `jfl/calls` with `outgoing`, `callHierarchy/outgoingCalls`
  (LSP's one capability covers both directions, so a client will ask) and `jfl calls --outgoing`. Never an empty list.
- **At intake:** how LSP's list says what is only `possible` and whether it is cut, as references are (ADR 0040).
- **Reuse considered:** the references query, its proximity order and limit.
- **Accept:**
  - [ ] transcripts for `prepareCallHierarchy` and `incomingCalls`, and for `outgoingCalls` answered with an error that says why
  - [ ] `jfl calls --incoming` e2e and golden; `--outgoing` an error with its reason and a non-zero exit code
  - [ ] a call through an interface with two implementations marked
  - [ ] the completeness oracle passes for incoming calls
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** LSP capabilities; CLI.

### Lane PROJ: M3, libraries and generated code, before the CLI

After lane PREC and before lane CLI (ADR 0047, the owner, 2026-12-24). A supertype that is not in the view, or a file that Lombok
rewrites, ends a proof today; this lane lets it go on where what stands behind it is known. The order, by the measured gain for the effort (the cards keep their ids, so read it here):

1. **PROJ-06**, Lombok's members, in two steps: needs no library, no build and no new adapter, so it may start right after IDX-58 and PREC-03
   (both landed) without waiting for the rest of lane PREC.
2. **PROJ-04**, the table of the JDK's names, shipped with `jfl` (2026-12-29). May run beside PROJ-06. It proves nothing by itself: see step 3.
3. **PREC-18, PROJ-11, PREC-19, PROJ-03's first step, PROJ-01's S1, PROJ-02's first step, PROJ-08, PROJ-07, the rest of PROJ-02, PROJ-01's S2** (2026-12-29), third-party JARs and the JDK: first fewer wrong likely definitions, by the call's arguments and
   then by the JARs of the cache, then a judge that has the libraries, and last the Gradle model and the proofs. The largest gain, where a repository extends libraries, and the most work.
   **PROJ-07, the JDK, moved here from step 2** (the owner, 2026-12-29): its table proves only where a current model shows that the task's `java.*` is the JDK's, so it comes right after the first proof on a model.
   **PREC-21, PREC-22, PREC-26 and PREC-23 come first** (2026-12-29): what is wrong before what is missing.
   **Then PROJ-02's first step and PROJ-08, and PROJ-12 after them** (2026-12-30): a model that says so turns what those cards made likely into `exact` again, and until then a user gains little by having one.
4. **PROJ-09**, generated sources on disk: more places found, nothing more proved. Then **PROJ-05**, and the gate.

Uses of the view's own declarations proved, all / calls only, in per cent, each row on top of the one above. Measured 2026-12-24 with a prototype
of the rules against javac 21 with the libraries on its classpath:

| | small | medium | large | fineract |
|:--|--:|--:|--:|--:|
| PREC-03 to PREC-06 | 66.4 / 45.0 | 73.6 / 45.5 | 31.8 / 8.6 | 52.9 / 30.2 |
| + Lombok's members | no Lombok | no Lombok | no Lombok | 76.5 / 58.9 |
| + the JDK's `java.*` | 68.9 / 48.1 | 78.3 / 54.4 | 37.5 / 15.1 | 77.9 / 60.5 |
| + third-party JARs | 69.1 / 48.3 | 80.4 / 58.4 | 74.7 / 57.5 | 83.3 / 68.6 |

**Not to be mixed with lane PREC's table of 2026-12-25**, which is of other uses and of the resolver itself, and gives the order.

**They are upper bounds:** a prototype, not the resolver; every JAR visible to every module; one JDK release, not the union; Lombok's
guard ignored; no time allowance; `src/main` taken as seen from a test. On large almost all of the third-party step is one chain, Lucene's test base and JUnit 4 below it. What stays
after all of it is mostly chains, overloads of one arity, lambdas' parameters and the same package in another module (M4).

Rules for every card, beside lane PREC's: **what is not known refuses** (a release, a version, a class file, a setting), and a library
is told by the class file found, **never by how the name looks**: `javax.*` is the JDK's and libraries' both.

#### PROJ-01: The Gradle model, from an init script that the user runs, then `jfl`
- **Depends on:** nothing; it comes after PROJ-11 by the lane's order. The owner decided ADR 0048 and its premises on 2026-12-29. **Model:** deep. **Size:** L, in two slices. **Parallel with:** any.
- **Cites:** plan §2.1, §5.7, §11; fnd §2.4; ADR 0015, ADR 0047, ADR 0048.
- **S1, the model made by the user's own run.** An init script shipped with `jfl`, run with the project's wrapper, writes the model to `jfl`'s state directory.
  `jfl-adapter-gradle` reads it as untrusted input behind the `ProjectModelSource` port, the store keeps it by fingerprint, and `status` names it, its date, and whether it is current or why not.
  - **Per compile task:** the class path in order, each entry a source set of the build or a JAR with its coordinates, size and time of change; source roots and files outside them; generated roots; `--release`, or source level and JDK; whether a bootstrap class path is set; processor path; of the arguments those that a rule reads (release, `--patch-module`, `-Xbootclasspath`, `--system`, `-proc`, `-processor*`, `-Xplugin` by name), and only that there are others, for one may be a secret. A kept one is written as the build gives it, but for a plugin's options.
  - **What it changes:** `status`; a file's class path, for PROJ-08. **It leaves nothing out of a list:** a wrong model must not hide a use. That waits for PROJ-02.
  - **Not yet in the hover or in the plugin's skill.** In S1 the model proves nothing, and a line that sends an agent to run a build for no gain costs trust: both come with the first proof (PROJ-08).
  - **Where:** the daemon writes the script to its state directory at its start, by a rename, `0600`, never through a link, for the user's Gradle runs it. The script finds the directory for the model from its own place. `status` prints the
    command with the real state directory in it, on macOS too.
  - **The build's root** is that of a settings file which the view lists, the innermost one for a file, at most 16; `status` says how many more were left out.
  - **Another worktree's model** serves where the inputs are the same. What the model names inside the build's root is relative to it and is looked up in the worktree that asks; a path that leaves the root is refused.
  - **The script,** from the trial (86 lines, the same on Gradle 8.14.3 and 9.9.1, no deprecation warned of): one task per project; the compile tasks are put in the graph and disabled, which shows what a build does only when they run. One that does not
    resolve would stop the run, so it stays out of the graph and is reported. Kotlin build scripts work. **For Gradle 10:** the script reads `Task.project` while a task runs, which is to become an error there.
  - **The command has one flag,** `--no-configuration-cache`: with the cache on, the run lists hundreds of problems and its entry is thrown away. `.gradle/` and `buildSrc/build` are written as by any run of Gradle, and stay where they are: to move them would change the build and compile `buildSrc` again.
- **How S1 looks** (`jfl-application`'s `project_model/reader.rs`, `jfl-composition`'s `daemon/models.rs`): one job beside the loop, never in a request. It lists what Git has, by a `git ls-files` like the script's own, the user's ignore file
  included; `stat`s the files that count, and reads those whose size or time is another or whose time is as new as the last look (Git's racy rule). Kept are, once for all worktrees that it serves, what a request asks of a model, and
  for each worktree 40 bytes a file that counts. What a model rests on is read again when a comparison needs it.
  - **How often:** not within 5 s of the first request to a view, nor while one is being read, so that worktrees opened one after another are not slowed by a look at those before; then after a request to a view, and for every view after a `jfl/status`; never sooner than 20 times as long as the last look took, nor than 5 s, so at most a twentieth of one core however many worktrees change. A repository without a
    model is listed once, and again when one was written or `status` is asked for.
  - **Measured** on large's files (52,241 listed, 18,207 that the model lists, 949 tasks, a made-up class path of 250 entries for each; the sandbox, with other work beside it): the first look 262 ms, one with nothing changed 170 to 176 ms, most of it
    Git's list; `build.gradle` changed, 350 to 420 ms; six worktrees, 1.7 to 2.3 s first, 1.1 to 1.8 s with nothing changed, 1.9 s with `build.gradle` changed in all six. Live heap 6 MB for the model and six worktrees, 148 KB of it for each one more. On small, 53 to 79 ms.
    A look at six worktrees is so followed by a rest of 20 to 45 s.
  - **So what `status` says is as old as `looked_at_ms`,** and enough for `status`. **It is not enough for a proof:** PROJ-08 has to check, for the answer at hand, what the proof rests on.
  - **A file whose name is no text** makes the model not current, with their count: what it is cannot be compared.
  - **The user's own ignore file counts** (`core.excludesFile`), on both sides: the script's `git` runs in the user's environment.
- **The order of likely answers is left out of S1,** for there is next to nothing in it (counted with `just precision`, 2026-12-29). A model can bring a place forward only where one of another source set stands before the right one: once in
  18,436 likely answers on small and 11 times in 14,790 on medium, and in the five read both places are on the file's class path, so that it would decide nothing. The right place is not the first in 2,151 and 1,466 of them, nearly always among overloads in one file:
  that order is to be had from the call's arguments, without a model.
- **On the corpus** (six pairs of runs in turn with the commit before, 4 vCPU at 2.60 GHz, other work beside them, so within some 10 %): `just bench jfl-worktrees medium` has a further worktree's first answer at 267 ms against 253 (+5.8 %) and its whole index at 2.15 s against 2.06 (+4.5 %), each higher in five
  of the six pairs: a look at the worktrees opened before runs beside them. Freshness after an edit and the memory of a worktree are no higher (p50 6.0 ms against 6.8; 23.7 MiB against 24.3), nor `definition` and `references` of `just bench jfl-lsp small` (p50 1.3 ms against 1.4, 6.1 against 6.1). Two of small's p95 came out higher, `references` 12.2 ms against 11.0 (+10.5 %) and `diagnostics` 5.5 against 4.9 (+13 %), where one binary's own runs differ by half and more (9.5 to 14.7, 3.0 to 7.2): six pairs do not tell, and `bench-gate` judges.
    That is with a look as soon as a view was open. With the look 5 s later, eight pairs more: first answer 223 ms against 225 (-0.6 %), whole 1.80 s against 1.81 (-0.2 %), memory for each of ten 24.0 MiB against 24.1.
- **What the CI job costs:** 585 and 818 s for its tests, with the runs that the bare model added, in the sandbox with other work beside them (321 to 486 s before those), where CI's longest job, `tests`, takes 354 to 391 s (three runs of 2026-12). The jobs run side by side, so CI's wall time grows only if this one is the longest, which it may be.
  In CI (2026-12-29) the job took 6 min 21 s, 319 s of it for the tests: about as long as the longest, so it stays one job for now; if it becomes the longest, the two versions become two. The archives, 260 MB, come from CI's cache, by a key of the digests' file, and are checked either way.
- **S2, `jfl` runs the script itself**, in the background, for a repository that the user's own configuration allows, never a file of the repository's. One run per fingerprint, through `jfl-process`.
  Its words: "This runs the repository's own build code (its Gradle scripts and plugins) with your rights." **To settle first:** a build that needs the environment, which `jfl-process` clears; Gradle's daemon, which may outlive the process group; downloads; a branch whose build files changed since the user allowed the repository.
- **Current** (the fingerprint), all of it unchanged, with nothing added or removed:
  - `*.gradle*`, everything below `gradle/`, every `*.jar`, every `*.properties` outside the source roots, version catalogs, lock files, the wrapper;
  - each JAR below the root that is on a class path, by its digest, whether or not Git lists it;
  - no counted file is a symbolic link, for what it leads to is not compared, and Git lists files of every project's directory: one that is a repository of its own (a submodule) or behind a link is not looked into;
  - all of `buildSrc` and of included builds, sources too;
  - every `module-info.java`, by its presence: build logic may ask for it;
  - **files whose name stands in a string of the build's own code**, outside the source roots, which finds most that a build reads by a fixed name. Common names (`README.md`) stay in: a needless "not current" is the cheap mistake;
  - the user's own Gradle settings (`~/.gradle/gradle.properties`, `init.d`); each JAR outside the build's root by its size and time of change, for a digest of all of them (about 2 GB on large) would slow every run. PROJ-08 compares by digest those that a proof rests on.
  - Digested before and after the run: a file that changed during it makes the model not current. Compared in the reconcile, never in a request.
- **Weighed for the fingerprint:** every file outside the source roots. On large that is about 5,700 files with documents left out, and one of them is added by nearly every change (a changelog entry), so no worktree would keep its model.
  Gradle's own record of inputs has holes (ADR 0048).
- **Not current, or no claim, each with its reason:** a model of another script version, and by one rule: **a task claims something only when every entry of its class path and of its processors' is of a kind that is known and compared** (`PathEntry::is_known`): the classes and resources of a source set; a library's file outside the root, by size and time; a file below the root, by digest. Anything else
  is no claim: what a task makes, a directory of classes, a file that was not there. **A file outside the root counts only for a task whose own source set's configuration gave it** (`compileClasspath`, or `annotationProcessor` for a processor), decided for each task by itself: another task or configuration may hold the same JAR by a fixed version. Beside it, for the task:
  - a changing version (`1.+`, a range, `latest.*`, a snapshot, `changing = true`, only preferred too) in any configuration that gave it a file; **a version that a rule, a substitution or a force chose** (`eachDependency`, `dependencySubstitution`, `force`, an enforced platform), for Gradle says that one did and not what it asked for (what is still not seen, a component metadata rule, is on PROJ-13's card); a module that does not resolve;
  - actions added; a bootstrap class path; what could not be read, by its kind alone, for a message may quote anything;
  - **any compiler argument that is not on the script's short list of harmless ones** (`SAFE`, each line with its reason: `-parameters`, `-g`, `-Xlint`, `-Werror`, `-proc:none`, `-A…`, `-encoding`, what Error Prone needs). A release or level among the arguments goes into the model as the task's own. A build that adds another, `--add-exports` or a plugin of `javac`, has no claim until its line is there.
  For the whole run, and `status` says so: a plugin with a changing version or one that a rule chose, in a script that is applied too, `buildSrc`'s libraries among them; the user's settings changed while it ran; another Gradle than the wrapper's, of whose address the model has the distribution's name alone.
  - **A bare model** is all that is written of a run that had more on its command line (properties, another init script, an included build, tasks), an `ORG_GRADLE_PROJECT_*` property in its environment, or any other property that Gradle had and its files do not say. The build may put such a value into any path, name or version, so the bare model is made of its own members, not of the full one
    with some left out: format and script version, that it is bare, Gradle's version, the build's root, and the reason with the properties' names. It holds no value, and the script prints no more than it (what Gradle and the build print is theirs). `jfl` refuses it with that reason, and it takes the place of the model that was there: the plain command makes one again.
    **Someone who always sets such a property in the environment gets no model** until the command is run without it.
  - **The full model holds what the build is given,** paths and versions as the build's files say them, and Gradle's home, also when `-g` names it, for the user's settings below it are compared. So it is a file of the user's alone (`0600`), and a secret that the build's own files write into a path or a version is in it.
  - **What it costs:** a plugin that manages versions by `eachDependency` (Spring's dependency management does) gives no claim in any module it manages. The reason has a name of its own (`rule`), so that PROJ-08 can count it first (a step on its card).
- **Premises, in the documentation and beside the evidence's name:** environment variables that are no Gradle property, the network, ignored files, files read by a computed name, and a compile task changed by another task while the build runs, which the script neither sees nor reports.
  - **Two more, for the owner to see before PROJ-08** (the review's H2 and H3, each made on both versions: another class path, and `current`). In ADR 0048's terms they are files "that the fingerprint leaves out": one **above the build's root**, where its settings file is in a subdirectory of the repository (`apply from: '../../common.gradle'`); and one **in a source root that the build reads by a fixed name**
    (`file('src/main/resources/dep.properties')`). A file of a submodule that is no project, applied by its path, is of the first kind.
  - **Gradle cannot tell which files its configuration read.** What a build reads through `providers.fileContents` or a `ValueSource` only that provider knows, and no public call lists them; the configuration cache's report has holes (ADR 0048: `FileReader`, `Scanner`, `RandomAccessFile`) and a format of its own in each version. What would close them without Gradle: rule 4 asked of source roots and above the root too,
    where the price is a needless "not current".
  - **A third, found when CI's disk listed a directory in another order** (made on 9.9.1): the order of a class path that comes from a file tree (`fileTree('libs')`) is the directory's own order, which is the file system's. Two checkouts with the same files, and so with one model that is `current` in both, may have two orders,
    and `javac` takes a type that is in two of those JARs from the first. The script writes the order that Gradle had where it ran. In S1 nothing rests on that order; PROJ-08 refuses a type that two entries hold with different members, and must not soften that to "the first one has it" for JARs below the build's root.
- **Isolated projects:** where a build turns them on, the command fails on both versions, for they need the configuration cache that it turns off. Such a build has no model; to be said in the documentation that comes with PROJ-08.
- **Reuse considered:** microsoft/build-server-for-gradle and the Tooling API (ADR 0026, ADR 0048); kmp-lsp's and ktlsp's Gradle-cache readers, which know no version.
- **Accept:**
  - [x] S1: `jfl` starts no Gradle process (test); an entry in the repository's own files allows nothing (S1 has no entry to allow it)
  - [x] the script's model equals what a recording `javac` is started with, for each compile task of the fixtures: several modules, main and test, two versions of one JAR, an included build, a `buildSrc` plugin that reads a file, a lock file, a module path. On Gradle 8.14.3 and 9.9.1, both pinned for the tests by digest in `scripts/gradle-fetch.sh` (not in `mise.toml`, which would install them in every session, and holds one version of a tool) and run offline (`just gradle-tests`), in a CI job of their own inside `Required`; every gate checks the committed goldens, without Gradle
  - [x] the known exceptions are pinned: an added action is reported; a change by another task is not seen (a test that says so)
  - [x] each line of "current" ends the model when it changes, and each of "not current" is reported (tests); a changed source file or document does not
  - [x] cut, oversized or hostile JSON is refused and never panics (property test); a path in it outside what it may name is refused
  - [x] a reference list is the same, with and without a model (test)
  - [x] two worktrees with the same build files share one model, and where their source directories differ each gets its own files (test)
  - [ ] S2: without the entry no Gradle starts; a request is answered while a run hangs, and never waits for it (tests)
  - [x] contract suite green for fake and adapter (S1's `ProjectModelSource`, and `RepoProbe` with the files of a worktree)
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; the model of a corpus repository is made only in `bench.yml` or by the owner (S1: reported above)
- **Impact:** new adapter; the state directory (model v1); `status`; a CI job; S2: config (opt-in key).


#### PROJ-13: The models' upkeep: those of deleted worktrees go, a look has an end, its memory a bound
- **Depends on:** PROJ-01's S1, whose review found these by reading; before PROJ-08. **Model:** standard. **Size:** S. **Parallel with:** any.
- **Cites:** plan §4.4, §5.7, §11; fnd §6; ADR 0048.
- **Models are never deleted.** One for each worktree that ever ran the script stays in `<state>/models/`, and `.model-*.tmp` of a run that was killed. A model may go when its root is gone, but a root may be on a volume that is not mounted now: so by the root and by age together. The script's own run writes there at the same time.
- **A look has no deadline.** One `stat` on a mount that hangs (a path from the model) keeps the blocking thread and with it every later look, and `status` shows only an old `looked_at_ms`. The thread cannot be stopped: say in `status` that a look has not come back, and start no second one.
- **A run of the reader keeps the inputs of every model that it read until it ends** (`ThisRun::whole`): about 15 MB each on large, and as many as there are worktrees with a model of their own. Let one go when no build is left to compare with it.
- **A look can wait without end, and `status` does not say so:** while a view stays unread, or a new one is opened at least every 5 s, each moving the rest. A worktree not looked at yet is absent from the answer: list it as waiting.
- **The sum of the JARs' digests has no bound.** One JAR has (1 GiB), and each is read once until its size or time changes; but 32 of them are one job of the pool, and every worktree reads its own.
- **`status` names eight of a reason's items and cuts the rest without a word:** say how many more. Nor does it say why a single task claims nothing, only how many do.
- **A link to a JAR below the root is reported as "changed",** which it is not: a reason of its own, as a counted link has.
- **What may change and is still not seen** (the second review's A4, the part that stays open): a component metadata rule that marks a module as changing or gives its dependencies other versions (`components.all { changing = true }`); by reading, not tried. And a JDK for the compiler by `options.forkOptions.javaHome`, which the model does not say: the task then compiles with another than the model names.
- **Two more that the model does not say** (the third review): `options.forkOptions.jvmArgs`, by which the compiler's own JVM may get other classes (`-Xbootclasspath/a:`, `--patch-module=jdk.compiler=…`); and a detached configuration that a script resolves itself, for the version it finds may decide what the build does.
- **Reuse considered:** the summary store's own clean-up; the watcher's way with a mount that hangs (IDX-71).
- **Accept:**
  - [ ] a model whose root is gone goes, one whose root only cannot be reached stays, and none that a run is writing (tests)
  - [ ] a source that never answers: `status` says so, requests are answered, one thread is lost and no more (test)
  - [ ] `status` lists a worktree that waits, counts what it cuts, and names a linked JAR as a link (golden first)
  - [ ] each of the four that are not seen (a component metadata rule, `javaHome`, `jvmArgs`, a script's detached configuration) is a reason, on both Gradle versions, or is refused with why
  - [ ] the live heap of a look over eight worktrees with a model each, before and after
- **Impact:** the state directory; `status`.

#### PROJ-02: Modules, visibility and `EnvironmentKey` in the envelope
- **Depends on:** PROJ-01. **Model:** deep. **Size:** M. **Parallel with:** PROJ-08.
- **Cites:** plan §2.1, §5.4, §5.7, §10.3; ver §7.2; ADR 0048.
- **Two steps** (2026-12-30): **1.** the premises that a model's source sets bear out are confirmed ("Confirms a premise" below), right after PREC-23 and before PROJ-08; **2.** the rest of this card, which leaves places out of a list.
- With a project model: per-module views of the index, module visibility (which modules can see
  which; main never sees test), `complete` over the modules that can see the target's module,
  `incomplete_because` naming unindexed modules and missing generated-source roots,
  `EnvironmentKey` per module. The completeness oracle extended to module visibility.
- **The first card that leaves a place out because of the model:** before it a list is the same with and without one (PROJ-01), so that a wrong model hides no use. Here a file whose module cannot see the target may go, under a model
  that is current and makes a claim for both; a file in no source set stays. **At intake:** whether `complete` may rest on the premises of ADR 0048, or such a list is not `complete`; asked of the owner before it is built.
- **The same package in another module's directory** (left here by PROJ-08): 5.6 points on large and 6.0 on small, upper bounds with every library read. A JAR earlier on the class path may hold the same type, so it asks PROJ-03's
  reader too. Its own commit.
- **An answer that rests on two premises keeps both, or the one that is still open** (the review of PREC-22): `queries::prove` puts `Premise::WrittenClasses` in place of the one that the second proof itself had (`StandardLayout`). That is
  harmless while neither is confirmed; once a model confirms one of the two alone, such a hit would be `exact` and wrong. A case with each of them confirmed alone.
- **Confirms a premise** (ADR 0049): what is likely by the standard source layout (`Evidence::Build(Premise::StandardLayout)`, PREC-21) is checked against the build's source sets here, each
  one, and is then `exact` and rests on them, in `Snapshot::unconfirmed`. What the sets do not bear out is no longer likely by it.
  `unconfirmed(evidence)` must then know the file and the target too, since each source set is confirmed separately. The confirmed side is tested by whole queries: a definition, a list and a hierarchy, each with one set confirmed and another not.
- **An import beside an unread file of another language** (PREC-04): such a file may declare the imported type a second time, and nothing but its text says so; the proof is given all the
  same while it is unread. With source sets, only the files that the importing one is compiled with are asked.
- **A Java file that the listing counts and has no entry for** (PREC-04): `OtherSources::has_unread` knows the files with an entry and no summary, and `unlisted` counts other languages'
  alone. Find out whether a listing can cut a Java file off so, and if it can, have it refuse as one of an unknown name does.
- **One rule for a type beside the file** (the review of PREC-04): `Resolver::beside` refuses a type of the directory when the view declares its qualified name twice, since a build may leave this
  one out; `denoted` takes it all the same, on the premise that no other is compiled in its place. With source sets, both ask them.
- **Decided (orchestrator, IDX-02 review):** `lombok.config` (for example `accessors.fluent`, which
  renames generated members) and `module-info.java` (cross-module visibility) are inputs no key
  covers yet: add their content digests to `EnvironmentKey`'s inputs here (or to the key of the
  card that consumes them), with a test that changing either changes the key.
- **Accept:**
  - [ ] the completeness oracle passes per module with visibility; a main source set never sees test-only types (test)
  - [ ] two worktrees with diverging classpaths get different `EnvironmentKey`s and do not share semantic results (test)
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** `--json` schema (additive: module fields).

#### PROJ-03: Class-file, JAR and `lib/modules` reader on cafebabe and ristretto_jimage
- **Depends on:** FND-10. **Model:** deep. **Size:** L, in two steps. **Parallel with:** PROJ-04, PROJ-06, PROJ-07.
- **Cites:** plan §5.4, §5.8, §11; fnd §6; ver §4, §8; ADR 0023 (amended 2026-11-17).
- **It comes after PROJ-11** (2026-12-29), which brings the part of it that it needs, and does not wait for PROJ-07: the JDK's names come from the table of PROJ-04, so no proof waits for
  this reader but one through a JAR (PROJ-08).
- **PROJ-11 takes the archive part with it** (coordinator, 2026-12-29): the ports `LibraryFiles` and `LibraryIndexer`, the capped reader of a JAR, and a class file's names and supertypes, with no store.
- **The first step is what PROJ-08 needs, and no more** (coordinator, 2026-12-30), in three commits:
  - **1a.** the names of a JAR's types, member types too, from its directory alone. PREC-26 waits for it. A JAR that is unread is told apart from one that has no such type;
  - **1b.** the JAR's digest, taken from the open file that is then read: SHA-256, and the SHA-1 by which Gradle's cache names a JAR's directory (`sha1`). It says that the file is the one that Gradle
    named, and is no protection against a JAR made to collide. Member types; and private fields and private member types, kept apart from the rest, for javac stops at the first class that has the name, private or not,
    and a proof that goes past it could be wrong. PROJ-11's likely answers do not change;
  - **1c.** the table by digest: what each JAR of a class path has, in memory, once for all views, filled in the background and dropped when the file changes. A JAR that is missing, over a cap or of another digest is unknown,
    never empty. No answer uses it before PROJ-08.
- **Left out of the first step, and what brings each back:**
  - **multi-release selection by `--release`:** the versions of a type count together, so a name in any of them refuses a proof, which is safe. It comes when PROJ-08 counts how many proofs that refuses and they are worth it;
  - **the `LibraryStore` on disk:** its key is the digest, so the whole JAR is read after a restart either way. It comes when 1c's measurement says that one worktree of large needs more than 2 s of background work after a restart, or
    more than 50 MB.
- **The second step** (PROJ-05): signatures, annotations and module data, `lib/modules` and `ct.sym`, the JDK's own API for hover and definition. No proof rests on it.
- `LibraryIndexer` port; `jfl-adapter-classfile` on `cafebabe` (pinned to the git commit with its
  2026-11-13 hostile-input panic fix until a release carries it, with the per-crate source
  exception in `deny.toml` and FND-08's N4 source check, each with its reason and a comment that
  says it is temporary and names DEP-01, which removes it; the pin is the owner's, 2026-11-17)
  and PROJ-11's reader of JARs (`rawzip` and `miniz_oxide`), with caps
  on entry count, sizes and compression ratio, never extracting by entry name; parse class files
  into API summaries (types, members, generic signatures with our own JVMS §4.7.9.1 parser,
  annotations, module info). Fixture JARs built from
  committed sources by a test; malformed inputs committed for refusal tests. The `library_indexer`
  contract suite.
- **A `LibraryStore`,** if it comes, in `jfl-adapter-store`, keyed by content checksum, shared by every view, versioned like the summary cache.
- **The second step:** the JDK's own release from `$JAVA_HOME/lib/modules` with `ristretto_jimage` `=0.35.0` (`cargo add`, Rust 1.99.1 from FND-10), an older
  `--release` from `$JAVA_HOME/lib/ct.sym`, which stubs only earlier releases (Temurin 24 and later ship no `jmods/`).
- **A summary keeps package-private members:** a class of the view in a library's own package inherits them. The table of PROJ-04 may leave them out, since a view with a `java` package is refused.
- **Weigh `cafebabe` anew at intake:** PROJ-11 reads names and supertypes without it. What is left for it is signatures, annotations and module data.
- **Reuse considered:** `cafebabe` (0BSD, forbid-unsafe), `ristretto_jimage` and `zip` (ADR 0023,
  amended; `rawzip` in `zip`'s place, PROJ-11); `ristretto_classfile` the runner-up; our own image reader (about 500 lines) a later
  option; kmp-lsp's JAR indexer and ktlsp's `jar.rs` read for layout.
- **Accept:**
  - [x] 1a: the names of a JAR's types, and a broken JAR told apart from one with no such type (contract suite, for the fake and the adapter)
  - [x] 1b: a file told by its digest, either kind (contract suite, known digests); private fields and member types kept apart, in a class file of javac's. That each stops a proof is a case of PROJ-08, which has the proof
  - [ ] 1c: two views using the same JAR share what was read of it (test); its cost on one worktree of large, in time and memory
  - [ ] second step: API summaries of the fixture JARs match goldens
  - [ ] property tests: arbitrary bytes as a class file, a zip or a jimage never panic and stay within bounds; a zip bomb is refused
  - [ ] contract suite green for fake and adapter
  - [ ] second step: `java.lang.Object` and `java.util.List` from `lib/modules`, and a `--release 8`-only API from `ct.sym`, of the pinned JDK (integration test)
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** new adapter; cache format (library index v1).

#### PROJ-04: The table of the JDK's names, made by a tool and shipped with `jfl`
- **Depends on:** nothing. **Model:** standard. **Size:** M. **Parallel with:** PROJ-03, PROJ-06.
- **Cites:** plan §2.1, §5.8; fnd §3.6, §7.4; ver §7; ADR 0014, ADR 0033, ADR 0047. JLS 8.2, 8.4.8, 9.4.1.
- **Decided (the owner, 2026-12-29):** an `exact` may rest on the table only where a current Gradle model bears out what it takes for granted (PROJ-07; changed the same day from premises that the hit names); the list of names taken from the JDK's API files is
  published under MIT, as `jfl` is, with a notice of where it comes from; one JDK 27 may be downloaded, so that the table goes through release 27.
- **Why a table and no JDK of the machine:** it needs no JDK where `jfl` runs, gives the same answers everywhere, and is as new as `jfl`, where the machine's may be older than what
  the project compiles for. The reader of PROJ-03 is not needed for it.
- **The tool:** Java, beside `tools/javac-bindings`, never part of `jfl`: it reads each release's API as `javac --release` sees it and writes one table, for each type the **union** over the
  releases of its supertypes and of the names of its methods, fields and member types. A parent that is not public is walked (`LongAdder`'s has the members). A static method of an interface is left
  out: no type inherits it. **One JDK 27 makes all of it** (`scripts/jdk-names-fetch.sh`): its `ct.sym` has every release from 8. An item that came after its type did carries
  its release, so an older JDK can judge its part of the table: the pinned JDK 21 makes the same table of 8 to 21, byte for byte.
- **The width is data:** a committed rule file says through which types a proof may go, and the table holds those and everything above them. **Now: the interfaces of `java.*`
  with at most three member names, inherited ones counted, that gained no name since the release that brought them (8 for the older ones).** That is 315 types through release 27, 320 with those only above
  them and the four that every type has without a word, in 23 KB. A type that a later release put out has a line of its own that says which and by what name: `Enumeration`, `ToolProvider`, `SymbolLookup`, `Linker` through 21, 16 more in 22 to 27.
  Through 21 it is 264 types, where the trial before this card counted 278: it read release 21 from the JDK's own classes, with 13 interfaces that only their package sees and no project can name; one type stays unexplained.
  A type of another package (`javax`) that is above one of these is held for its names, and no proof goes through it from a class of the view. **Three is a statistical line, not a rule of Java:** of the interfaces so small in release 8, 1 of 214 gained a name by 21; of all types, 358 of 1,750. Another width is another rule file: no code changes.
- **Format:** sorted text, a line a type (name, supertypes, methods, fields, member types), the first and the last release in its head; `include_str!` in `jfl-lang-java`, read once at the first use (`jdk.rs`). A table that is not as the tool writes it, its order
  included, holds nothing, and so lends no proof. Nothing asks it before PROJ-07.
- **The three lists of `resolve.rs` are held to it:** what an enum, a record, an annotation and every type inherit without a word (`OBJECT_METHODS`, `ENUM_METHODS`, `ENUM_TYPES`, `annotationType`), so that a
  release that adds one is noticed. `Enum` gained `describeConstable` and `EnumDesc` in 12; the lists have both, which for a project on 8 to 11 loses a proof and is never wrong.
- **Reuse considered:** the JDK's own `ct.sym` through `javac`'s file manager; revapi and japicmp compare JARs and make no such list; reading it at run time (PROJ-03) costs a dependency and needs a JDK on the machine.
- **Accept:**
  - [x] made twice from the same JDKs the table is the same, byte for byte, and `.github/workflows/jdk-names.yml` compares the committed one with the pinned JDK 21, for 8 to 21, and with the JDK 27, whole:
    on a push that touches the table, its rules or its tool, weekly and by hand. No stage of the gate does, for no job of `ci.yml` may install a JDK (coordinator, 2026-12-29); there `fixtures.lock` holds the table
  - [x] the tool's own cases: a member of one release only, a type of one release only, a parent that is not public, a static method of an interface
  - [x] the lists of `resolve.rs` equal the table's (test), but for `values` and `valueOf`, which the language gives an enum; a planted name is found
  - [ ] the notice of where the names come from stands beside the table and in the release (beside it: `NOTICE`; in the release: REL-06)
  - [x] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** a committed table and its tool; binary size; a workflow outside `Required`; the gate, by the fetch's self-test.

#### PROJ-05: ⛳ Library types in hover and definition; M3 gate
- **Depends on:** PROJ-02, PROJ-03's second step; PROJ-06 to PROJ-09, for the gate. **Model:** standard. **Size:** M. **Parallel with:** none.
- **Cites:** plan §10.3; ver §8.
- Hover and definition into library types (signature, Javadoc when a sources JAR exists, the
  library's coordinates); `doc/eval/m3.md` lists the M3 gate items with their tests: classpath
  divergence isolates, no test-to-main leaks, malformed-JAR property tests, library hover and
  definition; no wrong `exact` under `just precision` on the four sizes, and the shares before the lane and after beside its table.
  A checkpoint (⛳): lane CLI starts after it.
- **Accept:**
  - [ ] every M3 gate item has a passing test named in `doc/eval/m3.md`
  - [ ] golden envelopes for hover and definition on library types
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** `--json` schema (additive).

#### PROJ-06: Members Lombok adds, worked out from its annotations, in two steps
- **Depends on:** IDX-68 (the reader of `lombok.config`), IDX-58 (the same table) and PREC-03; the last two landed: the first card of M3, which may start before lane PREC ends. **Model:** deep. **Size:** L, in two steps. **Parallel with:** PROJ-03, PROJ-04.
- **Cites:** plan §2.1, §5.6; ver §7; ADR 0014, ADR 0043, ADR 0047; IDX-52, IDX-58, IDX-64.
- **Why:** any use of Lombok in a file ends every proof that meets its types (`generates_members`), since a member may be there that the text does not
  show. On fineract that guard alone costs 23.6 points of all uses. **Dropping it would be wrong:** it added about 3,800 wrong
  proofs in the prototype, most of them generated constructors and getters taken for something else. So the members must be known.
- **Two steps, a commit each:**
  1. the loggers and `@RequiredArgsConstructor`, `@AllArgsConstructor`, `@NoArgsConstructor`: up to 19 points;
  2. `@Getter`, `@Setter`, `@Data`, `@Value`, `@Accessors`, `@ToString`, `@EqualsAndHashCode`: about 4 more, 9 once the libraries are read. `@Builder` adds 0.3 and only if it is
     cheap.
- **The points are on top of PREC-06's proofs.** What is proved before PREC-05 and PREC-06 land is less, and each step reports its own.
- **The table is IDX-52's and IDX-58's**, `LOMBOK_FEATURES` in `crates/jfl-lang-java/src/processors.rs`. It holds what a feature's code may use, the kind of method it may add
  (`Added`) and the types its code names; this card adds the members themselves, as a pure function of the declaration, its annotations' arguments and the configuration. A type's members are then the written ones and these.
- **Step 1 asks one question,** in place of the file's flag: may Lombok have put a member of this name and kind into this type? *No* lets the proof go on; *yes* and *not known* end it. So it lists the most a feature may add, never what Lombok skips, and holds
  whether Lombok runs or not. A logger: the field `log` and each value of `lombok.log.fieldName`. A constructor annotation: every constructor, and every method name once `staticName` or a backslash is in its text. `@NonNull`, `@SneakyThrows`: nothing.
- **A feature that is not listed** makes its type **and every type nested in it, at any depth,** not known. Its type is the one it stands on, or the one around the constructor, method or field it stands on (`@Builder` on a constructor or a static method). `@Builder`, `@SuperBuilder` and `@FieldNameConstants` write fields into a nested type of the source that has no annotation, and such a field hides an inherited one (run with 1.18.38).
- **`@ExtensionMethod` and `@Helper`** anywhere in a file refuse the whole file: both send a plain call elsewhere.
- **Step 2 in three slices,** each landing alone; none changes what is stored. The builders and `@Value` are PROJ-10, right after them.
  - **S1:** step 1's question answered by name for `@Getter`, `@Setter`, `@Data`, `@Accessors`, `@ToString`, `@EqualsAndHashCode`. Done, below.
  - **S2:** a definition and a hover at a call of an accessor lead to its field. Done, below.
  - **S3** (after S2): a field's references list its accessor calls, below; then a commit of its own, S3b, for implementations. 1,197 fields of the lombok corpus have no written use and are read or set through an accessor alone.
  - **S3b** (`crates/jfl-lang-java/src/resolve/accessed.rs::implemented_by`): the implementations of a method `getArea()` of an interface or a class list the field `area` whose accessor takes its place in a class below. **It is a `possible` implementation, with `generated_member`, and not a method:** there is
    no method to open, and nothing is proved or `complete` by it.
    - From each class below the method's type up through its superclasses, the nearest one that has the method decides: a written method is what it was, and an accessor leads to its field by S2's exact names. So a class above that has nothing to do with the interface gives its field too.
    - The field is not static, the method neither static, private nor `final`, and the accessor's level lets it take the method's place. A setter has the method's own type, or that type is a variable of the method's class; an array's setter is left out.
    - S2's look for another setter above is not needed: a call may mean one of two, and here one method is asked.
    - A class whose accessor cannot be worked out adds no reason of its own. The answer was not `complete` before either.
    - **A setter of a primitive is listed although a class above it is not in the view,** and one whose method takes a variable of its type's: that class may have the method too, but the nearest one decides, and this one has it. The hit says `a type above not read`. A setter of any other type, `String`
      too, is not listed there: the class that is not read may have a nested type of the name, so the two types are not known to be the same.
    - **A hit may be no implementation, and then says `the override is not proved`,** as a written method of the name does: the class is below the method's type by its name alone, or the setter's method takes a variable of its type's (`T<Long>` and a field of type `String`).
    - **Left:** a package-private method that a public one of a class between overrides, itself overridden in another package (JLS 8.4.8.1): the field is not listed. The answer is not `complete`.
    - **Held against javac with Lombok 1.18.38** (2026-12-29): the hand cases of `tests/definitions/accessor_implementations.rs`; the 24 random programs of `accessors.txt`, no field wrong and 10 of 14 listed (a getter of `@Value`'s, which is PROJ-10; one that a class before it may have been given too;
      one under a configuration that is not worked out; a private one, for which javac refuses the class); and the lombok corpus, all of its 99 pairs and none wrong. The share's pin gives way by two pairs, no more (`doc/bench/README.md`).
- **Two questions, never mixed.** *May a member of this name be there?* takes the widest reading and lets a proof of a written member go on (S1). *Which field is this accessor's?* takes the exact names and only ever gives a `possible` (S2, S3).
- **Decided** (the orchestrator, 2026-12-26):
  - **`getX()` is never `exact` for its field:** the call does not bind to it, and where Lombok does not run nothing is there. It is `possible` with the reason `generated_member`, which the protocol has, so likely over LSP (ADR 0045), where the receiver's type is proved, no written
    method can be meant and one field is.
  - **Hover never sounds certain:** "Lombok's getter of `amount`, from `@Getter`" beside the likely mark. It points at the field, for an annotation on the class too; `equals` and its like point at nothing.
  - **A field's accessor calls are listed only where the receiver is proved,** last; the statement says that others may exist. The references of such a field are never `complete` here: its getter uses it (IDX-52's guard stays).
- **S1's rule, the most that may be there:**

  | On the type or its field | May have added |
  |:--|:--|
  | `@Getter`, `@Setter`, `@Accessors`, `@Data` | `get`, `is` or `set` before the name of any field written there, whole or without its own `is`, whatever its type; first letter in either case, any for one that is not ASCII; a field `hasTip`, `getTip` or `isTip` by its own name |
  | the same, where `fluent` or `prefix` is written in the file, or a `lombok.config` sets one | also the field's name alone, and each end of it, with a verb or without |
  | the same beside a logger | the same for `log` and each configured name: such a field that is not static has an accessor |
  | `@Data`, `@ToString`, `@EqualsAndHashCode` | `toString`, `equals`, `hashCode`, `canEqual`; a field whose name begins with `$` (the cached hash code) |
  | `@Data` | a constructor; with `staticConstructor` a method of any name |
  | `@Getter(lazy = true)`, which changes the field's type; an escape in a declaration with one of these | anything, also in the types nested in it |

- **What stops one:** a method that the type itself writes, of the same name and taking as many arguments (none to read, one to set). **A method of a type above never does:** in an enum with `@Getter`, `getCode()` is not the interface's. Without that, 5 wrong proofs and 2 false `complete` on the lombok corpus.
  A written one with another number of arguments leaves both possible, and neither is proved.
- **Not known for the whole file too:** an annotation of Lombok's on no declaration of the summary (a logger on a local class), but for those that add nothing; a file with a syntax error, which may have lost an annotation; with an on-demand import of
  Lombok's, an annotation that no single import names and the table lacks, but for `java.lang`'s; a name written in parts (`@lombok . Data`) or with a Unicode escape (`@Slf\u0034j`).
- **An annotation of another library's with a feature's name** (`@Value`) counts as Lombok's in a file that uses Lombok, also where a single import says whose it is: too wide, so safe. To narrow it takes a run of each Lombok version read: a class with a single import of another library's
  `Value`, `Log` or `NoArgsConstructor` beside an import from Lombok, single and on demand, is given nothing.
- **The constructor question is asked wherever a constructor call is proved.** Today that is `new T(…)` alone; the card that proves `super(5)`, `this(5)`, `new A(5) {}` or an enum constant's arguments asks it there too.
- **Whose annotation it is** is decided by the import rules, never by its look; a view that declares `lombok` itself is refused.
- **`lombok.config`** is read by IDX-68's reader (`jfl_application::lombok_config`): the most that any file of the view, or above it, may say. This card adds `lombok.log.fieldName` to the keys it acts on, so a comment that holds it makes the file not known as well.
  Each value counts as written, also one that 1.18.38 refuses, since Lombok checked it less strictly before 1.18.10. Step 2 adds `lombok.accessors.fluent` and `lombok.accessors.prefix`;
  `capitalization` and `noIsPrefix` give only names that the table has without them, `chain` and `makeFinal` none. Where a file is not known, a file that uses Lombok proves what it does today.
- **The version** is known only from the project model. Until then a feature is in the table only as far as every Lombok version read adds the same
  members; where they differ, it refuses. **That other versions add no more than S1 counts is a premise, not a finding:** it is read from Lombok's changelog, and only 1.18.38 was ever run here. S2's exact names need the others run.
  **When downloads are allowed**, each side of a change: 0.9.3 and 0.10.0 (names of `is` and `has` fields, `canEqual`, enums, `lazy`), 0.10.8 and 0.11.0 (`@Accessors`; before it any written method of the name stopped one), 0.12.0, 1.14.2 (`noIsPrefix`, `@Tolerate`), 1.18.16 (the cached hash code), 1.18.20 (records), 1.18.24 (`capitalization`).
- **Refused, each a case:** a feature, argument or key that is not in the table; `@Delegate`, `@SuperBuilder`, `@ExtensionMethod`, `@Helper`; a written `ABuilder`, a class that `builderClassName` names and a written `Fields`; a type whose supertype
  is unknown; a written member of the generated one's name, unless the rule that Lombok skips it is in the table.
- **A use of a generated member** (38,260 on fineract, 7.5 % on top of the uses counted: two thirds getters) has no declaration in the text. It never counts as a reference to the
  field. That a definition there may lead to the field or the annotation, said to be generated, is decided with the goldens at intake.
- **What the oracle judges by half.** An `exact` has to agree with javac with Lombok and without it (`doc/bench/README.md`, "When `precision` is red", item 4). Where javac without it lacks the type of a generated member (`DateUtils.isAfter(day, period.getDueDate())`, `period.getNext().mark()`), it cannot judge, and the reading with Lombok alone does.
  An unknown type says nothing against a proof, so these are not wrong; `exact_judged_with_lombok_only` counts them and is pinned, `exact_at_unbound_uses` those where a library is missing, and the new ones are read by hand with each step. A difference that is only javac's pick among overloads, for want of a type, counts here too, by `CorpusBindings.isOverload`.
- **Reuse considered:** `LOMBOK_FEATURES`; Lombok itself needs a JVM (ADR 0015) and is the oracle, not the product.
- **Accept:**
  - [ ] the differential against javac with Lombok's processor, for each feature, argument and configuration key in the table, and each refusal
  - [ ] each row held against more than one Lombok version, which are named; an unknown feature, argument or key refuses (tests)
  - [ ] no wrong `exact` under `just precision` on the `lombok` size, which it learns here: javac with Lombok's processor; the shares before and after each step
  - [x] the new proofs that javac judges by half or not at all read by hand, the result given (step 1: all 39, S1: all 112, right); an `isOverload` that excuses everything fails `just precision lombok`
  - [ ] a changed `lombok.config` changes the next answer (test)
  - [ ] planted faults, each caught by a named test: a nested type not refused, `staticName` or the configured name ignored, the outer type not asked
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Step 1's result** (2026-12-25, `just precision lombok`, every use asked: no wrong proof, no false `complete`):

  | | before | after |
  |:--|--:|--:|
  | definitions proved; answered right; `complete` | 19.49; 64.82; 12.1 % | 22.67; 67.23; 14.06 % |
  | uses that references prove; `complete` | 19.08; 20.72 % | 22.18; 20.72 % |
  | the same of the common methods | 0.52 % | 11.44 % |
  | proofs that only the reading with Lombok judges; at uses that javac cannot bind | 39; 21 | 49; 50 |

  The 39 new ones of the last row were read by hand, all of them right: one written method or constructor of the class takes that number of arguments, and none is inherited. Far from 19 points yet: those were counted on top of PREC-05 and PREC-06, whose
  proofs go through the type of a receiver.
- **Its cost** (`just bench jfl-instructions`, before and after, an Intel Xeon at 2.10 GHz, one run each): `name_tables` on small 36.68 to 36.84 M instructions (+0.4 %), on lombok 331.8 to 412.4 M (+24 %), once per open, which
  takes 48,000 M there and did not move (-0.04 %). On lombok definition +0.09 %, hover +0.04 %, references +0.15 %, symbols +0.6 %; on small definition, hover and references less than +0.03 %, symbols +0.3 %.
- **S1's result** (2026-12-28, on PREC-05's second step; `just precision`, every use asked on lombok): definitions proved 63.0 to 68.9 %, `complete` 39.1 to 42.8 %; used declarations' uses proved 61.0 to 66.6 %; common methods' 16.2 to 24.3 %. 0 wrong and no false `complete` on small, medium
  and lombok; small and medium do not move.
  - 112 proofs are new that javac judges by half: 50 that only the reading with Lombok judges, 62 at uses that it cannot bind for want of a library. Each was read: the receiver has a type that is written, and one method of the name takes that number of arguments.
  - Random programs (inherited, overloaded, nested and styled accessors, lazy fields plain and escaped, six configurations; 46 runs of 60 packages), javac with Lombok 1.18.38 and without: no wrong proof, no false `complete`. Of 22,104 accessors that it wrote for names made to be hard, the rule missed none.
  - A field made lazily is refused behind a value too, plain and escaped (`lombok_members::should_refuse_a_member_behind_a_field_when_lombok_may_change_the_field_s_type`), where any other `@Getter` no longer stops a proof.
  - Instructions: small within 0.4 %; lombok `references` +2.0 %, `name_tables` +0.9 %, the others within 0.6 %.
- **S2's rule** (`crates/jfl-lang-java/src/resolve/accessed.rs`): the exact names of 1.18.38, and nothing where one condition is not met by what the view tells. From the type of the value up, a class leads to its one field of the name; the first class that writes such a
  method, or may have been given one by S1's question, ends the search. Not worked out, so no lead: `prefix`, `@Value`, `noIsPrefix`, `capitalization`, a setter where a class above is not in the view.
- **What a type above that is not read may change** is passed over, and the reason then says "a type above not read": an annotation nested in it by the name `Getter`, a type nested in it by the name of the value's type, a setter overload of an interface. Decided by the orchestrator (2026-12-28), because
  about 1,200 right leads of the lombok corpus hang on it and no wrong one was found there. Known to be wrong, always with that label:
  - an interface's own overload (`Map.Entry.setValue` beside a `@Setter int value`), accepted;
  - a type of the view with the name of an inherited nested one, as `Entry` below a `HashMap`, used raw or with as many type arguments as the view's class takes. Another number of arguments refuses.
  - `new SimpleEntry<>(…)` below a `HashMap` no longer leads to a class of the view without type parameters (2026-12-28): such a class never compiles with `<>`.
- **S2's result** (2026-12-28, `just precision lombok`, every use asked): of 11,014 calls of a field's accessor 69.07 % lead to the field, none to another; `likely_wrong` 0.03 %, in which these calls now count. 0 wrong proofs and no false `complete` on small, medium and lombok; of the figures pinned before, only `likely_wrong` moves, within its allowance.
  - The rest get what they got before. Most of them are calls on another call or a cast, and variables whose name a lambda or a pattern of the file has too; a few stand in the arguments of `super(…)` or in an anonymous class, which the proofs do not read either.
  - 48 cases (114 calls) and 24 random programs (`tests/fixtures/javac/accessors.txt`) are held against javac with Lombok. More than 90,000 definitions of the programs of its review were asked: no wrong field without the label, and no place where the one right method was named before loses it.
  - Instructions against S1's successor 23139d9 (`just bench jfl-instructions`): small definition +0.03 %, hover +0.03 %; lombok definition +0.12 %, hover +0.14 %. A name that no field of a file with Lombok fits is given up before anything is walked; without that, small paid 2.6 and 2.8 %.
  - The first answer of a fresh daemon at a call that leads now, on lombok: definition p50 1.48 to 2.16 ms, hover 1.52 to 2.04 ms (medians of five rounds in turn, at a load of 2).
- **S3's result** (2026-12-29, `just precision lombok`, the references of 2,159 fields): 67.97 % of the 11,014 calls of a field's accessor are in its list, and none in another field's. 0 wrong proofs and no false `complete` on small, medium and lombok.
  - The list of a usual such field takes 9.2 ms at p50 and 23.5 ms at p95, from 1.5 and 4.5 ms: the calls have to be parsed for. The slowest takes 237 to 326 ms in a fresh daemon, from 87 to 150 ms: around the 300 ms that plan §1.7 allows a widely used method at p95. Asked again it takes 147 to 270 ms.
  - **To lower that cold start:** about 90 ms of it is what the first list of a fresh daemon costs for any field, without this rule too; what it goes on is not looked at yet, and it could be done before the first question. The rest, about 185 ms, is every list of this field: the texts and parses of the files
    with a call of `getId` or `setId`, until the allowance for proofs ends. Facts kept for the next list, or a smaller allowance for these calls, would lower it; the second lists fewer.
  - No gating metric rises, and `references, rare names` of `just bench-queries small`, slower in three rounds, is 11.3 % faster over 12 pairs. Definition, hover, references and symbols take 19 to 50 % fewer instructions, by a faster line index and not by this rule (`doc/bench/README.md`).
- **S3's rule** (`crates/jfl-application/src/queries/accessor_calls.rs`): the references of a field list each call that S2 leads to it from, and no other. They are `possible` with `generated_member`, so nothing is proved and the answer is never `complete`.
  - **What is not listed is said:** the reason `uses of getTotal and setTotal that could not be worked out are not listed` names the accessors, to be searched for. Hover's counts have none of these calls and say so with the same names.
  - **What is looked at:** files that write an accessor's name and name the field's class or one below it, by the tables; then only calls that the tables let lead there are parsed for. A call on a value that another file gives its type, in a file that names no such class, is missed (a test holds it).
  - **The parses share the allowance for proofs** (4 MiB): the field's own uses first, then the calls, nearest files first. Files that it does not reach are counted in the reason.
  - **While the worktree is still being read,** the list of a field that may have an accessor (by the annotations of it and its class) waits until every file is read, as implementations do: the type above that hides a setter, the class below and the one that gives a value its type
    write neither the field's name nor an accessor's. A private field without one waits for nothing, and neither does a list of `exact` hits alone, which has no such call.
  - **Over LSP** the calls come before the field's other possible uses, among those equally near. On lombok javac binds every one of the 7,486 that it judges to the field, and 228 of the 1,696 others (13.4 %). No field has a right use of the others pushed out of the first 50, in either order.
  - **Files of other languages** that may call an accessor are counted (`N files in other languages not indexed`); their calls are not listed.
  - **Left for later:** asked at a use whose type is not read yet, the field is not known, so the list waits only for the files that write its name and lacks the calls (S3's review, R5). A list over LSP cannot say that time or allowance left calls out (R3: LSP-12).
    A list of `exact` hits alone may say that a file which cannot be indexed names the field, though it writes only an accessor's name. Where the deadline ends the reading of the files, they are read by path and not nearest first, so a near call can be the one that is counted and not listed.
  - **Left out:** a method reference (`Order::getTotal`), which S2 does not lead from either. It is among what the reason says is not listed.
- **Impact:** more `exact`; `lombok.config` a new input of the view.

#### PROJ-10: Lombok's `@Value`, `@FieldDefaults`, `@With` and builders worked out
- **Depends on:** PROJ-06, all slices: it comes right after S3. **Model:** deep. **Size:** M, in two steps. **Parallel with:** PROJ-03, PROJ-04.
- **Cites:** plan §2.1, §5.6; ver §7; ADR 0014, ADR 0043, ADR 0045; PROJ-06, IDX-68.
- **Why:** today each of them has its type, and every type nested in it, count as holding anything, which ends every proof there. **The bench corpora say little of the gain:** the lombok one has no `@Value` and few builders (+0.15 points of definitions, 1,105 uses of a builder's members).
  These annotations are widely used elsewhere, so the evidence is this card's own fixtures.
- **Two steps, a commit each:**
  1. **`@Value`, `@FieldDefaults`, `@With`.** The first two make a field `private` that is written without a modifier, and `final`. So a class below no longer has it, and a name there binds to another declaration: the rule is IDX-68's for a private field, for one type in place of the view. `@Value` also makes the
     class `final`, and gives what `@Data` does without setters, and a constructor. `@With` gives `withX(v)` for each field.
  2. **`@Builder`, `@SuperBuilder`, `@Singular`, `@Jacksonized`:** `builder()`, `toBuilder()`, a nested `ABuilder` and its methods. They write into a nested type that the source has, and a field written there hides an inherited one (PROJ-06). Every name can be changed by an argument
     (`builderMethodName`, `builderClassName`, `setterPrefix`) or a key (`lombok.builder.className`), each of which refuses unless it is a literal.
- **The rule for a field (step 1) says what must hold, not what is dangerous** (`Snapshot::keeps_access`): an inherited field with no access written is proved, or passed over for one further out, only where its type is known to have been given nothing that changes an access. A feature that is not known or not worked
  out, and a file or a `lombok.config` that is not read, refuse by themselves. **Both ways:** `private` takes the field from a class below; `@FieldDefaults(level = PUBLIC)` or `PROTECTED` gives it to one of another package, so it is asked before the fields of another package are left out, and the field's uses are looked for in every package.
  A processor other than Lombok's writes files of its own and changes no written field, for the API lets it do no more: the premise of PROJ-06, unchanged. **The exception is not noticed:** a tool that rewrites written classes as Lombok does, and that `jfl` does not know.
- **Then the exact names,** as in S2 and S3: a builder's `x(…)` and `withX(…)` lead to the field `x`, `possible`.
- **Step 1 is done.** `@Value`'s getters and `@With`'s `withX` lead to their field. **Left out by it, each `possible` or refused:** `@NonFinal` and `@PackagePrivate` are not read, so a field that keeps its access is refused under `@Value` too, as is one under `@FieldDefaults` with no level or `PACKAGE`; a supertype written with
  its package (`extends q.P`) was followed by no proof before and is not now.
  - **What it costs where Lombok does not run:** `b.x` from another class, where Lombok makes `x` private, is `exact` in code that does not compile with Lombok. No other declaration is there to be meant.
  - **A miss:** of two names in one declaration (`int c, d`) the first is read as one with a value, so `withC` leads nowhere where the class makes its fields `final`.
  - **How `lombok-fields.txt` was made,** for another set of its kind: 45 programs from one seed, each of 2 to 4 classes in the packages `p` and `q`, three of four below an earlier one; on each class one of `@Value @NonFinal`, `@FieldDefaults` at every level, with and without `makeFinal`, `@Getter`, `@With`, `@Data` and none;
    fields `x`, `y`, `z` with every modifier, `@NonFinal` and `@PackagePrivate`; two outer classes with fields of the same names, whose inner classes extend the others and read all three; every twelfth program with `lombok.fieldDefaults.defaultPrivate = true`. Supertypes are imported, for a qualified one is followed by no proof. `CorpusBindings.java` recorded what javac binds.
- **Step 2 in two parts, each landing alone: first where a builder's calls lead, then the proofs in a type with one.** The first lifts no refusal, so no `exact` changes.
- **Step 2a, where a builder's calls lead, is done.** In `A.builder().x(1).build()`, `x` leads to the field or the record's component, `builder()`, `toBuilder()` and `build()` to the class, and `.build().getX()` goes on as on any value; the references of the field list the calls that set it. Each is `possible`.
  - **A chain is followed only through calls that are known** (`resolve::builders`): an unknown one ends it, and nothing behind that is led to. The syntax gives the calls before a name and how many arguments each has, 128 of them at most (the longest chain of the corpora has 64).
  - **A method that is written wins,** as Lombok adds none beside one of its name in the builder's class, whatever arguments it takes. The call leads to it, and the chain goes on where it gives the builder.
  - **Refused, each a case:** an argument but `toBuilder` and a literal `builderClassName`; `lombok.builder.className`; a prefix of the accessors; a second `@Builder` in the class; a builder's class that extends something; another library's `@Builder`; a field with `@Singular`, and one that may be called as its singular is.
  - **Left out:** a builder in a variable, `@SuperBuilder`, `@Singular`, `@Builder` on a constructor or a method, a class written as `Outer.Inner` before the dot, a bare `builder()` in a type nested in the class, which `@Builder` may have given anything (the second part).
    `Outer.Inner.builder()` is most of what the lombok corpus misses: 43 of its 45 calls on a builder that lead nowhere. Also `builder` itself in `A.<T>builder()`, though the calls behind it lead on; and nothing leads in or to a file with a syntax error (PROJ-12).
  - **Misses of a field:** `final int z[];`, and the first of two in one declaration, are read as fields with a value, so what sets them leads nowhere where they are `final`.
  - **Known to be wrong, only in code made for it:** a written method with a type variable called as the builder's class (`<ABuilder extends q.C> ABuilder x(int)`) is taken to give the builder. A class with `@Builder` below another with `@Builder`: javac refuses the call `builder()` as ambiguous, or the class; it leads to the class below.
  - **Result** (2026-12-29, `just precision lombok`): of 805 calls that set a field 96.40 % lead to it and are in its references, of 301 that start or end a chain 94.68 % lead to the class, none elsewhere; no other figure moves (`doc/bench/README.md`, with the cost). `references_complete` neither: a file that uses an annotation of Lombok's had already kept these fields' lists from being `complete`.
  - **Evidence:** `tests/definitions/lombok_builders.rs`, each case held against javac, and 40 random programs, `tests/fixtures/javac/builders.txt`: 2 to 4 classes and records with `@Builder` and its arguments beside the other annotations, builders' classes written in part, chains of 1 to 7 calls over several lines with comments, lambdas and other chains in them.
- **Refused, each a case:** `@Delegate`, `@FieldNameConstants`, `@UtilityClass`; an argument that is no literal; an escape in the header; another library's annotation of the name (`@Value`) beside Lombok's, as today.
- **Reuse considered:** PROJ-06's question and its table; IDX-68's reader and its rule for private fields.
- **Accept:** (step 1's evidence: `tests/definitions/lombok_fields.rs`, `accessors.rs`, `accessor_uses.rs`; its random programs are `tests/fixtures/javac/lombok-fields.txt`, 1,122 uses that javac binds with Lombok and without, each feature counted apart. A box is ticked when both steps have it.)
  - [ ] fixtures of its own for each annotation, argument and key, on classes, records, constructors and methods, with a class below in the same package and one of another; each held against javac with Lombok and without it
  - [ ] a case first for each wrong proof that lifting the refusal alone gives: an inherited field that `@Value` made private, a builder's field that hides an inherited one
  - [ ] random programs with these annotations, javac with and without Lombok: no wrong proof; planted faults, each caught by a named test
  - [ ] no wrong `exact` and no false `complete` under `just precision` on small, medium and lombok; the new proofs that javac judges by half read by hand
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** more `exact` in types with these annotations; more likely definitions.

#### PROJ-07: A proof goes on through a supertype of the JDK
- **Depends on:** PROJ-04, PREC-06, PREC-20, PROJ-01's S1, PROJ-08 (the first proof on a model, and the walk). **Model:** deep. **Size:** M. **Parallel with:** PROJ-02, PROJ-09.
- **Cites:** plan §2.1, §5.6, §5.8; ver §7; ADR 0014, ADR 0015, ADR 0047, ADR 0048, ADR 0049 (what is not checked about the build makes an answer likely). JLS 6.4.1, 6.5.2, 7.5.1, 8.2, 8.4.8, 9.4.1, 15.12.1.
- **Only with a current Gradle model** (the owner, 2026-12-29). Without one a hit stays likely, as before. For the compile task of the file that asks, each of them if it is in several, the model has to show:
  - no boot class path (`options.bootstrapClasspath`);
  - only compiler arguments from a list of those known to leave the JDK's classes alone; any other refuses (`--patch-module`, `--system`, `-Xbootclasspath`, `-extdirs`, `--upgrade-module-path`);
  - `--release`, or the version of the JDK that compiles where there is none, within the table's releases;
  - no JAR and no directory of classes on the class or module path with a `java/` directory. javac takes a type from there that the release lacks: any such type for release 8, and for 9 and later one of a
    package that the release has not at all (tried with javac 21, for 8 and 17; the JVM refuses to load such a class from its class path);
  - what the model does not say refuses. Whether its format can say each is asked of PROJ-01.
- **To verify at intake:** that an Android build sets the boot class path of its compile tasks, so that the model refuses it. No names of Android's API are downloaded.
- **To weigh at intake:** where the model names the JDK, its own API may be read in place of the table (PROJ-03's second step), which needs no union and sees a changed API too.
- **A draft is there:** the branch `lane-b-proj07` has 33 cases judged by javac and the goldens of the evidence values, which change once PROJ-08 has named its own.
- **Scope:** `walk_members` in `resolve.rs`, which ends at every supertype outside the view, goes on through one that is in PROJ-04's table when no name in it or above it is the one asked for. `prove.rs` keeps
  its rules. The JDK's member itself is no answer yet (PROJ-05).
- **Only a single-type import names the supertype,** by the rule of `denoted.rs`. Refused, since a class that the view cannot see may be meant:
  - **a bare name** (`Comparable`, `Runnable`): a library's or a generated class of the file's own package comes before `java.lang`'s;
  - **an import on demand** (`java.util.*`): the same class comes before it;
  - **a full name** (`java.util.AbstractList`): a class called `java` in the file's package hides the package (6.5.2). `denoted.rs` takes full names today; the walk does not. It costs next to nothing (six uses on medium).
- **Evidence of its own**, beside the model's, and the hit says each that it rests on: one never hides another.
- **A view file that is unread or broken** and has the type's file name refuses, as one that declares a package of the JDK's does.
- **What stays taken for granted:** ADR 0048's premise, and a JDK whose own files nobody altered, of a vendor that did not change the API. The words of a build file tell little: large's build patches `java.base`, only to
  strip an annotation, and small's patches a module of its own. The model's arguments tell it, and refuse the first.
- **Never `complete` because of the table, and never less `complete` than without it.** Two mechanisms:
  - each proof is tried without the table first, and only one that fails there is tried with it, when the table was asked at all, with a budget of its own;
  - what shapes a list (`may_use`, `implicit_uses`, `heirs`) is always asked without it. A list can be wrongly `complete` with no wrong hit in it: a method `getFirst` in a class that extends
    `AbstractList` is one that release 21's JDK may call by itself.
- **Lists of the JDK's members are in use already,** of what `Object`, `Enum` and `Record` have, made by PROJ-04. `Object`'s stays a proof without a model. **`Enum`'s and `Record`'s give none once PREC-26 is built** (the owner's decision in ADR 0049):
  a later JDK may add a member, so what rests on them is likely until the model shows the release, as with the table here.
- **Measured 2026-12-29, without a model** (so an upper bound now: only a file with a current one gains), **on the trial's table and not the one that ships: the figures of PROJ-04's table replace these** (a throwaway branch, table through 21, every use of the view's own declarations against javac; no wrong proof, no false `complete`, no proof lost). In the table full names were still taken; without them small's
  definitions gain the same 0.86:

  | proved, per cent | small, before | after | medium, before | after |
  |:--|--:|--:|--:|--:|
  | definitions | 60.11 | 60.97 | 71.16 | 74.53 |
  | references | 57.88 | 58.72 | 64.78 | 67.93 |
  | references of common methods | 30.72 | 31.94 | 25.88 | 30.27 |

  Lombok and large, definitions alone, by single-type imports only: 69.09 to 71.60 and, of 200,000 places drawn, 30.49 to 33.25. The whole JDK in place of the small interfaces would give 0.19 points more on small and
  0.47 on medium. The answers keep `complete` where they have it: 39.83 of the definitions and 85.91 of the lists on small, none on medium.
- **A release after the table's last refuses, with a test:** a proof could be wrong there, and `status` says at which release the table ends. The smallest case for this width, table cut at 17:
  a class with a static `description()` around one that implements `ToolProvider` and calls `description()`, which 19 gave the interface. `AbstractList` and `getFirst` (21) is the like for the whole JDK. The release
  comes from the model, never from a text in the build files.
- **Refused, each a case:** the three sorts of name above; a type that is not in the table; a name that is in it or above it; a supertype of the view that is not proved; a view that declares a package of
  the JDK's; the signs of Android (its plugin, an `AndroidManifest.xml`), a check on top of the model that never stands for it; a method that both a library superclass and an interface of the view declare, unless JLS 8.4.8's rule is written and tested. A class
  that names only an interface is asked `Object`'s names all the same.
- **Weighed, not now: a guard by date** that ends these proofs once the next JDK is out. With this width the exposure is small, answers that change on a date are a cost of their own, and early builds, a wrong clock and patches would pass it all the same.
- **Left for later: a bare `java.lang` name**, about 1.0 point on small and 1.5 on medium. It needs every JAR on the module's class path read (PROJ-08) and its generated sources known and fresh.
- **Reuse considered:** PROJ-04's table; PROJ-08's walk and `denoted.rs`'s names. The JDK's own model needs a JVM (ADR 0015).
- **Accept:**
  - [ ] without a model, or with one that is not current, no `exact` rests on the table; each line of what the model has to show refuses when it alone fails (tests)
  - [ ] the differential with javac, run at two releases at least for the cases whose members differ, and each refusal
  - [ ] with a table cut at 17, the hand cases that go wrong are never `complete`, neither the definition nor a list (test)
  - [ ] every definition and list that is `complete` without the table is so with it, answer by answer, on small
  - [ ] no wrong `exact` under `just precision` on the four sizes, with a model for each that can have one; the shares before and after
  - [ ] `status` names the table's last release; a hit's evidence in the envelope, `--json` and hover (goldens first)
  - [ ] references within plan §1.7's 300 ms p95 on medium; the table's memory, once for all views
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** more `exact`; `--json` schema (additive: an evidence value); memory.

#### PROJ-08: A proof goes on through a supertype in a third-party JAR
- **Depends on:** PROJ-01's S1, PROJ-03's first step. Not on PROJ-02: it needs a file's class path, not the modules' visibility. **Model:** deep. **Size:** M. **Parallel with:** PROJ-02, PROJ-09.
- **It brings the walk that PROJ-07 then uses,** in a commit of its own before the JARs (PROJ-07 comes after it since 2026-12-29): `walk_members` going on through a type outside the view whose names are known, by single-type imports alone, each proof tried without it
  first, and an evidence value of its own with its own premises. A JDK type above a library's refuses the proof, `Object` apart, whose names
  the resolver has, until PROJ-07 or the JDK that the model names is read (PROJ-03's second step). The chain that gives the gain on large ends at
  `Object` with no other JDK type in it.
- **Cites:** plan §2.1, §5.4, §5.7, §5.8; ver §7; ADR 0014, ADR 0015, ADR 0047, ADR 0048.
- **Scope:** the walk, for a type found on **the class path that a current model gives for the compile task of the file**, in its order and with its `--release`, which
  then replaces the union for the JDK too. Up to 37 points on large, 2 on medium, 5 on fineract after PROJ-06, 0.2 on small. **Medium may gain nothing:** a platform with snapshot versions is on nearly every module's path.
- **Named as its own evidence:** the hit says `project_model` and its `why`, in the fields that the standard layout had (protocol 1.6); `just precision` counts these proofs apart. **No answer is `complete` because of it.**
- **Tried on large, 2026-12-29,** with the rules for names that PROJ-07 lists and three JARs taken as seen by every module: definitions proved 32.9 to 62.1 %, references proved 25.2 (with no table at all) to 48.7 %, no wrong
  proof and no false `complete`; with two types' names taken out of the table the judge found 1,671 wrong proofs. **The gain rests on one test base in one repository,** and about 95 % of it is in test code.
- **Only with the model.** A JAR found in Gradle's cache without one only decides which likely definition is withheld (PROJ-11), never `exact` or
  `complete`: nothing says which version the module compiles with, or whether it sees the JAR. **Weighed again with the figures above and left so** (2026-12-29): that the version compiled with is in the cache
  fails in ordinary moments (a fresh clone, a cloud session, right after a version was raised) with nothing to tell it, and a proof would rest on what another project downloaded.
- **A JAR that a proof rests on is compared by digest**, with the one of the model's run: Gradle's cache names a JAR's directory by its SHA-1, and PROJ-01's script writes the digest of a JAR that lies elsewhere. The directory's name is what somebody wrote and no digest that we took: this card hashes the JAR itself either way, and checks the form of the name first.
- **That the model is current is checked for the answer at hand.** PROJ-01 looks in the background, some seconds to a minute before, which is enough for `status` and for no proof.
- **Tests the exception for imports** (ADR 0049, the owner, 2026-12-29): every import that is proved without a model is compared with the class path that the model gives for the importing file, on the four corpora of `just precision`, as a figure of its own.
  **If one is contradicted inside one build, imports become likely wherever there is no model**, as the layout is: the coordinator is told at once, with the case. Where there is a current model it decides imports too, either way.
- **With the first proof come** the hover's line, only where the missing thing is one that the model could give, and the sentence of the plugin's skill with the command (left here by PROJ-01).
- **What a JAR on the class path leads to besides its own class files, each refused or followed, with a case** (the review of `type_names`, 2026-12-30, tried with javac 21):
  a `Class-Path:` in its manifest, by which javac looks in another JAR too; a `.java` file in it, which gives javac the type when no `-sourcepath` is given.
- **A JAR that is refused is not an empty one:** nothing is known of it, so no type is said not to be there, and no proof goes past it.
- **Refused, each a case:** a model that is not current, or a source set for which it makes no claim (PROJ-01); a JAR that is missing, unreadable, over the caps or of another digest; a type that two entries of the
  class path hold with different members, a module of the build being an entry too; a supertype that is on no entry; a file in no compile task, or in two with different class paths; an interface of the view and a
  class of a library that declare the same method (the prototype took the library's, and was wrong).
- **A source set's output is known only if the task that made it claims something too:** its classes may be more than its sources say (an action added, a processor, a directory put into `classesDirs`). `PathEntry::is_known` takes any entry with a set and does not ask that set's task, so either the claim or the walk stops there. With a case.
- **Before the first proof, the cost of `rule` is measured:** the share of modules that it leaves without a claim on a build whose plugin manages the versions (`eachDependency`), and whether a version that a rule gives as one fixed version can count as known. PROJ-01's script has the reason under a name of its own and does not see what the rule asked for.
- **The members that a task's own processors generate** are in no source and in no JAR: a type that a processor writes or changes may have a member of the name that the walk looks for, or shadow a library's. A task with processors (`-proc:full`, or a processor path without `-proc:none`) is refused until this has its rule and its cases.
- **Module path:** Gradle gives `javac` the JARs that are modules on the module path and the rest on the class path. The model has one list; it is split here by each JAR's descriptor or `Automatic-Module-Name`, and a source set with a `module-info.java` is refused until that has its cases.
- **Left to PROJ-02:** the same package in another module's directory (5.6 points on large, 6.0 on small), and lists without the files that cannot see the target.
- **Reuse considered:** the trial of PROJ-07's walk, PROJ-03's `LibraryStore`, the envelope's `evidence` field.
- **Accept:**
  - [ ] the differential with javac on fixture builds: two source sets with two versions of one JAR, a test base in a JAR, and each refusal
  - [ ] a private field and a private member type of a library's class, each between the use and a member of that name in a type of the view above: no proof, as javac, which stops at the first (it says `report.access`, or binds the name in the enclosing class; tried 2026-12-30)
  - [ ] without a model, with JARs in Gradle's cache: no `exact` and no `complete` that rests on one (test)
  - [ ] a changed build file ends the proofs that rest on the old model, until the new one is there (test)
  - [ ] imports proved without a model against the model's class path, on the four corpora: how many were compared, how many contradicted, and what follows
  - [ ] no wrong `exact` on the corpus with a model, the shares before and after. `just precision` gives javac no library today, and what it cannot bind is not judged, so it needs the class path
    first. The corpus's Gradle builds run only in `bench.yml` or with the owner
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** more `exact` where there is a model; `--json` schema (additive: the evidence's name).

#### PROJ-12: What Lombok adds, and proofs, in the intact parts of a file with a syntax error
- **Depends on:** PROJ-10. **Model:** deep. **Size:** M. **Parallel with:** PROJ-03, PROJ-04.
- **Cites:** plan §2.1, §2.5, §4.4, §5.6; ver §7; ADR 0014, ADR 0045.
- **Why:** an agent asks in the middle of its edits, when a file often does not parse. One error anywhere in it takes away every lead to a member that Lombok adds, and every proof, in the methods that are whole too.
- **It holds for both files,** each by itself (tried 2026-12-29 with one broken method beside whole ones):
  - **the file that asks:** no name of it has scope facts (`Part::of` gives no part, and `scopes.rs` takes no tree with an error), so a call of `getTotal()` or in a builder's chain leads nowhere, and a call of a method of the same class, proved in a whole file, is only `possible`. The references of a field do not list the calls in such a file, and count it as not checked;
  - **the file that declares:** what Lombok gave its types is not known (`processors::added_members`), since the error may have taken an annotation, so nothing leads there from whole files either, and its fields' references list no such call.
- **What has to hold to keep the leads of the intact parts:**
  - **where the error ends is known without trusting the parser's recovery.** A brace that is missing moves every method after it into another, and the parser puts it where it likes. So a member counts as intact only where its own braces, and those of all around it, are paired by a reading of the text that knows comments and literals, and no error or missing token lies in it;
  - **the file that declares:** the package, the imports, the headers of the type and of those around it, and all its members but for the bodies of methods have no error; then an error inside a body takes no annotation;
  - **the file that asks:** the member that holds the name is intact, and so are the headers and fields around it, for a field that is lost would let the name mean one further out;
  - **the change is in leads first,** which are `possible`: the proofs need the same conditions and an argument of their own, for a wrong `exact` is never right (ADR 0014). `complete` stays withdrawn while any file has an error.
- **At intake:** whether the last whole reading of the file can answer for the parts that did not change, which needs no reading of a broken text; and how much of a real edit is broken inside one body.
- **Reuse considered:** `jfl_application::part`, which already leaves whole members out of a parse and is held against the whole file; tree-sitter's error nodes, for where the errors are and never for where they end.
- **Accept:**
  - [ ] cases for each file and each place of an error: in a body, a header, an annotation, an import, a brace missing or one too many; a lead only in the intact parts
  - [ ] random programs with one token removed or added: no lead that the whole program does not have, and no new `exact`; planted faults, each caught by a named test
  - [ ] how many leads and proofs come back, over files of the lombok corpus broken in one body
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** LSP capabilities (definition, hover, references) while a file does not parse.

#### PROJ-11: A likely definition is withheld where a cached JAR has the name
- **Depends on:** PREC-18; PREC-19 for its last measurement. **Model:** deep. **Size:** M. **Parallel with:** PROJ-01.
- **Cites:** plan §2.5, §5.7, §5.8, §11; ADR 0014, ADR 0045, ADR 0047.
- **Why:** the check of PREC-18 leaves 1,482 of 36,618 likely definitions of large wrong. Where the type above is in a JAR of Gradle's cache, its names tell which.
- **Scope:** for a likely definition with a type outside the index above, the JARs of the local cache are asked for that type and for its parents:
  - **a cached version of one of them has the name:** the view's candidates are withheld. LSP has no place for a label;
  - **every one of them is read, and no cached version has the name:** they are sent, as today;
  - **one of them is in no cached JAR:** they are sent, by PREC-18's rule.
- **Never `exact` and never `complete`** (ADR 0047): the version that the module compiles with need not be in the cache (a fresh clone, a cloud session, right after a version was raised),
  and nothing says so when it is missing. A proof by a library waits for the project model (PROJ-08).
- **Measured on large, 2026-12-29,** with one version of three JARs, before PREC-18's check; likely definitions with an unread type above:

  | | right | wrong |
  |:--|--:|--:|
  | a JAR has the name: withheld | 78 | 2,751 |
  | all is read and none has it: sent | 9,485 | 0 |
  | something above is in no JAR: sent | 3,168 | 0 |

  With no JAR in the cache the last row is all of them: 12,731 right and 2,751 wrong. PREC-18 withholds 1,304 of the wrong ones; withholding the whole row costs too many right ones (its card).
- **Built, and measured again on 2026-12-29** (`doc/bench/README.md`, "Likely definitions and the cached JARs"): on large, with those three JARs, wrong likely definitions go from 1,482 of 36,618
  (4.05 %) to 35 of 35,102 (0.10 %), and 69 right ones are withheld. **The gain rests on one test base in one repository**, by four methods, so it says little about others.
- **Two ports** (coordinator, 2026-12-29). `LibraryFiles`, in `jfl-adapter-fs`: lists the JARs below a cache's root and opens one, through no link below the root (`beneath.rs`), as something that
  can only be read at a position. `LibraryIndexer`, in `jfl-adapter-classfile`: takes that and gives packages, names and supertypes. It is given no path, so it follows none and logs none.
  No new grant; `jfl-adapter-classfile`'s unused `fs` grant stays until PROJ-03's second step decides.
- **Reuse considered,** from the crates' manifests and sources, 2026-12-29:

  | | for | against | |
  |:--|:--|:--|:--|
  | `rawzip` 0.5.3 (MIT, 2026-11-21) | no dependency, `forbid(unsafe_code)`, reads at positions into a buffer of the caller's, allocates nothing for an entry, ZIP64, has a fuzz target | 0.x; leaves entry counts, ratios and overlaps to the caller | **taken** |
  | `miniz_oxide` 0.9.1 (MIT, Zlib or Apache-2.0) | `forbid(unsafe_code)`, writes into a slice of fixed length; brings `adler2` alone | | **taken** |
  | `zip` 9.10 | known | six dependencies always, and `deflate` brings an encoder; its options have no limit on entries | left |
  | `noak` 0.7.0 (MIT or Apache-2.0, 2026-07-10) | reads members and attributes only when asked | `unsafe` where it decodes the names of a hostile file; about 2,400 lines of reader for what we need in some 150 | left |
  | `cafebabe` 0.9.0 (0BSD) | `forbid(unsafe_code)` | reads every attribute, and one that is broken fails the class; its fix is unreleased and needs a git pin | left to PROJ-03 |

  The names and supertypes of a class file are read by our own code, which steps over attributes by their length. kmp-lsp's and ktlsp's readers of Gradle's cache for its layout; the name of a type is looked for by its import, as the proofs do.
- **The reader's plan** (2026-12-29, by reading; the figures marked ~ are estimates from 22 JARs, none is of the product):
  - **Where:** `caches/modules-2/files-2.1` under `GRADLE_USER_HOME`, else `~/.gradle`, and `~/.m2/repository`. Composition reads the two variables, and the launcher's allowlist passes them on.
    A repository's own files never name a directory: another place is an entry in the user's configuration. Not read at first: Maven's `settings.xml`, Gradle's read-only cache, `*-sources.jar`.
  - **What:** first the central directory of each JAR, for the packages it has. Then, of the JARs that have the package, the class files of the types asked for and of their parents: the names of
    members that are not private, package-private ones too, and the supertypes. All versions of a multi-release class together, all cached versions of a library together.
  - **When:** in the background after a view has settled, for the library types that an import names and a type of the view has as a supertype, and again when a commit is switched or a build file changed.
    **Never on the request path:** a request looks once in a table in memory, in which each type asked for has the names of all above it: the run walks them, and a request does not. All of the run that
    takes longer with more JARs or names is a job on the blocking pool. Until the table is there, and for what it does not know, PREC-18's rule holds. No timer and no watch on the cache.
    So a build that fetches a new version, with no build file or commit changed, starts no run: the next such change does, or a restart.
    **A run that panics** is counted in `status` (`failed_runs`) and leaves the table as it was; the next change of a commit or a build file runs again, with the views that the failed one was for.
    **The caches are those of the environment that the daemon was started with**, so of the client that came first: a client with another `GRADLE_USER_HOME` gets that one's.
  - **Bounds:** each JAR and class file is hostile input (plan §11). Caps on the central directory's size and its entries, on a class file's size and its ratio, and on a name's length (1 KB).
    What is kept, read and opened, and gone over for the table is counted and not timed, for each JAR and for the whole run (`RunCaps`): 16 and 64 MB of names, each with 64 bytes for what is around it, 256 MB and 2 GB of bytes, 100,000
    steps for a type and 10 million in all; and 50,000 types, of which one JAR may add 10,000 as supertypes. A run over its caps leaves out what comes after. **A JAR over its share is unread**, and the types that it may have are not
    known whole. **It can cost others too, in two ways**, and what is lost falls back to PREC-18's rule: one with more than its share in packages alone may have any type, so no type is known whole (names found still withhold); and
    some hundred types of the view above hostile ones can use up the steps of the run, so those later by name are not in the table. The places for types were a third way until each JAR had a cap of its own on them. In the 22 JARs the largest are 5,104 entries, 1.1 MB for a class file and a ratio of 12, so 200,000, 4 MB and 100 leave room. Nothing is extracted and no entry's name becomes a path; the
    cache's root may be a link, what is below it may not. What is over a cap or broken counts as not read, is counted in `status`, and ends nothing else. What a crafted cache can do is
    withhold a likely definition or leave a wrong one, take a blocking thread until a cap ends the run, and memory: five JARs made to stay just under their share took the daemon from 9 to 155 MB, in 2.1 s. **2 GB:** what large asks for reads 454 MB in the stand-in of 1,237 JARs (below) and 5 MB in its three, most of the first the directories read again for each step up. 36 JARs made to use it all, 144 MB on disk, hold one blocking thread for 50 to 60 s on a busy
    machine and again after each commit switched, with 78 MB at the peak and no request over 0.03 s; with 8 GB it was 163 s. What nothing asks for any more is let go after a run.
    **What the last run kept is charged to the next one:** after a commit that goes from libraries near the 64 MB to others, the new ones may be unread and the run `cut`, though they alone would fit; the run after that reads them. Large keeps ~0.2 MB.
  - **One JAR whose directory cannot be read, or one link, anywhere in a cache** leaves no type known whole, for it may have a version of any. Then "none has the name" is never reached, and PREC-18's rule holds there; a name that is found still withholds. Empty
    `.jar` files are not rare in `~/.m2`. How often this is so on a real cache is for the next field test: `status` has `unread_jars`, `passed_over` and `whole_types` for it.
  - **Kept in memory alone,** shared by all views: per JAR its packages, by path, size and time of change; per type its names and supertypes. A daemon that starts reads them again (the cost is below), so there is
    no store and no format. The store, by the content's checksum, comes with PROJ-08, for the JARs that a proof rests on: a checksum reads every JAR whole, ~2 GB on large.
  - **The cost on large:** its build lists 1,237 components, and its types have about 560 library types above them by an import. That is ~100 MB of central directories once, ~0.2 MB of names for
    those types (174 bytes each in the trial, parents and further versions beside it), and later only what is new. A cache shared with other projects holds more.
  - **Measured** with the product's reader, 2026-12-29, on a stand-in of 1,237 JARs (22 JARs repeated), files in memory, a busy machine with 4 CPUs, one thread:

    | | time |
    |:--|--:|
    | the walk | 0.03 s |
    | and every central directory | 0.11 to 0.17 s |
    | and the names of 10,360 classes | 0.35 to 0.50 s |
    | and of 41,383 | 1.05 to 1.5 s |
    | every class (827,096) | 20.5 s |

    Taken before the bounds were counted. The run on large with the three JARs took 16 ms on the final code. The peak is 3 MB, 9.5 MB with every class. So every central directory is read, and only the classes asked for. **Not measured:** a cold disk, and large's own JARs.
  - **Checked against `javap`:** the 14,690 types of the 22 JARs, 108,279 names and supertypes, none differs and none is unread.
- **A library's parent of the JDK's** other than `Object` is not read here: such a type counts as "in no cached JAR" for the JDK's part, until PROJ-04 or PROJ-03's second step.
- **Which place is asked** (`resolve/library.rs`): from the call outwards, each class around it with what is above it, then the single static imports, then those on demand. The first that has the
  name ends the search, as the scope rules do. A field declared nearer hides the ones above; a method does not, since the one above may be an overload.
- **What it costs:** a class that declares a method that a library type above has too, an override or an overload, has a call of it withheld, though the scope rules find it: all 7 of small's, by overloads. **Not where the call passes nothing** and the class, or a class above
  it, has a method that takes nothing: a library's above it would be overridden or hidden (JLS 8.4.8). For a class around the call that holds only while every class further in is known to lack the name: one that extends the library's type
  itself has the library's method, whatever the class around overrides, and an anonymous or a local class is not known. An interface's default method is not enough either, for a class's comes before it. Parameter counts in the table would bring more back; not taken.
- **Still wrong, with a JAR and without** (the second review, 2026-12-29; not new): `super.m()` in a method that overrides `m`, with a parent outside the view, offers the class's own `m`, which can never be meant. So do `new A().m()` and
  `t.m()` for `T extends A`; and, with no JAR of it known, a call in an anonymous or a local class that extends a library's type, for the method of the class around it.
- **It is no part of a generation:** no proof and no `complete` can see the table (it is an argument of `may_fit` alone), so the views' model has nothing to say about it.
- **Accept:**
  - [x] golden first: the three cases over LSP, and two cached versions of which one has the name
  - [x] no answer is `exact` or `complete` because of a cached JAR (test)
  - [x] contract suites of `LibraryFiles` and `LibraryIndexer` green for fake and adapter; a link below the root is not followed, whether it is a file or a directory, and one changed before the open is refused
  - [x] property tests: arbitrary bytes and altered JARs never panic and stay within the caps; a zip bomb, a lying length and entries that overlap are refused. The fuzz target is on REL-03's list
  - [ ] wrong and right likely definitions on large with the libraries of PREC-19, before and after; no fall of `definitions_answered` beyond its allowance on small and lombok. Done with the three JARs
    and small's and lombok's (no fall: 77.5 and 80.8 % both times); open until PREC-19 pins the libraries
  - [x] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** LSP capabilities (definition) and hover's status line, where Gradle's cache is there.

#### PROJ-09: Generated sources found on disk, possibly stale, never a proof
- **Depends on:** IDX-52, PREC-01. **Model:** deep. **Size:** M. **Parallel with:** PROJ-08.
- **Cites:** plan §2.1, §4.2, §5.7; ADR 0014, ADR 0043, ADR 0045, ADR 0047.
- **Why:** after a build the worktree holds what its generators wrote, in directories Git ignores. On fineract 787 files import such types, and about 94,000 names in them bind to nothing
  without them. An agent asks where such a type is, and gets no answer.
- **Scope:** `.java` files below a build's generated-source directories are read as **additional files**, apart from the view's: by Gradle's default
  places (`build/generated/`), and by the roots the project model names once there is one. A place in them is sent as `possible`, or as a likely
  definition, **named as generated and possibly stale**: the last build wrote it, perhaps on another branch.
- **What it never does** (ADR 0043: `complete` covers the files Git shows): no `exact`, in such a file or through one; no change to `complete`, which neither waits for these files
  nor is given because of them; no change to the counts of the view's own files. A generated type never proves by its absence either. IDX-52's statement and guard stay as they are.
- **Bounded:** a file and byte limit of its own, indexed after the view's files, never holding up a view; a nested worktree's are not read; no link is followed.
- **At intake:** whether they are read by default or by a setting; how a list ranks them (after the view's, to begin with); freshness (a build rewrites thousands at once).
- **Reuse considered:** the scanner and the summaries as they are. ADR 0043 rejected reading them **for `complete`**, for being stale; this reads them for places only.
- **Accept:**
  - [ ] a fixture with a generated mapper: the definition of its type is found and named as generated; the same envelope but for that with the directory absent
  - [ ] a stale generated file that calls a removed method makes nothing `exact` and changes no `complete` (test)
  - [ ] the completeness oracle passes with and without generated directories
  - [ ] index time and memory of a built checkout, before and after
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** `possible` and likely definitions in a built worktree; `--json` schema (additive: generated).

### Lane SEM: M4, resolver and semantic diagnostics

#### SEM-09: Spike: more `exact` in references from the source-only resolver
- **Not needed** (the owner, 2026-12-23, ADR 0044): lane PREC answers the question by building it, before the CLI. PREC-05 is
  the written receiver, and PREC-02 the comparison with javac. The card stays for the record.
- **Cites:** plan §1.7, §2.1, §5.6; ver §7; ADR 0014, ADR 0042.
- The question (DEC-06, the owner, 2026-12-22): how many more references can the resolver there is (`jfl-lang-java`,
  source only) prove when the receiver's type is written in the source, as a field's, parameter's or local's is? It
  does not pull SEM-03 ahead: M3 and M4 keep their order.
- **Reuse considered:** the existing resolver and the javac differential of its tests; nothing new.
- **Accept:**
  - [ ] on the corpus (small and medium), the share of `exact` references before and after, by form of receiver
  - [ ] every new `exact` checked against javac, with no wrong one; what cannot be proved stays `possible` with its reason
  - [ ] references still within plan §1.7's p95, measured
  - [ ] a recommendation in `doc/eval/`: land it as a task of its own, or leave it to SEM-01, and what SEM-01 should take from it
- **Impact:** none (a spike).

#### SEM-01: Resolver core per DEC-04
- **Depends on:** PROJ-05, DEC-04. **Model:** deep. **Size:** L. **Parallel with:** SEM-04.
- **Cites:** plan §5.4, §5.6, §6.1, §10.4; ADR 0014; DEC-04's ADR.
- The resolver DEC-04 chose (our own grows in `jfl-lang-java` behind the `NameResolver` port,
  plan §5.6, decided 2026-12-21 on IDX-17: scopes, imports, type hierarchy, member lookup,
  overload selection, expression types for receivers on fields, parameters, locals and chains)
  over summaries and library APIs, at a pinned generation. It starts from lane PREC's rules (`resolve/prove.rs`): static calls,
  the same package and receivers with a written type are proved by then where the whole hierarchy is in the view, so its gain
  is where it is not, and chains and generics. A new crate, if one is needed, takes
  its `members`, policy and edges in this commit. Results carry their evidence. If DEC-04 picks
  the javac-attributed arm, this task consumes SEM-04's worker and lands after it; the orchestrator
  re-orders the two.
- **Reuse considered:** whatever DEC-04 picks from E2's reused candidates (`ktcore`, `kmp-lsp`,
  scip-java's plugin); `salsa` only if invalidation proves hard (exact pin, behind our own trait).
- **Accept:**
  - [ ] the resolution corpus's static-call, field, parameter, chain, overload, inheritance and generics cases resolve as expected
  - [ ] an unsupported construct yields `possible` with its reason, never a guess (tests per construct)
  - [ ] the reads a resolution records meet plan §5.4's conditions: a new same-package type, a new type in an on-demand-imported package that collides with a resolved name, and an added Lombok annotation on a read declaration each change the dependent's `SemanticKey` (tests)
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** dependency graph (new crate if our own).

#### SEM-02: Resolver: inferred receivers and generated members
- **Depends on:** SEM-01. **Model:** deep. **Size:** L. **Parallel with:** SEM-05.
- **Cites:** plan §3.3, §5.6; ver §7.1.
- `var`, lambdas (target typing), streams, method references, and members generated by Lombok (what PROJ-06
  refuses without a version) and MapStruct (from the processors in the project model, marked as generated); what stays unproved
  falls to `possible` with its reason.
- **Accept:**
  - [ ] the corpus's `var`, lambda, stream, method-reference and Lombok cases resolve or fall to `possible` exactly as their expected files say
  - [ ] the per-construct coverage on the corpus is reported by `jfl-oracle` and committed in `doc/eval/sem-coverage.md`
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** none (internal).

#### SEM-03: Exact answers in the envelope; envelope-honesty mutants
- **Depends on:** SEM-02. **Model:** deep. **Size:** M. **Parallel with:** SEM-05.
- **Cites:** plan §2.1, §2.2; ver §7.3; ADR 0014.
- Its place is after M3, not pulled ahead (DEC-06, 2026-12-22, ADR 0042). What needs no project model is lane PREC's, before
  the CLI (ADR 0044): this card adds what SEM-01 and SEM-02 prove. REL-01's outgoing calls wait for it.
- Queries use resolver evidence for `exact` (definition, references, implementation edges, hover
  status); the curated envelope-honesty mutants of ver §7.3 (flip a scoping rule, drop an import,
  treat an unindexed module as indexed, ignore a deadline), each with the named test that must
  fail, run in `integration-tests`.
- The list sizes of LSP answers re-measured (`just bench-queries small`, LSP-03's rows in
  `doc/bench/README.md`): before lane PREC nearly every reference is `possible`, so the token cost
  DEC-06 weighed (LSP-03's Done) is the pre-resolver one; the new numbers go to the owner in case
  they reopen DEC-06 (orchestrator, 2026-12-21, from LSP-07). They include the `exact` lists'
  sizes, which are never cut (tens of thousands of tokens there reopen DEC-06), and how often the
  default limit of 50 still cuts `possible` (the bench's "default" row).
- **Accept:**
  - [ ] each curated mutant, applied, makes its named test fail; unapplied, the suite is green
  - [ ] LSP-03's list-size rows and LSP-07's limit rows re-measured in `doc/bench/README.md`, before and after: the `exact` sizes, and how many answers the default limit still cuts
  - [ ] the completeness oracle still passes with the resolver on
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** none (internal).

#### SEM-04: `javac` worker (our own, scip-java plugin) and pool
- **Depends on:** PROJ-02, DEC-05. **Model:** deep. **Size:** L. **Parallel with:** SEM-01.
- **Cites:** plan §3.1, §3.3, §3.4, §5.4, §14; ver §5, §6.4; ADR 0036.
- `java/javac-worker/` hardened from EVAL-10's spike, our own code (one javac context kept warm,
  the fresh-compiler fallback, body blanking of dependency sources if EVAL-10 kept it, class
  folders from earlier builds, `-proc:none -implicit:none` with processors opt-in per repository
  and measured, `-sourcepath`, scip-java's plugin for attribution, length-prefixed JSON over stdin
  and stdout, cancellation), tested on JDK 17, 21 and 25 in CI, and `Compiler`
  port; `jfl-adapter-javac`: a pool per `EnvironmentKey` through `jfl-process`'s long-lived mode,
  lazy spawn, idle eviction, a cap with LRU eviction, restart on crash with backoff, version-tagged
  jobs. An ADR (reserved number) decides how the worker is built and launched (source-file launch or
  a prebuilt jar). The `compiler` contract suite.
- **Reuse considered:** our own worker and scip-java's plugin (ADR 0036); ECJ kept only as E3's
  comparison arm.
- **Accept:**
  - [ ] contract suite green for the scripted fake and the real worker (pinned JDK); a broken fake fails it
  - [ ] killing a worker mid-compile restarts it and the next job succeeds (integration test)
  - [ ] the pool never exceeds its cap (test on fake clock); a `proptest-state-machine` test of the pool (spawn, evict, crash, restart) against a reference machine
  - [ ] the worker's tests pass on JDK 17, 21 and 25, the forced reuse failure falling back to a fresh compiler
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** new adapter; Java source in the repository.

#### SEM-05: Semantic diagnostics, processors and `jfl diag`
- **Depends on:** SEM-04, LSP-04. **Model:** deep. **Size:** L. **Parallel with:** SEM-02, SEM-03, SEM-08.
- **Cites:** plan §3.2, §3.3, §7.3; ADR 0015, ADR 0032 (amended 2026-11-17).
- `javac` results through the diagnostics coordinator (the model and driver of LSP-04 cover them;
  extend the driver if the coordinator's inputs change), generated-source roots added, errors on
  processor-generated members suppressed and marked in hover, no semantic diagnostics without a
  classpath (and `status` says why), `jfl diag <file>` waiting for the current version with a
  deadline.
- **Reuse considered:** scip-java's plugin and our own worker (ADR 0036); IntelliJ's processor
  discovery as an idea.
- **Accept:**
  - [ ] the Lombok and MapStruct fixtures produce zero errors with generated sources missing; a real type error in the same files is reported
  - [ ] on the fineract corpus (BENCH-06), semantic diagnostics report no error on a Lombok-generated or MapStruct-generated member with generated sources missing (a `bench.yml` or `(owner)` run; counts only in the report)
  - [ ] `conformance-replay` still green for `diagnostics`
  - [ ] `jfl diag` e2e and golden, including its deadline path
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** LSP capabilities; CLI.

#### SEM-06: SCIP differential gates
- **Depends on:** SEM-03, EVAL-08. **Model:** deep. **Size:** M. **Parallel with:** none.
- **Cites:** plan §10.4; ver §7.1.
- Wire `jfl-oracle` (with `scip-java` as the oracle) to the built `jfl` over the golden corpus in
  the gate and over the real-corpus cases (BENCH-05) in `bench.yml` (precision, coverage per
  construct, envelope recall), with thresholds from DEC-04 for the corpus, and an owner runbook
  for the target repository (`doc/eval/sem-gates.md`).
- **Accept:**
  - [ ] the corpus differential runs in `integration-tests` with precision ≥ 99.5 % and zero recall misses when `complete=true`; a planted wrong `exact` fails it
  - [ ] (owner) the target-repository run; aggregates in `doc/eval/sem-gates.md`
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** none.

#### SEM-08: SCIP baseline import (M6 folded in)
- **Depends on:** SEM-06. **Model:** deep. **Size:** M. **Parallel with:** SEM-05.
- **Cites:** plan §10.4, §10.6; ver §7.1; ADR 0009, ADR 0036.
- If DEC-04 keeps it: import a SCIP index produced by `scip-java` outside the request path as a
  per-commit baseline the resolver falls back on, with its staleness against the view tracked per
  file; `exact` evidence names the baseline; `status` shows its commit and coverage. If DEC-04
  drops it, this card is marked dropped here and SEM-07 no longer depends on it.
- **Reuse considered:** the `scip` crate 0.10 (its `protobuf` =3.7.2 pin; types generated with
  `prost` from `scip.proto` are the runner-up if the pin conflicts).
- **Accept:**
  - [ ] a baseline on the fixture projects raises coverage on the constructs DEC-04 named, with precision unchanged (oracle run)
  - [ ] a file changed since the baseline's commit never gets an `exact` answer from it (test)
  - [ ] goldens with baseline evidence; the completeness oracle and the SCIP differential pass with the baseline on
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** cache format (baseline); `--json` schema (additive).

#### SEM-07: ⛳ M4 gate
- **Depends on:** SEM-05, SEM-06, SEM-08, BENCH-05 (the owner, 2026-12-23). **Model:** standard. **Size:** M. **Parallel with:** none.
- **Cites:** plan §10.4; ver §7, §11.
- `doc/eval/m4.md` with each gate item and its evidence (SEM-08's baseline included if DEC-04 kept
  it): precision, coverage per construct,
  envelope recall, zero false errors on a clean checkout, diagnostics p95 within E3's budget.
- **Accept:**
  - [ ] every automatable item has a passing test or committed measurement named in `doc/eval/m4.md`
  - [ ] (owner) precision, coverage and recall on the target repository meet plan §10.4
  - [ ] (owner) zero false errors on a clean checkout of the target repository; p95 within budget
  - [ ] (owner) the E0 task subset run (a rerun if E0 has run by then, EVAL-04); aggregates in `doc/eval/m4.md`
  - [ ] BENCH-05's real-corpus cases, at least 300 checked by SCIP, hold: each expected symbol or `possible` reason, and no wrong `exact` (moved from M1's gate, LSP-06, by the owner, 2026-12-23)
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects
- **Impact:** none.

### Lane REL: M5, outgoing calls, hardening and release

#### REL-01: Outgoing calls: `outgoingCalls` and `jfl calls --outgoing`
- **Depends on:** IDX-35 (incoming calls, split from this card on 2026-12-22, DEC-06), SEM-03 (what a call binds to
  needs the resolver). **Model:** standard. **Size:** M. **Parallel with:** SEM-05, REL-03.
- **Cites:** plan §2.2, §2.4, §2.5; ADR 0042.
- Outgoing calls from the call sites in a declaration's body, with virtual-dispatch targets listed and
  marked, in place of IDX-35's refusal. Transcripts and goldens.
- **Accept:**
  - [ ] a transcript for `outgoingCalls`; dispatch marking on an interface with two implementations
  - [ ] `jfl calls --outgoing` e2e and golden; no call site of the body left out without a reason
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** LSP capabilities; CLI.

#### REL-02: Resource limits and watcher recovery
- **Depends on:** SEM-07. **Model:** deep. **Size:** L. **Parallel with:** REL-03.
- **Cites:** plan §5.9, §12; fnd §4.4, §5.
- Every limit of plan §5.9 as a named constant with its reason, measured values from benchmarks,
  counted refusals and backpressure shown in `jfl status`; watcher overflow and loss trigger a
  rescan (move to `notify` 9 if final, for its rescan events and `update_paths`); automate
  `ARCH-log-event-name` in the architecture test's source scan (fnd §3.3).
- **Decided (orchestrator, LSP-01 review):** never call `lsp_server::Message::write` or `read`, nor
  `Connection::stdio`, `connect` or `listen`: they pass each message's text to `log::debug!`, so a
  `log` bridged into `tracing` at DEBUG would log source text (fnd §5); the root `clippy.toml`
  denies them in every crate, and frames go through `jfl-protocol`. If `log` is bridged
  (`tracing-subscriber`'s default `tracing-log` feature does it), keep the `lsp_server` target below
  DEBUG. Check the subscriber's filter does.
- **Reuse considered:** `notify` 9's rescan events; turborepo's cookie file; `dylint` only if the
  log-name rule needs name resolution.
- **Accept:**
  - [ ] a test per limit showing the refusal or backpressure and its `status` field
  - [ ] a simulated watcher overflow leads to a rescan and correct answers (integration test)
  - [ ] `ARCH-log-event-name` fails its negative fixture
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** config (limits); `--json` schema (additive status fields).

#### REL-03: Fuzz lane
- **Depends on:** SEM-07. **Model:** standard. **Size:** M. **Parallel with:** REL-01, REL-02.
- **Cites:** ver §8; fnd §7.1, §8.
- `fuzz/` (own workspace, `jfl-fuzz`, the nightly and cargo-fuzz pinned by mise), targets of ver
  §8 and `jfl-adapter-classfile`'s `JarIndexer` (PROJ-11: a JAR's directory, an entry, a class file), seed corpora from the
  fixtures and the bench corpus, `just fuzz`, `fuzz.yml` (nightly),
  `ARCH-fuzz-crate` rows.
- **Reuse considered:** cargo-fuzz with `arbitrary`; afl.rs weighed; Kani, loom or shuttle only
  where a component shows the need.
- **Accept:**
  - [ ] each target runs for its budget locally without a crash; a planted panic is found and reproduced with `--reproduce`
  - [ ] `fuzz.yml` green on dispatch
- **Impact:** none (tooling).

#### REL-04: Crash and restart soak
- **Depends on:** REL-02. **Model:** deep. **Size:** M. **Parallel with:** REL-05.
- **Cites:** plan §5.2, §7.2; ver §6, §12.
- A soak harness (`just soak`, owner-run for long durations, a short budget in CI): 10
  worktrees, proxies issuing queries and edits, the daemon and javac workers killed at random
  (seeded), checking that every answer is consistent with the files at its generation, no ghost
  buffers, no leaked processes, sockets or locks.
- **Reuse considered:** `proptest-state-machine` and shuttle weighed for the soak's scheduling; the
  soak drives real processes, so it is ours.
- **Accept:**
  - [ ] the short soak passes in the gate's budget; a planted ghost-buffer defect fails it
  - [ ] (owner) a long soak (hours) on the owner's machine with its report in `doc/eval/soak.md`
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** none.

#### REL-05: Full mutation lane and budget ratchet
- **Depends on:** REL-02. **Model:** standard. **Size:** M. **Parallel with:** REL-04.
- **Cites:** ver §9, §10; fnd §7.1; plan §1.7; ADR 0031.
- `just mutation` (cargo-mutants over the scope of ver §9, sharded), `mutation.yml` (weekly), the
  first survivor triage in `doc/mutation-baseline.md`; the benchmarks have run since BENCH-02, so
  this task re-measures the plan §1.7 budgets on the reference machine, ratchets the ones measured
  better (owner approves) and writes `doc/performance.md`.
- **Reuse considered:** cargo-mutants (`--shard`); the BENCH harness and history.
- **Accept:**
  - [ ] a mutation run completes and its survivors are triaged
  - [ ] `doc/performance.md` records every plan §1.7 row with its measurement, machine and corpus
- **Impact:** none (tooling).

#### REL-06: ⛳ Release workflow and release preview
- **Depends on:** REL-01, REL-03, REL-04, REL-05. **Model:** standard. **Size:** M. **Parallel with:** none.
- **Cites:** plan §2.6, §10.5; fnd §7.1, §7.4; ADR 0030.
- dist (pinned by mise) generates `release.yml` (tag `v*` or dispatch with dry run): archives for
  the three targets of ADR 0006, `SHA256SUMS`, a CycloneDX SBOM (dist's support confirmed, or
  `cargo-cyclonedx`), GitHub artifact attestations, `cargo-auditable`, third-party notices, a draft
  release; release-plz prepares versions and `CHANGELOG.md` and tags; `just release-check` (package,
  extract, smoke the archive with no Java or Node on `PATH`); `doc/release.md`; `CHANGELOG.md` for
  the preview.
- **Reuse considered:** dist and release-plz (with git-cliff and cargo-semver-checks inside);
  `cargo-release` the manual alternative.
- **Profile-guided optimisation of tree-sitter and the grammar** (IDX-33): measure its wall time on the release runners, and adopt it only if it is clearly worth the pipeline.
- **Accept:**
  - [ ] every archive carries `crates/jfl-lang-java/jdk/NOTICE`, since the binary has the table of the JDK's names in it (PROJ-04)
  - [ ] a dry-run release on dispatch produces every artefact and passes `release-check` on each target
  - [ ] (owner) the final E0 run at 10 concurrent worktrees against both baselines; aggregates in `doc/eval/m5.md`
  - [ ] (owner) tag pushed and the draft release published
  - [ ] runs on the bench corpus (small at least, `just bench`) and reports the metrics it affects; its correctness tests also run against the real-corpus cases that apply (BENCH-05)
- **Impact:** distribution.

### Lane DEP: pinned-dependency follow-ups

Cards that undo a temporary pin once upstream releases what we need, and Dependabot's bumps
re-made as signed task commits (fnd §7.4: the bot's pull request is never merged). The
orchestrator checks pinned git dependencies for a release at every ⛳ checkpoint
([`sdlc.md`](sdlc.md) §6) and dispatches the card when its trigger holds.

#### DEP-01: Switch cafebabe from the git pin to the first release with the 2026-11-13 hostile-input fix
- **Depends on:** PROJ-03. **Trigger:** a `cafebabe` release newer than 0.9.x on crates.io whose
  source contains the commit PROJ-03 pinned (the 2026-11-13 hostile-input panic fix). **Model:**
  light. **Size:** S. **Parallel with:** any.
- **Cites:** fnd §3.3 (N4), §7.4; ADR 0023 (amended 2026-11-17).
- The owner's direction (2026-11-17): leave the git pin as soon as a release carries the fix.
  `cargo add cafebabe@<that release>` in `jfl-adapter-classfile`, replacing the git source;
  remove the per-crate git-source exception (and its DEP-01 comment) from `deny.toml` and from
  FND-08's N4 source check; the commit names the release and how it was checked to contain the
  fix.
- **Reuse considered:** none needed: a source change.
- **Accept:**
  - [ ] `jfl-adapter-classfile`'s `Cargo.toml` names a crates.io version of `cafebabe`, and `Cargo.lock` has no git source for it
  - [ ] the `deny.toml` git-source exception for `cafebabe` and its N4 counterpart are removed; `cargo deny check sources` and the architecture stage pass without them
  - [ ] the class-file fuzz target and the hostile-input property tests of PROJ-03 still pass, the input that triggered the 2026-11-13 panic among them
- **Impact:** dependency graph.

#### DEP-02: Bump similar to 3.2.1
- **Depends on:** FORMAL-02 (the replay harness that uses `similar`). **Trigger:** Dependabot's
  pull request pzmi/jfastlsp#1 ("Bump similar from 2.7.0 to 3.2.1"), whose DCO check rightly
  failed on the bot's unsigned commits. **Model:** light. **Size:** S. **Parallel with:** any.
- **Cites:** fnd §2.5, §7.4; sdlc §5; ADR 0002.
- The first Dependabot bump through the flow fnd §7.4 now records: the same change as the bot's
  (`similar = "3"` in `jfl-conformance`, `Cargo.lock` at 3.2.1) made as one signed task commit
  and landed by `land.sh`; the bot's pull request is not merged and closes itself once `main`
  has the update. similar 3's changelog read against our one call site
  (`Divergence::diff`: `TextDiff::from_lines`, `unified_diff`, `context_radius`, `header`).
- **Reuse considered:** none needed: a version bump of a crate already chosen (FORMAL-02).
- **Accept:**
  - [x] `jfl-conformance` requires `similar = "3"` and `Cargo.lock` holds 3.2.1; the build is `--locked`
  - [x] the divergence report's diff is unchanged: the replay tests that assert its header and hunks pass (`crates/jfl-conformance/tests/replay.rs`: `should_fail_at_the_skipped_value_when_the_negative_control_replays_a_trace`)
  - [x] `bstr`, new in `similar`'s lockfile entry, is named in the commit with its licence and build script; `just check-only deny` passes
  - [x] fnd §7.4 and sdlc §5 record the Dependabot flow: bumps re-made as `DEP-nn` task commits, the bot's pull request never merged, no DCO exemption
- **Impact:** dependency graph (test-only crate).

#### DEP-03: Take the rest of Dependabot's cargo group, raise floors
- **Depends on:** DEP-02 (the Dependabot flow) and commit 5c9478e, which cleared the weekly
  Security workflow's findings (RUSTSEC-2026-0649, -0650 and -0659 by serde_json 1.0.157; the
  yanked serde, serde_core, serde_derive and pin-project-lite by their next releases) and re-pinned
  their build scripts. That commit's subject reads `DEP-01:`, but this file's DEP-01 is the
  cafebabe switch above, still open. **Trigger:** Dependabot's group pull request pzmi/jfastlsp#6
  (eight patch and minor bumps), red on `bans` and DCO. **Model:** light. **Size:** S.
  **Parallel with:** any.
- **Cites:** fnd §3.6, §7.4; sdlc §5; `deny.toml` `[bans.build]`.
- Re-make what pzmi/jfastlsp#6 holds beyond 5c9478e as one signed task commit
  (`cargo update -p <crate> --precise <version>`, the bot's versions): ignore 0.4.35, blake3
  1.8.9 (constant_time_eq 0.4.2 to 0.6.2, which gains a build script), postcard 1.2.0, toml 1.2.3,
  sha2 0.11.3, yaml-rust2 0.13.2, regex 1.13.2. Raise each workspace manifest's requirement for a
  crate moved here or by 5c9478e to its locked version, so no resolution falls back below it (serde
  was still at the yanked 1.0.229 floor). A new or changed build script is read at the locked
  version before its SHA-256 enters `deny.toml` (and `deny.toml`'s pin in `.config/gate.sha256`
  moves); a crate that gains one is weighed against holding its parent back. A `wrappers` entry
  that matches nothing because the crate it names no longer depends on the banned one is removed (a
  tightening); rows for crates the plan names but the graph does not hold yet stay.
- **Reuse considered:** none needed: version bumps of crates already chosen.
- **Accept:**
  - [x] `Cargo.lock` holds pzmi/jfastlsp#6's versions, the build `--locked`; every workspace manifest's requirement for a moved crate is its locked version (serde 1.0.230, serde_json 1.0.157, blake3, ignore, toml, sha2, yaml-rust2, regex, postcard)
  - [x] constant_time_eq 0.6.2's build script is named in the commit with what it does and allowed by checksum in `deny.toml`, whose comment says the same; blake3's note names 1.8.9
  - [x] tree-sitter's stale `tree-sitter-java-orchard` wrapper is removed; `just check-only deny` passes
  - [x] `spikes/e1-parse` (archived, outside the workspace) is left alone: its own lock still holds serde_json 1.0.154, and it is not built
  - [x] `just check` is green with the commit in place
- **Impact:** dependency graph (production crates: the store's blake3 and postcard, the fs adapter's ignore, the Java adapter's regex).

#### DEP-04: Bump mise-action, codeql-action and scorecard-action
- **Depends on:** FND-05 (the workflows and their pinned actions). **Trigger:** Dependabot's pull
  request pzmi/jfastlsp#2 ("Bump the actions-minor-and-patch group with 5 updates"), whose DCO
  check rightly failed on the bot's unsigned commit. **Model:** light. **Size:** S. **Parallel
  with:** any.
- **Cites:** fnd §7.1, §7.4; sdlc §5; ADR 0002.
- The same change as the bot's, made as one signed task commit: `jdx/mise-action` 5.2.9 → 5.3.0
  (every job that installs the tools of `mise.lock`), `github/codeql-action` `init`, `analyze`
  and `upload-sarif` 4.39.3 → 4.39.4 (`codeql.yml`, `scorecard.yml`) and `ossf/scorecard-action`
  2.5.0 → 2.6.0 (`scorecard.yml`), each still pinned by commit SHA with its version comment. Each
  new SHA is checked to be the commit its upstream tag points at (annotated tags dereferenced);
  each release's notes are read against our use of the action: mise-action 5.3.0 adds a
  `mise_env` input (unused: no `MISE_ENV` or `mise.<env>.toml` here) and has curl write the body
  to a file with a newline-free `--write-out` (the binary download, still checked against our
  pinned `sha256`); codeql-action 4.39.4 only moves the default bundle to 2.27.5; scorecard-action
  2.6.0 runs Scorecard 5.7.0 and adds `fail_on_publish_error` (default `false`, unset here) and
  two outputs, so `scorecard.yml` behaves as before. Newer releases (mise-action 5.6.2,
  codeql-action 4.39.7) are left to Dependabot's next pull request.
- **Reuse considered:** none needed: version bumps of actions already chosen (FND-05).
- **Accept:**
  - [x] every `uses:` of the three actions names the SHA of its new release tag (`git ls-remote` of the upstream repository, the annotated tag peeled); `just check-only workflows` passes (actionlint, zizmor's offline audits and the hash-pin policy, pinact's pin check)
  - [x] no gate-pinned file changes (`.config/gate.sha256` pins no workflow)
  - [x] `just check` is green with the commit in place
  - [ ] `just workflows-verify` (pinact's version-comment check, which needs the GitHub API) passes in CI's security job
- **Impact:** CI only (workflow action pins).

#### DEP-05: Take the rest of Dependabot's cargo group #7: tree-sitter, tokio, similar
- **Depends on:** DEP-03, which took ignore, blake3, postcard, toml, sha2, yaml-rust2 and regex
  from the same group. **Trigger:** Dependabot's group pull request pzmi/jfastlsp#7 (ten patch and
  minor bumps), seven of them already on `main` by DEP-03. **Model:** light. **Size:** S.
  **Parallel with:** any.
- **Cites:** fnd §3.6, §7.4; sdlc §5; `deny.toml` `[bans.build]`; ADR 0022 (the parser runtime).
- Re-make the three bumps DEP-03 left as one signed task commit
  (`cargo update -p <crate> --precise <version>`, the bot's versions): tree-sitter 0.27.3 (the
  parser runtime of jfl-adapter-java, exact pin, and jfl-bench), tokio 1.54.2 (jfl-adapter-ipc and
  composition), similar 3.3.0 (jfl-conformance's divergence diff). Raise each manifest requirement
  to its locked version. A changed build script is read at the locked version before its SHA-256
  is re-pinned in `deny.toml`; a vendored C change in the parser runtime is named; the changelogs
  are read for behaviour that touches us. The javac differential stays exact.
- **Reuse considered:** none needed: version bumps of crates already chosen.
- **Accept:**
  - [x] `Cargo.lock` holds tree-sitter 0.27.3, tokio 1.54.2 and similar 3.3.0, the build `--locked`; the manifests require `=0.27.3` (jfl-adapter-java), `0.27.3` (jfl-bench), `1.54.2` (jfl-adapter-ipc, jfl-composition) and `3.3.0` (jfl-conformance)
  - [x] tree-sitter's build script is read at 0.27.3 (unchanged, checksum unchanged) and its vendored C change named in `deny.toml`; tokio and similar have no build script; `just check-only deny` passes
  - [x] foldhash's licence exception says why it stays now that tree-sitter 0.27.3 dropped its `serde_json` build dependency (only the tool-only jfl-architecture reaches it)
  - [x] `just javac-bindings check` is green and the javac differential tests of jfl-adapter-java pass unchanged
  - [x] `just check` is green with the commit in place
- **Impact:** dependency graph (production crates: the Java adapter's parser runtime, the IPC adapter's and composition's tokio).

#### DEP-06: Bump mise-action and codeql-action
- **Depends on:** DEP-04, which took the previous releases of both actions. **Trigger:**
  Dependabot's pull request pzmi/jfastlsp#9 ("Bump the actions-minor-and-patch group across 1
  directory with 4 updates"), whose DCO check rightly failed on the bot's unsigned commit.
  **Model:** light. **Size:** S. **Parallel with:** any.
- **Cites:** fnd §7.1, §7.4; sdlc §5; ADR 0002.
- The same change as the bot's, made as one signed task commit: `jdx/mise-action` 5.3.0 → 5.6.1
  (all twelve jobs that install the tools of `mise.lock`) and `github/codeql-action` `init`,
  `analyze` and `upload-sarif` 4.39.4 → 4.39.6 (`codeql.yml`, `scorecard.yml`), each still pinned
  by commit SHA with its version comment; the workflow tree equals the bot's. Each new SHA is
  checked to be the commit its upstream tag points at (mise-action's lightweight tag; codeql-action's
  annotated tag peeled). The release notes, read against our use (`version`, `sha256`,
  `install_args`, `cache_save`, `env: false`; GitHub-hosted Linux and macOS runners):
  mise-action 5.4.0 runs the verified binary by its absolute path for every call and puts the
  bin directory ahead of the shims on `PATH` (a tightening of our `sha256` pin: a shim can no
  longer shadow the checked binary) and moves the data directory only on hosted Windows (unused);
  5.5.0 adds `min_version` (inert with `version` set); 5.6.0 adds the opt-in `cache_tasks`
  inputs (default off); 5.6.1 sends `github.token` to mise only on github.com (no change here).
  The download check against our pinned `sha256`, the verifier sources and the cache key are
  unchanged. codeql-action 4.39.5 moves the default bundle to 2.27.6 and 4.39.6 has no
  user-facing change. Newer releases (mise-action 5.6.2, codeql-action 4.39.7) are left to
  Dependabot's next pull request.
- **Reuse considered:** none needed: version bumps of actions already chosen (FND-05).
- **Accept:**
  - [x] every `uses:` of the two actions names the SHA of its new release tag (`git ls-remote` of the upstream repository, the annotated tag peeled); `just check-only workflows` passes (actionlint, zizmor's offline audits and the hash-pin policy, pinact's pin check)
  - [x] no gate-pinned file changes (`.config/gate.sha256` pins no workflow)
  - [x] `just check` is green with the commit in place
  - [ ] `just workflows-verify` (pinact's version-comment check, which needs the GitHub API) passes in CI's security job
- **Impact:** CI only (workflow action pins).

#### DEP-07: Take notify 9.0.0 for the fs adapter's watcher
- **Depends on:** DEP-03 (the Dependabot flow), IDX-09 (the watcher's obligations and the views
  model it feeds). **Trigger:** Dependabot's pull request pzmi/jfastlsp#4 ("Bump notify from
  8.2.2 to 9.0.0"), red on `bans`, `licenses` and DCO. **Model:** standard. **Size:** M.
  **Parallel with:** any.
- **Cites:** plan §4.3, §16.2; fnd §2.4, §3.6, §7.4; `doc/formal-models.md` (the views model's
  items 4 and IDX-09's obligation 3); ADR 0007; `deny.toml` `[bans.build]`.
- Re-make the bump as one signed task commit, at the bot's version (notify 9.0.0, not 9.0.1, which
  appeared since and moves Windows' windows-sys), with behaviour on Linux and macOS kept: read
  notify's v8-to-v9 upgrade guide and changelog, and the inotify backend's source at both
  versions, against `watch.rs`. What reaches us:
  - API: `ErrorKind` is `#[non_exhaustive]` (our matches already end in `_`), `Config` is no
    longer `Copy`, builders are `#[must_use]`, MSRV 1.91: `watch.rs` compiles unchanged.
  - Event kinds: `notify` 9 filters at the kernel by `Config::with_event_kinds`; its default is
    v8's mask (`IN_CREATE`, `IN_DELETE`, `IN_MOVED_*`, `IN_MODIFY`, `IN_ATTRIB`, `IN_OPEN`,
    `IN_CLOSE_WRITE`), after an rc dropped and restored part of it. The adapter now names that mask
    itself (`EVENT_KINDS`), since the handler needs the close after writing.
  - inotify's event translation for our kinds is the same: create and delete by `ISDIR`,
    `MOVED_FROM`/`MOVED_TO`/`Both` with the cookie, `IN_Q_OVERFLOW` as `Other` with the rescan flag,
    `IN_DELETE_SELF` as a removal, `IN_IGNORED` consumed; errors map as before (`ENOSPC` to
    `MaxFilesWatch`, `ENOENT` to `PathNotFound`). New: `IN_UNMOUNT` arrives as `Remove(Other)`,
    info `"unmount"`, which the handler hints as a change of the directory; a path that two watches
    reach is reported under each. Both only add hints, which the views model allows (item 4:
    hints, duplicates allowed).
  - FSEvents: the root moved or deleted now arrives (info `"root changed"`), hinted as
    `Rescan(Unnamed)`; a process may hold at most `floor(soft RLIMIT_NOFILE / 12)` stream roots
    (21 at 256; FSEvents closed an unowned descriptor past about a tenth), so the view past it is
    refused with `MaxFilesWatch`, `WatchFailed(LimitReached)`, and opens unwatched: the model's
    lost watch. Plan §1's target of 10 worktrees fits.
  - Neither new signal is mapped to a lost watch here (IDX-20 does): IDX-09's obligation 3 stays
    as open as it was, and the views model, its scenarios and the conformance driver do not change.
- Supply chain: notify 9.0.0 gains a build script (FreeBSD only: runs `/bin/freebsd-version -u` on
  a native FreeBSD build; prints cfgs and returns on every other target), allowed by checksum in
  `deny.toml`; one new crate, xxhash-rust 0.8.21 (BSL-1.0, pure Rust, no build script, no
  dependencies; PollWatcher's content hash, a normal dependency on every target), allowed by a
  per-crate licence exception with its reason. The manifest floor is the locked 9.0.0;
  `deny.toml`'s pin moves in `.config/gate.sha256`.
- Not taken here:
  - mapping `"unmount"` and `"root changed"` to a lost watch (IDX-09's obligation 3): **IDX-20**;
  - raising the daemon's soft `RLIMIT_NOFILE` on macOS, past the 21-root ceiling (plan §5.9's
    known limit): **IDX-21**, before M1;
  - each a card of its own if wanted: asking for `CORE | ACCESS_CLOSE` only (the indexer's own
    opens would no longer reach the inotify queue, measured against the overflow rate); batching
    the per-directory watches with `Watcher::update_paths`.
- **Reuse considered:** none needed: a version bump of a crate already chosen (IDX-06).
- **Accept:**
  - [x] `Cargo.lock` holds notify 9.0.0 and xxhash-rust 0.8.21 exactly as pzmi/jfastlsp#4's lock, the build `--locked`; `crates/jfl-adapter-fs/Cargo.toml` requires `9.0.0`
  - [x] the watcher asks for `notify` 8's event kinds by name (its `config()`, asserted by `should_ask_the_backend_for_the_close_after_writing_when_a_watch_starts`), and the module's docs say what `notify` 9 reports now (unmount, root changed, the FSEvents root budget); the mapping tests pin each
  - [x] a watch refused at the limit opens the view unwatched, never `complete=true` (`crates/jfl-application/tests/view_service.rs::should_never_claim_complete_when_the_watch_is_refused_at_the_limit`)
  - [x] notify's build script and xxhash-rust's licence are allowed narrowly in `deny.toml`, each with its reason; `just check-only deny` passes
  - [x] `just check` is green with the commit in place (the watch tests, the `source_tree` contract suite on the real adapter, the conformance replay)
  - [x] `just bench-views small cold`, `just bench-views small` (the cookie round trip) and `just bench-fs small` (the watch's start) before and after: no regression
  - [x] `macos.yml` (FSEvents) passes in CI (run 50873095514, on 473f9a9, 2026-12-21, the last before the workflow was disabled)
- **Impact:** dependency graph (the production fs adapter's watcher backend); `deny.toml` policy.

#### DEP-08: Bump codeql-action to 4.39.7
- **Depends on:** DEP-06, which took 4.39.6 and left this release to Dependabot. **Trigger:**
  Dependabot's pull request pzmi/jfastlsp#10. **Model:** light. **Size:** S.
  **Parallel with:** any.
- **Cites:** fnd §7.1, §7.4; sdlc §5; ADR 0002.
- The bot's bump, made as one signed task commit: `github/codeql-action` `init`, `analyze`
  (`codeql.yml`) and `upload-sarif` (`scorecard.yml`) 4.39.6 → 4.39.7, pinned by the commit its
  annotated tag peels to. The changelog and the TypeScript source diff, read against our use
  (`languages`, `build-mode: none`, `category`, `sarif_file`; GitHub-hosted Linux):
  - it fixes GHSA-r4rr-x8p7-qv2x: registry and external-repository tokens given to `init` could
    leak through later steps, debug artifacts or the Actions cache. We pass neither token and
    do not turn on debug mode, so the leak did not reach us; the bump is still the advised one;
  - debug artifacts and overlay analysis now need CodeQL CLI 2.27.7, and the default bundle moves
    from 2.27.6 to 2.27.7; we set no `tools` input, so we follow the action's default;
  - no input we use changes.
- **Reuse considered:** none needed: a version bump of an action already chosen (FND-05).
- **Accept:**
  - [x] every `uses:` of the action names the SHA of the v4.39.7 tag (`git ls-remote` of the upstream repository, the annotated tag peeled); `just check-only workflows` passes
  - [x] no gate-pinned file changes (`.config/gate.sha256` pins no workflow)
  - [x] `just check` is green with the commit in place
  - [ ] `just workflows-verify` (pinact's version-comment check, which needs the GitHub API) passes in CI's security job
- **Impact:** CI only (workflow action pins).

#### DEP-09: Take rustix, notify, memchr, libc, tokio and mise-action
- **Depends on:** DEP-05, DEP-07, DEP-06, which took the versions before. **Trigger:** Dependabot's pull
  requests pzmi/jfastlsp#11 and #12. **Model:** light. **Size:** S. **Parallel with:** any.
- **Cites:** fnd §7.1, §7.4; plan §16.2; sdlc §5; ADR 0002.
- The bot's bumps, made as one signed task commit: rustix 1.1.6 → 1.1.7, notify 9.0.0 → 9.0.1,
  memchr 2.8.3 → 2.8.4, libc 0.2.191 → 0.2.192, tokio 1.54.2 → 1.55.0, and `jdx/mise-action`
  5.6.1 → 5.6.2. Each published crate was compared with the version before it: the same publisher,
  the checksum of the bot's lock file, no new build script (libc's gains one target name), and no new
  dependency on a target we build. What reaches us:
  - notify: on Linux a rename or a new directory below a recursive watch no longer loses or keeps
    the wrong watch, and events in the queue are read before a watch is added; on macOS an idle
    watcher no longer wakes twice a second, and changes right after the first watch are not late;
  - tokio: the single-threaded runtime wakes its driver only when it is parked; `full` no longer
    turns on `parking_lot`, which we never asked for;
  - rustix: buffers of `stat` and its like start zeroed on the libc backend (macOS);
  - memchr and libc: nothing we call changes.
- `windows-sys` and `windows-link` 0.101.0 join 0.61.2 and 0.2.1 in the lock file: notify and tokio
  now ask for them, older crates still ask for the others. Both are Microsoft's (windows-rs, the
  publisher of the versions before), and neither is compiled for a target of ADR 0006.
- mise-action, read as source and as the built `dist/index.js`: the locked dependencies are the
  same, no new network address is named, and the added lines of the build are the source's as far as
  reading tells. Its token inputs leave the environment before a child starts; a restored cache's
  `bin` is checked before use; `sha256` is compared before the binary is installed, not after. Its
  breaking changes are for runs without a `version`; ours name one and its digest.
- tokio 1.55.1 (2026-12-27) is younger than the week every release rests (`.github/dependabot.yml`), so it
  is not taken. It was read: it corrects nothing we use, and the single-threaded runtime's wake-ups are the same.
- **Reuse considered:** none needed: version bumps of dependencies already chosen.
- **Accept:**
  - [x] every checksum in `Cargo.lock` is the published file's, and the lock file's changes are the bot's
  - [x] `deny.toml` holds the digest of libc's build script as read; its pin in `.config/gate.sha256` moves with it
  - [x] every `uses:` of mise-action names the commit of the v5.6.2 tag (`git ls-remote` of the upstream repository)
  - [x] the tests of every crate that uses one of the five pass; `just check-only deny workflows` passes
  - [ ] the whole gate and `bench-gate` are green on GitHub before `main` moves
- **Impact:** the watcher, the daemon's runtime, the name search; CI's tool set-up. GitHub's caches of
  Cargo's files are made anew once, for `Cargo.lock` changed.
