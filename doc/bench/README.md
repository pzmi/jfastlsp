# Benchmarks

How jfastlsp is measured (ADR 0031, plan §1.7, ver §10). Speed is the product's primary value, so
every claim about latency, memory or throughput names the suite that measured it, the machine, the
corpus and the numbers. The harness is `tools/jfl-bench`; `just bench` **reports and never gates**. The
gate is `bench.yml`'s `bench-gate` job ("The history and the gate", below).

## Run it

```bash
just bench-corpus small            # fetch and verify the pinned corpus (BENCH-01), once
just bench rg-floor small          # the ripgrep floor on junit-framework
just bench e1 medium               # the E1 parse pipeline on spring-framework
just bench incremental lombok      # the incremental proxies on fineract (fetches the commit pairs)
just bench kmp-lsp medium          # the kmp-lsp arm (builds the pinned kmp-lsp once)
just bench jdtls fixture           # the stock jdtls arm, on the synthetic fixture
just bench jfl-instructions small  # instructions of the in-process operations (needs valgrind 3.22.0)
just bench path/to/suite.toml small
jfl-bench compare a/e1-small.json b/e1-small.json     # two runs of one suite (default band 20 %)
just bench-domain small            # jfl-domain's position conversions in process (divan), after a corpus round-trip check
just bench-domain-envelope         # jfl-domain's envelope assembly, completeness, summary build and API digests (divan, synthetic)
just bench-protocol                # jfl-protocol's encode, frame decode and envelope decode of a 1k- and 10k-location response (divan, synthetic)
just bench-fs small [cold]         # jfl-adapter-fs's walk (paths, paths and stat; 1 and 4 threads; warm, and cold only when asked: it drops the page cache) and a watch's start (divan), after checking the listing is git ls-files' set
just bench-queries medium          # jfl-application's definition, hover, references and workspace symbols over the view service on the corpus (IDX-10, IDX-11)
just bench-complete small [plant]   # how many answers are `complete`, by kind of question, and ripgrep against them (IDX-34)
just precision small [plant]        # the answers against javac's bindings: proved, right, wrong, `complete` (PREC-02); small is held to its pins
just bench-lsp                     # jfl-adapter-lsp's round trip of one request through a session in memory, and a 1k- and 10k-location answer on the typed path and through a JSON value (divan, synthetic)
```

`just bench [suite] [corpus] [out]` builds `jfl-bench` with the `bench-tool` profile (thin LTO, one
codegen unit: the E1 spike's settings, without which the 4-thread full index is 6–11 % slower) and runs the
suite. **`jfl-bench run` refuses a debug build** (`--allow-debug` overrides, and the report says so in
`notes`); every report records the profile, `debug_assertions` and the toolchain it was built with
(`build`). Results go to `target/bench/` (or `out`) as `<suite>-<corpus>.json` plus the history files
below. `hyperfine` and `rg` are pinned by mise; the recipe puts the real binaries first on `PATH`,
because a mise shim in front of either adds its launcher's start-up time and memory to every run
(the report says so in `notes` when it happens anyway). `jfl-bench` alone also runs `parse`,
`queries`, `machine` and `sample` (a debugging aid, see below); `jfl-bench` with no arguments
prints them.

**Before and after need a target directory each.** Two worktrees that share one overwrite each other's
program, and the comparison then runs one build twice. A bench of `jfl-composition` started in one worktree
and built from another refuses, naming both (FND-20), by whatever path it is started. The
benches of the other crates and the `jfl` that `jfl-bench` runs have no such check.

Nothing from the corpus is ever committed. Run on a quiet machine: close other builds, and read
the report's `spread_pct`. Needs hyperfine 2.0.0 (its export `schema_version` 2; any other is
refused) and ripgrep 15.2.0, as `mise.toml` pins.

## Suites

A suite is a TOML file (`tools/jfl-bench/suites/`, embedded in the binary; or any path ending in
`.toml`). The corpus size is on the command line, not in the file. Unknown keys are errors.

| Suite | Measures | Tool | Metrics (`<suite>/<size>/...`) |
|:--|:--|:--|:--|
| `rg-floor` | `rg -c -w -t java --no-config --no-ignore-global --no-ignore-parent --no-ignore-exclude NAME ROOT`: what a name query costs with no index | hyperfine 2.0.0 (`-N`, 3 warm-ups, 20 runs) | per query slot `qNN`: `p50`, `p95` (ms), `rss_peak` (MiB), `matches`; the spike's own form `spike00` (`rg -c -t java '\bString\b' .` run in the checkout); over all slots: `p50`, `p95`, `rss_peak`; `cold_ms` |
| `incremental` | syntax-tier **proxies** for an index kept fresh (BENCH-03): one edit, a rebase and a switch between the pinned commit pairs of `doc/bench-corpus.md`, the fan-out of the most-imported types, a warm reopen | `jfl-bench`, `git` | `<case>/proxy/...`: `edit/proxy/{rehash,reparse,decl_diff,total}_ms/{p50,p95}` (over edits of 20 seed-picked files), `{rebase,switch}/proxy/diff_ms`, `t4/reparse_ms`, `t4/total_ms`, `changed_files`, `deleted_files`; `fanout/kNN/proxy/{dependants,importers,mentions,scan_ms,t4/reparse_ms}`; `reopen/proxy/{walk_ms,stat_ms,t4/rehash_ms,t4/cold/rehash_ms}` |
| `kmp-lsp` | the kmp-lsp arm at its pinned release (`scripts/kmp-lsp-fetch.sh`): `kmp-lsp index` with an empty cache and with its cache, `refs` and `find` for the first 10 of `rg-floor`'s picks | hyperfine 2.0.0 | `index_ms`, `index_rss_peak`, `index_cached_ms`; `refs/p50`, `refs/p95`, `find/p50`, `find/p95` (median over queries), `refs/rss_peak`, `find/rss_peak`; `refs/qNN/matches`, `find/qNN/matches` (result lines of one untimed run; an exit that is neither a result nor kmp-lsp's "nothing found" fails the run) |
| `jdtls` | the pinned stock jdtls (`scripts/jdtls-fetch.sh`, checksum-verified; started by `src/jdtls.rs` with a fresh `-data` per run, nothing of ours in between) over LSP: `initialize`, time to `ServiceReady`, then `definition`, `references`, `hover`, `workspace/symbol` at usage sites of seed-picked types; only `fixture` in the sandbox | `jfl-bench` (an LSP client) | `initialize_ms`, `ready_ms` (one session); per operation `p50`, `p95` (over all requests), `found`; `backend_rss_peak`, `backend_rss` (the JVM, found as the `timeout`'s child in `/proc`, bounded by the configured heap: `-Xms` is the cap up to 1 GiB), `backend_heap_used`, `backend_heap_committed` (`jcmd GC.heap_info`) |
| `jfl-lsp` | the built `jfl lsp` (LSP-02; `just bench jfl-lsp SIZE` builds it, release) over LSP from a fresh state directory: a cold session (`initialize`, then the first `textDocument/definition` at a usage site, which starts the daemon and opens the view), definition round trips at the usage sites of seed-picked types, a warm session against the same daemon, and pushed diagnostics in the cold session (LSP-04: a breaking `didChange` to its `publishDiagnostics`, over `diagnostics` files spread over the corpus and its largest) | `jfl-bench` (an LSP client) | `initialize_ms`, `first_definition_ms` (both from the process's start), `initialize_warm_ms`, `first_definition_warm_ms`; `definition/p50`, `definition/p95` (over all timed requests), `definition/found`; `p50` and `p95` of `hover`, `references` and `symbol` (`workspace/symbol`) at the same sites; `whole_ms` (the start to a whole index) and `settle_request_max_ms` (the slowest hover asked meanwhile); `diagnostics/p50`, `diagnostics/p95`, `diagnostics/largest_ms` |
| `jfl-worktrees` | agents' worktrees through the built `jfl lsp` (LSP-06): ten linked worktrees of the checkout, made at its commit under `.claude/worktrees/` and removed at the end; the time and the daemon's RSS each costs, then the freshness lag of disk edits in one of them (from the write's end to the reply that shows it) | `jfl-bench` (an LSP client), `git` | `rss_base_peak`, `rss_base`, `rss_per_worktree/{1,3,10}` (MiB over the checkout alone, per worktree); `first_answer`, `whole` (medians over the worktrees); `freshness/{edited_file,other_file}/{p50,p95}`, `freshness/.../stale` (replies that did not show the edit yet) |
| `jfl-memory` | the daemon's memory with one checkout wholly indexed (BENCH-08): the harness starts the daemon, `jfl lsp` opens the checkout and waits for its index | `jfl-bench` (an LSP client) | `rss`; on Linux `rss_peak`; on macOS `rss_peak_at_exit` and `footprint_peak_at_exit` (MiB; "The rows on one machine" says what each is) |
| `rows-files` | `e1`'s `hash` and `extract` stages, warm, at 4 threads: what plan §1.7 has rows for | `jfl-bench` | `e1`'s own names |
| `e1` | the E1 pipeline in process, stage by stage (`jfl-bench parse`, one process per measurement) | `jfl-bench` | per thread count `tN` and stage `read`, `hash`, `parse`, `extract` (cumulative): `work_ms`, `total_ms`; for the full index also `list_ms`, `files_per_s`, `mb_per_s`, `file_p50_ms`, `file_p95_ms`, `file_max_ms`, `rss_peak_mib`, `rss_steady_mib`, and the counts `files`, `err_files`, `failed_files`, `decls`; `cold/<stage>/work_ms` and `total_ms` |
| `jfl-instructions` | instructions of the product's in-process operations, on one thread (BENCH-04; what `bench-gate` judges) | callgrind (valgrind 3.22.0) | `index`, `walk`, `open`, `name_tables`, `definition`, `hover`, `references`, `symbols` (instructions) |

**Queries are picked from the corpus by seed**, not by hand, and **series are keyed by slot**
(`q00` is the first fixed word, `q01`... the picked type names in pick order), never by name: a
history key names nothing of the corpus, and a change of pin or seed does not rename series. The
same seed on the same pinned commit gives the same names on every machine, because the walk
reads only the checkout's own ignore files (below); `jfl-bench queries ROOT --count 20 --seed 1`
prints names with file, line and column, and the report carries only a digest per slot
(`queries[].name_blake3`). `tests/queries.rs` freezes the slot order for a fixed tree. Names are
looked up at bench time and never written into this repository.

**The file set is the corpus's, whatever the machine.** The walk (`ignore`) and `rg` honour the
`.gitignore`, `.ignore` and `.rgignore` files inside the checkout and nothing else: not the
user's global gitignore, not `.git/info/exclude`, not parent directories' ignore files, not
`RIPGREP_CONFIG_PATH` (`tests/cli.rs` pins it with a global ignore and a parent ignore). Hidden
directories, so nested `.claude/worktrees/`, are skipped. A file over 16 MiB is counted as
failed (`failed_files`) and never read whole.

**What `e1` does** (rewritten from `spikes/e1-parse/`, doc/bench-corpus.md): the walk, then per
file on a rayon pool with one tree-sitter parser per worker: read, blake3 hash, parse with
tree-sitter-java-orchard, and a walk that keeps package, imports and every declaration (kept in
memory until the run ends, as an index would). `work_ms` is the pool's time after listing,
`total_ms` includes the walk. The per-file percentiles are of the per-file wall time inside the
pool. `checksum` (in `jfl-bench parse` output) is an order-independent digest of what was
extracted: equal across runs and thread counts, and a note in the report names any run where
files, declarations or checksum differ.

**Cold runs** drop the page cache (`sync; echo 3 > /proc/sys/vm/drop_caches`, Linux and root):
for `rg-floor` through hyperfine's `--prepare` before each of 3 runs, so warm and cold share one
method; for `e1` before each of 3 runs. Where the drop is not allowed the cold series are left
out and `notes` says why. **RSS:** `rg-floor` takes each run's `memory_peak_resident` from
hyperfine (the kernel's rusage of that child) and reports the maximum; `e1` reads its own
`VmHWM` and `VmRSS` at the end of the run (the steady figure is the resident set with the index
still held; Linux). Without them the series are absent and `notes` says so; they are never
approximated. `jfl-bench sample -- CMD` (a `/proc` spin loop) is for looking at a process by
hand and is on no measured path: it competes for a core.

## Results

Three files per run, so the history tool needs no adapter:

| File | Holds |
|:--|:--|
| `<suite>-<corpus>.json` | everything: suite, corpus (repository, commit, `.java` count), **machine facts** (CPU model, logical CPUs, RAM, OS, kernel, architecture, the corpus disk, `hyperfine`/`rg`/`git` versions, the commit measured and whether the tree was dirty; never a host name), how the binary was built (`build`), the query slots, the repetition knobs, every metric with its `stat` (in words), `runs`, `value` and `spread_pct`, and `notes` |
| `<suite>-<corpus>.smaller.json` | the metrics that improve downward (times, memory) as github-action-benchmark's `customSmallerIsBetter` array: `{name, unit, value, range, extra}` |
| `<suite>-<corpus>.larger.json` | the throughput metrics as its `customBiggerIsBetter` array |

Counts (`files`, `decls`) are in the full report only: they have no better direction. Every metric
says what its value is in `stat`: `median of 3 runs`, `p95 of 20 runs`, `median over 20 queries`,
`1 run`, `count`; `spread_pct` is `(max - min) / median` of the repetitions and is absent where
there are none (one run, or an aggregate over queries), so a single measurement is never shown as
a median and the history tool's `extra` carries the same words. Metric names never change once a
series exists (BENCH-04 keys its charts on them). `jfl-bench compare A B [--band PCT] [--strict]` prints
the change per metric and flags those outside the band; `--strict` fails on one, which is for a
person or a later gate to choose, never `check`.

## The noise band, and the E1 spike's row

Measured on a 4-vCPU Intel Xeon 2.3 GHz VM (15 GB RAM, Ubuntu 24.04, Linux 6.18, one virtio
disk) with ripgrep 15.2.0, hyperfine 2.0.0 and the `bench-tool` build (rustc 1.97.0), from a
clean tree; the raw reports are in [`results/`](results/) (small run 1 and medium, the tree of
commit `544e88f`; they hold no corpus names). `e1` figures are the median of 3 runs after one
warm-up; 4 threads, warm unless noted.

**Honest status of acceptance item 3 ("two runs on the same machine agree within the noise
band").** The 20 % band was **chosen after** looking at these runs, not before; it is a
description of what this VM did, not a derived bound. Four runs of each small suite were
compared pairwise (6 pairs each, `jfl-bench compare`, band 20 %). Every pair agrees on the
headline series: `e1` stage times for parse and extract at 1 and 4 threads, files/s, per-file
p95, peak RSS (all pairs; e.g. 4-thread full index 156, 166, 157, 171 ms), and the `rg-floor`
aggregates `p50`, `p95`, `rss_peak` (13.5, 14.9, 13.9, 13.4 ms). The band is **not** met, in
some pairs, by: `e1` per-file `file_max_ms` (+21..26 %), the cold read stages (+20..48 %, the
worst in the single-thread cold read), the 3 ms 4-thread `read` stage, and per-query `rg-floor`
`p50`/`p95` (20 slots; 22 outside-band values over the 6 pairs, up to 29 %). Read those as
untrusted at the 20 % level; track the headline series, and treat one run as a measurement, not a
verdict (ver §1: a regression must reproduce). An earlier series on the same VM during a busy
period (before this fix round; not kept) had every 4-thread stage 55 % slower in one run, so the band also depends on
the neighbours; `spread_pct` of each metric is in the report.

| junit-framework (`e5198f9b`, 1,813 files), 4 threads | Spike (2026-11-16) | `just bench e1 small`, run 1 | run 3 |
|:--|--:|--:|--:|
| Full index, warm (`work_ms` / `total_ms`) | 0.16 s | 156 / 167 ms | 157 / 167 ms |
| Files per second, warm | 12,368 | 11,604 | 11,543 |
| Per-file p95 / max | 1.2 / 9 ms | 1.22 / 10.6 ms | 1.20 / 10.2 ms |
| Peak RSS | 15 MB | 15.9 MiB | 16.2 MiB |
| Cold (`work_ms` / `total_ms`) | 0.25 s | 208 / 262 ms | 209 / 271 ms |

The junit `e1` row reproduces: time within 3 %, files/s 6 % below, memory +5 %, the rest inside
the band. (The spike's table does not say whether its 0.16 s is `work_ms` or `total_ms`; both fit.)

**The `rg` floor row did not reproduce, and the reason is not established.** The spike's table
says `rg -c -t java '\bString\b'` takes 0.04 s warm on **spring-framework**, measured once with
GNU `time` (10 ms resolution) in the checkout. The harness now runs that exact command form
(`spike00`: `\bString\b`, no `-w`, `.` in the checkout, plus the `--no-config` and
`--no-ignore-*` flags, which change nothing on this corpus) through hyperfine 2.0.0: 59.5 ms on
spring-framework (median of 20, spread 40 %), against 62.6 ms for the `-w` form (`q00`), so `-w`
is about 5 % and not the cause. The remaining 1.5x is unexplained: `e1` on the same VM reproduces
the spike to 6 %, which does not suggest a uniformly slower CPU, but rg is syscall-heavy (130 ms
of system time across its threads here), and the filesystem state, the host or the one-shot GNU
`time` method could each differ. On junit-framework `spike00` is 17.0–19.1 ms and `q00` 17.3–21.4
ms. Treat the spike's 0.04 s as a different method's number, not as a target.

### First baseline (2026-11-17, this VM, clean tree)

`e1` and `rg-floor` on junit-framework (small, run 1) and spring-framework (medium, `4cb62d89`,
9,294 files); 4 threads, warm unless noted. Peak RSS: `e1` `VmHWM`, `rg-floor` hyperfine's
`memory_peak_resident`.

| Suite and metric | small | medium |
|:--|--:|--:|
| `e1` full index, 1 thread, warm (`work_ms`) | 636 ms (2,852 files/s) | 4,118 ms (2,257 files/s) |
| `e1` full index, 4 threads, warm (`work_ms`) | 156 ms (11,604 files/s, 51 MB/s) | 1,115 ms (8,332 files/s, 48 MB/s) |
| `e1` per-file p95 / max | 1.22 / 10.6 ms | 1.63 / 42.5 ms |
| `e1` peak RSS, 4 threads | 15.9 MiB | 46.3 MiB |
| `e1` full index, 4 threads, cold (`work_ms` / `total_ms`, median of 3) | 208 / 262 ms | 1,308 / 1,497 ms |
| `rg-floor` p50 / p95 (median over 20 queries) | 13.5 / 15.2 ms | 43.2 / 47.8 ms |
| `rg-floor` `spike00` (the spike's form) p50 | 17.8 ms | 59.5 ms |
| `rg-floor` peak RSS | 5.8 MiB | 6.1 MiB |
| `rg-floor` cold (first query, median of 3) | 72 ms | 268 ms |

The spike's spring-framework `e1` row (1.04 s, 9,326 files/s, 46 MB) is 7 % faster in time, 11 %
in files/s, and within 5 % on memory.

## Comparison arms and the incremental suite (BENCH-03)

The first baseline with every arm, the comparison against plan §1.7 and the recommendations for
DEC-02 are in [`baseline.md`](baseline.md). In short:

- **Arms.** The `rg` floor (`rg-floor`), **kmp-lsp** at a pinned release (`kmp-lsp`; its own
  index and cache, timed end to end) and **stock jdtls** (`jdtls`, an LSP client in the
  harness over jdtls's stdio; no thread and no timed wait: the session runs under `timeout(1)`,
  which ends a server that stops answering). The launcher (`src/jdtls.rs`) refuses an install
  whose `.verified` is not the pinned digest, gives every run a fresh `-data` and configuration,
  caps the heap and clears the environment; `--jdtls-home DIR` points at another verified
  install. Before FND-12 the arm ran jdtls behind the since-removed `jfl-jdtls` proxy, with the
  same JVM options (plus a shared index location, unused with one workspace). jdtls's import runs the project's build, so the sandbox runs it
  only on `fixture`, the synthetic three-module project in `tools/jfl-bench/fixtures/multi-module`,
  with the Gradle and Maven imports off and its source roots given as `java.project.sourcePaths`;
  a corpus run needs `--trusted-build` and is a `bench.yml` dispatch job (BENCH-04) or an owner
  run. The fixture is opened as a scratch copy, because jdtls writes Eclipse metadata into it.
- **Incremental suite.** Before IDX exists every series is a **proxy** and says so in its name
  (`incremental/<size>/<case>/proxy/...`). The full metric of a case is written by the card that
  makes it measurable, under the same case without `proxy` (`incremental/<size>/edit/generation_ms`
  from IDX-09); the proxy series keeps running beside it, so the history shows how far the
  product is above its own syntax-tier floor. `baseline.md` maps each proxy to its full metric and
  card. The edit is applied in memory, so the corpus stays clean; the pairs are fetched into the
  pinned checkout (`scripts/bench-corpus.sh fetch-pairs SIZE`, which `just bench incremental`
  runs), which never moves.

## In-process benchmarks (the convention for product crates)

The harness times a process from outside; a hot function is timed from inside, in the crate that
owns it. The convention, for the first product task with a hot path (IDX-07 onwards):

- A `benches/<name>.rs` target in the crate, `harness = false`, with **divan** (a statistical
  micro-benchmark with `#[divan::bench]`, generic over inputs, allocation counts); **criterion**
  only where a statistical comparison of two implementations is the point (it keeps a baseline and
  reports a change with a confidence interval).
- Inputs are synthetic or generated in the benchmark, never the corpus (nothing from it enters
  this repository), unless the benchmark takes a corpus path from an argument, as `jfl-bench`
  does, or the corpus files on stdin from a recipe, as `jfl-domain`'s `positions` does (a pure
  crate holds no filesystem grant; `just bench-domain`). A benchmark function is named for what it measures (`parse_declarations_of_a_large_file`),
  not `should_...`: benchmarks are not tests, and `check` never runs them.
- What gates in process is an instruction count, which does not depend on a noisy neighbour: an
  operation of `crates/jfl-composition/benches/instructions.rs` (BENCH-04); the timed benches report.
- A product crate that adds `benches/` adds divan or criterion with `cargo add --dev`, lists it
  in `architecture.toml`'s `[external.dev]`, and its card says so (a benchmark with no subject is
  not added early: BENCH-02 writes the convention only).

Freshness lag and the marginal cost of 1, 3 and 10 worktrees are the `jfl-worktrees` suite's for
`jfl` (LSP-06) and E4's (EVAL-06) for jdtls; BENCH-03 added the comparison arms beside `rg`.

### The walk (IDX-06, `just bench-fs`)

`jfl-adapter-fs`'s `list`, measured 2026-11-18 on the 4-vCPU VM above (divan medians of 100
samples warm; 3 samples cold, each after a page-cache drop; the `bench` profile; another build
lane was running, so read them as an upper bound). Each corpus's listing equals
`git ls-files '*.java'` before anything is timed.

| Corpus (files) | Paths, 1 thread | Paths, 4 threads | Paths and stat, 1 thread | Paths and stat, 4 threads | Cold, paths / and stat, 4 threads | Watch start (watched directories) |
|:--|--:|--:|--:|--:|--:|--:|
| small, junit-framework (1,813) | 9.0 ms | 5.5 ms | 10.8 ms | 6.1 ms | 25.6 / 25.0 ms | 29.4 ms (801) |
| medium, spring-framework (9,294) | 39.3 ms | 16.5 ms | 52.1 ms | 19.7 ms | 65.8 / 78.2 ms | 101.4 ms (2,802) |
| lombok, fineract (7,301) | 37.1 ms | 15.2 ms | 48.1 ms | 17.9 ms | 65.0 / 74.2 ms | 120.4 ms (2,861) |

Watch start is the IDX-06 review's design: the walk of the directories the exclusion rules accept
and one non-recursive inotify watch for each, every one a round trip to `notify`'s thread (about
35 µs a directory); `notify`'s recursive watch of the whole tree, `.git` included, took 9.6, 55
and 53 ms. The walk columns are the first run's; a rerun on 2026-11-18 gave the same within the
noise (medium, 4 threads: 19.0 ms paths, 22.4 ms with stat). Cold runs only with
`just bench-fs SIZE cold`.

For comparison, `e1`'s serial walk (`list_ms`, hidden directories skipped) took 41–83 ms on
medium and 54–71 ms on lombok, and the `incremental` suite's `reopen/proxy/walk_ms` 58 ms
(medium) and 71 ms (lombok).

### The git adapter (IDX-05, `just bench-git`)

`jfl-adapter-git`'s calls, measured 2026-11-18 on the 4-vCPU VM above (divan medians, the `bench`
profile). Each command runs through `jfl-process` with the adapter's hardening. Before anything is
timed, the adapter's tracked `.java` files must equal `git ls-files '*.java'`, a tracked file must
resolve to the checkout, and a status must leave the stat set unmoved. The diff compares two pinned
trees 100 files apart, made in a shared clone under cargo's scratch directory. The corpus
checkouts are detached, so their stat set is `HEAD` and the index.

| Corpus (files) | Stat set | Resolve, cached | Resolve, first | `rev-parse` | `diff --name-only` | `ls-files -z` | `status -z` | `changed_since` |
|:--|--:|--:|--:|--:|--:|--:|--:|--:|
| synthetic (2,000, an agent worktree) | 6.7 µs | 25 µs | 1.62 ms | 1.64 ms | 2.10 ms | 2.36 ms | 10.7 ms | 13.7 ms |
| small, junit-framework (1,813) | 2.9 µs | 19 µs | 1.97 ms | 1.72 ms | 2.18 ms | 3.13 ms | 10.9 ms | 14.3 ms |
| medium, spring-framework (9,294) | 3.1 µs | 23 µs | 1.76 ms | 1.83 ms | 2.97 ms | 9.30 ms | 40.9 ms | 44.0 ms |

`changed_since` is `rev-parse`, the `git config` listing of filter drivers (about 1.7 ms, so they
can be turned off) and `status`; the base is `HEAD`'s tree, so there is no diff. These are the
numbers after the IDX-05 review.
Measured by hand on medium, `--untracked-files=no` instead of `all` takes `status` from 30–40 ms to
10 ms. With `GIT_OPTIONAL_LOCKS=0`, `status` cannot refresh an index whose entries are racy, so it
rehashes them on every call: on the freshly made synthetic repository that is all of its 10 ms,
and it drops below 5 ms once a plain `git status` has refreshed the index.

### The syntax index (IDX-07, `just bench-syntax`)

**Allocator (2026-12-21, IDX-17 slice 3).** Until IDX-17's slice 3, this bench ran on the system allocator, not the
daemon's mimalloc: it named no item of `jfl-composition`, so the crate's `#[global_allocator]`
was not linked into it. Every figure below that predates 2026-12-21 is a system-allocator
figure. The mimalloc baseline (on small: wall time 854 → 784.5 ms on 1 thread and 335 → 271 ms on 4, per-file p50 0.205 → 0.1745 ms, VmHWM 23.9 → 45.7 MiB; six interleaved runs per arm, every run listed) is
in `doc/tasks.md`, under IDX-17's "Done (slice 3)".

`crates/jfl-composition/benches/syntax.rs` reads every tracked `.java` file of the corpus into memory, then indexes them all with `jfl-adapter-java`, using orchard.
- Each file goes through: the BOM, the bounds and the `\u` translation, then the parse, the queries' table, the summary and the diagnostics, all within one work budget.
- It runs on 1 and 4 threads, one parser per thread. Each thread count gets a warm-up and three runs; the median is reported.
- It lives in composition because timing and threads need grants the adapter does not hold.

Measured 2026-11-18 (IDX-07 round 2) on the 4 vCPU Xeon VM **while another lane was running (load 1.3 to 2.5)**.
- Each row sits beside E1's own extract stage (`jfl-bench parse --upto extract`, median of 3) run straight after on the same machine.
- **These ratios come from single runs on a loaded machine.** EVAL-05 and `bench.yml` confirm on a quiet runner.
- Plan §1.7's quiet-machine E1 numbers are faster than both columns.

| corpus | threads | wall ms | files/s | p50 / p95 / max ms | E1 wall ms, p95 | ratio |
|:--|--:|--:|--:|:--|:--|--:|
| medium spring-framework (9,294 files, 53.7 MB) | 1 | 8,120 | 1,145 | 0.43 / 3.02 / 62.8 | 6,434, 2.48 | 1.26× |
| | 4 | 2,003 | 4,639 | 0.42 / 3.07 / 65.0 | 1,700, 2.56 | 1.18× |
| lombok fineract (7,301 files, 50.5 MB) | 1 | 6,964 | 1,048 | 0.29 / 3.45 / 103.2 | 5,250, 2.64 | 1.33× |
| | 4 | 1,852 | 3,942 | 0.31 / 3.68 / 122.9 | 1,583, 2.92 | 1.17× |

Round 3 (the type-parameter map), one run later the same day under load 2 to 3: medium took
7,350 ms at 1 thread and 2,534 ms at 4, against E1's 5,977 and 2,051 (1.23× and 1.24×).

**Work budget headroom.** The bench prints the most of its work budget any file used. It was
2.8 % on medium (`AutowiredAnnotationBeanPostProcessorTests.java`) and 3.2 % on lombok
(`LoansApiResourceSwagger.java`), so a real file sits about 30 times below the refusal.

Earlier single runs (round 1, the same day) gave 1.06–1.25× on small, medium and lombok, and lombok at 4 threads 1.44×.

**Summary bytes per file** (`heap_bytes` plus the value):

| corpus | mean | p95 |
|:--|--:|--:|
| small | 5.2 KB | 18.4 KB |
| medium | 6.1 KB | 20.7 KB |
| lombok | 6.9 KB | 24.8 KB |

- A medium file has 14.9 declarations and 135 reference sites on average.
- No file of the three corpora has a syntax error or is refused, so none runs out of the work budget. E1 agrees on the syntax errors.
- Peak RSS with every summary held: 24 MB small, 88 MB medium, 109 MB lombok.

**Where the time goes.** Measured with callgrind over 300 junit-framework files: the adapter executes 1.54 times the parse's own instruction count, against about 1.15 for E1. Of the adapter's instructions:

| share | what |
|--:|:--|
| 65 % | the parse |
| 11 % | the cursor walk |
| 6 % | declarations: signatures, erasure, Javadoc |
| 5 % | reference sites: sort, deduplication, the locals lookup |
| about 4 % | interning and header text |
| rest | allocation and dropping the tree |

E1 extracts no reference sites, no locals and no signatures.

**Changes that moved the numbers:**
- Running the same queries through tree-sitter's query engine cost 2.0 times the parse's instructions. That is why the queries are now read as a table (ADR 0022 as amended 2026-11-18).
- Cloning the capture lists per file kept 4 threads from scaling. Removing the clones took medium from 2.6 s to 2.1 s, and p95 from 5.1 ms to 3.3 ms.

### The summary store (IDX-08, `just bench-store`)

**Allocator (2026-12-21, IDX-17 slice 3).** Until IDX-17's slice 3, this bench ran on the system allocator, not the
daemon's mimalloc: it named no item of `jfl-composition`, so the crate's `#[global_allocator]`
was not linked into it. Every figure below that predates 2026-12-21 is a system-allocator
figure. The mimalloc baseline (on small the timings overlap between the two allocators (full write on 4 threads 46.5 → 47 ms, whole view 10.5 → 12 ms), and VmHWM goes from 46.2 to 59.6 MiB; six interleaved runs per arm, every run listed) is
in `doc/tasks.md`, under IDX-17's "Done (slice 3)".

`crates/jfl-composition/benches/store.rs` summarises every tracked `.java` file with `jfl-adapter-java` (4 threads), keys each by its blake3 `SyntaxKey`, then measures `jfl-adapter-store` in a scratch directory under cargo's `CARGO_TARGET_TMPDIR` (removed at the end).
- A full write into an empty store on 1 and 4 threads, then every entry read back and compared with what was put; the store's open (the scan its cap needs); the load of the whole view: every whole summary (the small and medium tier), and every file's declarations plus the name postings built from them (the large tier, plan §5.5).
- With `cold` (`just bench-store medium cold`), also loads after dropping the page cache (Linux, root; it disturbs the whole machine, so only when asked).
- The postings' size and lookup time over every name, a `refs`-shaped read of the three most used names' files, and both tiers' memory projected linearly to elasticsearch's 33,850 files.
- Medians of three runs after a warm-up; it lives in composition because timing and threads need grants the adapter does not hold.

Measured 2026-11-18 (IDX-08) on the 4 vCPU Xeon VM **while another lane was running (load 1.2 to 3.1)**; write times moved by up to 3× between runs, so read them as orders of magnitude.

| corpus | encoded B/file (mean, p95, max) | on disk | full write, 4 threads | open | whole view, warm | declarations + postings, warm | in memory: whole / declarations + postings |
|:--|:--|--:|--:|--:|--:|--:|:--|
| small junit-framework (1,813 files) | 2,961, 10,104, 90,637 | 5.1 MiB | 115–384 ms | 4 ms | 8 ms | 7 + 6 ms | 9.0 / 6.7 MiB |
| medium spring-framework (9,294 files) | 3,301, 11,104, 140,734 | 29.3 MiB | 177–285 ms | 17–19 ms | 44–63 ms | 36–40 + 51–54 ms | 53.6 / 38.1 MiB |
| lombok fineract (7,301 files) | 4,015, 14,275, 261,986 | 28.0 MiB | 154 ms | 17 ms | 44 ms | 31 + 50 ms | 47.9 / 33.9 MiB |

- **Real-corpus check**: every entry of all three corpora (18,408 files) reads back equal to what was put, whole and as declarations.
- **Encoded size**: an entry is 0.55–0.58 of the summary's bytes in memory (postcard varints, ranges as start and length, reference starts as deltas).
- **Cold** (medium): open 28 ms, whole view 85 ms, declarations and postings 119 ms. This VM's disk sits on the host's page cache, so a guest cache drop is not a cold disk; EVAL-05 measures cold on CI hardware.
- **Postings** (medium): 44.4k names, 310k postings (33 names per file), 2.3 MiB; a lookup takes about 180 ns. A `refs`-shaped read of `String` lists 61 % of the view's files and reads them whole in 31 ms warm.
- **Projected to elasticsearch** (linear in files, from medium; lombok in brackets): open 62 ms; whole view 160–228 ms; declarations and postings 317–343 ms (373 ms), against plan §1.7's warm reopen under 1 s with the walk and hash at about 0.1 s. Memory: whole summaries 195 MiB (222 MiB), declarations and postings 139 MiB (157 MiB; the postings scale as an upper bound, since names repeat across files), against the 250 MB syntax-tier RSS budget; the store on disk 107 MiB (130 MiB), a tenth of the default 1 GiB cap.
- **Why the postings are a sorted table, not `fst`** (a one-off measurement, not a bench arm): on medium, a version of the postings over an `fst` map took 101–126 ms in this bench's postings step against 50–54 ms for the table, for lookups no faster (211 against 190 ns). The arm was not kept. Details are in `crates/jfl-adapter-store/src/postings.rs` and plan §5.5.
- **What memory the large tier keeps**: declarations hold the whole string arena, reference names included, so they are about 0.7 of a whole summary; dropping the strings only reference sites use would cut that further (a later optimisation, if EVAL-05's RSS asks for it).

### The view registry (IDX-09, `just bench-views`)

**Allocator (2026-12-21, IDX-17 slice 3).** Until IDX-17's slice 3, this bench ran on the system allocator, not the
daemon's mimalloc: it named no item of `jfl-composition`, so the crate's `#[global_allocator]`
was not linked into it. Every figure below that predates 2026-12-21 is a system-allocator
figure. The mimalloc baseline (on small the registry's open goes from 0.20 to 0.11 ms, and the request path overlaps (p50 0.69 µs in both). The view-service half of `bench-views` (`view_service`) was on mimalloc already; six interleaved runs per arm, every run listed) is
in `doc/tasks.md`, under IDX-17's "Done (slice 3)".

`crates/jfl-composition/benches/views.rs` `lstat`s every tracked `.java` file and measures `jfl-application`'s view registry over those real stats (warm; no summary read or stored, no cookie file written: the store and the syntax index have their own suites, and the cookie's round trip through the watcher lands with the registry's async shell).
- The stat of every file and the open of a view from them (generation 1 published).
- One request's freshness path over 2,000 files spread over the view, five times: its file's `lstat` (the clock read first, the racy rule applied), then `request_start` (bind to the innermost view, the stat compared with the published entry), the cookie delivered back, the pin (`HEAD` and the index re-statted and compared, completeness computed) and `finish`; p50 and p95 of the registry's part and of the `lstat`.
- One changed file reconciled and published (its build beside the published generation), and a full rescan (`sync`: every file re-statted, nothing changed, published). Medians of five runs.

Measured 2026-11-18 (IDX-09) on the 4 vCPU Xeon VM, one other lane running:

| corpus | stat of every file | open | request, registry (p50, p95) | request, its `lstat` (p50, p95) | one change published | full rescan |
|:--|--:|--:|--:|--:|--:|--:|
| small junit-framework (1,813 files) | 2.1 ms | 0.19 ms | 0.69, 2.2 µs | 1.1, 2.4 µs | 0.21 ms | 2.5 ms |
| medium spring-framework (9,294 files) | 9.0 ms | 1.3 ms | 0.60, 1.9 µs | 1.0, 2.3 µs | 1.25 ms | 12.9 ms |

- **Per request** the registry's part does not grow with the view: a pin reads the generation's file count and latest read stamp, both counted at publish (a first version counted the files at every pin: 13.6 µs p50 on medium). Every request was complete (the corpus did not change while it ran).
- **A publish** copies the generation's index (a build sits beside the published one, which pinned requests keep): linear in the view's files, 1.25 ms on medium, about 4.5 ms projected to elasticsearch's 33,850 files. A persistent map would make it proportional to the change; not needed at these numbers.
- **The rescan takes the view's listing** since the review's round 2 (new files are read, the view certified only with one): one medium rerun gave 14.3 ms for the full rescan and an unchanged request path (p50 0.70 µs), within this VM's noise, so the table keeps the first run.
- **The cookie's round trips** (one, or two when a summary was read after the first), which plan §1.7's 100 ms freshness target bounds, are not in these numbers: they are the watcher's latency, measured by the view service's half below.

#### The view service (IDX-09, the second half of `just bench-views`)

`crates/jfl-composition/benches/view_service.rs` drives `jfl-application`'s view service over the real adapters: the fs tree (inotify), the git probe, the Java indexer and the on-disk summary store in a scratch directory. Every port runs its blocking work on one pool of four threads, as composition's bounded pool will (the bench has no runtime). The service keeps 16 files in flight (`ServiceConfig::parallelism`) and opens whole only views of up to 256 files (`ServiceConfig::open_whole`); `--parallelism N` and `--open-whole N` override both. The cookie's deadline polls the clock (no runtime timer).
- **Stages:** each step of a cold open alone, over the adapters' blocking calls, on 1 and 4 threads: the listing with stats, stat, read, blake3, parse and summarise, encode, encode and write into a fresh store (in the files' order and in key order), a store miss; and one hand-off to the pool and back.
- **View open, empty store, warm page cache:** a fresh service with an empty store, after the stages have read every file. *First answer*: the first request returns, its view opened with only its file's directory read. *Whole view published*: `settle` has read every other file and published the full syntax index. *Store written*: `write_back` has written every summary, after the publish. One run.
- **View open, page cache dropped** (`just bench-views SIZE cold`; Linux, root): only the open above, three times, each with an empty store after `echo 3 > /proc/sys/vm/drop_caches`, which is what plan §1.7's "cold" rows mean (E1's). Nothing else runs. `--pool N` sets the pool's threads.
- **View open, warm:** the same with the store filled (a daemon restart): every file read and hashed, its summary read back. Three runs.
- **Cookie round trip:** 200 requests on unchanged files spread over the view, each writing its cookie into the checkout's root and waiting for inotify to deliver it; p50 and p95, and the whole request's time.
- **Rescan with listing:** `sync`, five times: listing and `git ls-files`, every indexed file re-statted, nothing changed, published. Median.

Measured 2026-11-19 (IDX-09, slice 3, after its review) on the 4 vCPU Xeon @ 2.10 GHz VM (15 GB, ext4 mounted with `discard`). The other lane was idle; the load average was 0.5 to 2.9, mostly from the bench itself. Medium is the median of three runs (each run's value in brackets), small one run of each kind.

| corpus | page cache dropped, empty store: first answer / whole view published | warm page cache, empty store: first answer / whole view published | store written (warm cache, from start) | warm store: first answer / whole view | cookie round trip (p50, p95) | whole request (p50, p95) | rescan with listing | complete |
|:--|--:|--:|--:|--:|--:|--:|--:|--:|
| small junit-framework (1,813 files) | 133 ms (141, 133, 131) / 524 ms (525, 524, 497) | 62 / 399 ms | 1,184 ms | 86–101 / 152–180 ms | 0.094, 0.215 ms | 0.343, 0.502 ms | 25.4 ms | 200 of 200 |
| medium spring-framework (9,294 files) | **385 ms** (712, 385, 376) / **2,742 ms** (3,299, 2,742, 2,740) | 194 ms (205, 194, 191) / 2,207 ms (2,207, 2,295, 2,180) | 3.7–6.5 s | 251–358 / 592–754 ms | 0.091, 0.177 ms | 0.305, 0.505 ms | 100.0 ms | 200 of 200 |

Against plan §1.7 on medium, where cold means after a page-cache drop (E1's runs):
- **The first useful answer on a fresh worktree is under 2 s:** 385 ms with the page cache dropped, 194 ms warm. It is incomplete (`ModulePartlyIndexed`), as the row allows.
- **The full syntax index, cold, on 4 cores is over its 2.5 s:** 2,742 ms with the page cache dropped. With a warm page cache it is 2,207 ms.
  - The drop costs about 0.5 s, against E1's 0.38 s (1.42 s cold, 1.04 s warm). About 170 ms of it is before the first answer: the walk of 2,800 directories, the watch, `git` and the binary's own pages. About 300 ms is in `settle`'s 53.7 MB of reads.
  - A pool of 6 or 8 threads, so that reads waiting on the disk overlap the parse, gave 2,603–2,818 ms (`--pool 6`, `--pool 8`, 24 files in flight), within noise of four.
  - The rest of the gap is the parse itself: 1.90–1.97 s on four threads here, against E1's extract at about 1.04 s warm (the adapter's summary does more, `just bench-syntax`).
  - This VM's disk sits on the host's cache, so a guest drop may not be a cold disk (`just bench-store`'s note); EVAL-05 measures CI hardware.
- **Under a neighbour's build** (load 3 to 4) the parse alone took 2.5 s, so even the warm-cache index is over budget then.

**Where the cold open's time goes** (medium, the stages, three runs; 4 threads unless noted):

| step | time | in the open |
|:--|--:|:--|
| watch, `HEAD` stat set, listing with stats, `git ls-files`, the request's directory, cookie, pin | about 200 ms | the first answer (the watch alone is about 100 ms: `just bench-fs`) |
| listing with stats | 23–29 ms | once, at the open |
| stat / read / blake3 | 7–8 / 41–46 / 8–11 ms | each file in `settle` |
| store miss | 72–76 ms | skipped: an empty store is not asked |
| parse and summarise | **1,919–1,926 ms** (6,681–6,951 ms on 1 thread) | each file in `settle`: the floor |
| hand-offs to the pool | 66 µs a round trip, four per file, overlapped by 16 files in flight | about 150–250 ms over the floor |
| publish | a copy of the index, 1.3–2 ms (the registry's own numbers above) | once |
| encode | 71–78 ms | in `write_back`, after the publish |
| encode and write, files' order | 590–1,546 ms (2,202–2,320 ms on 1 thread) | in `write_back`, after the publish |
| encode and write, key order | 272–396 ms (449–474 ms on 1 thread) | the order `write_back` writes in |

So with a warm page cache the whole view publishes at about the parse's floor plus the first answer's open plus the hand-offs; a dropped cache adds about 0.5 s of reads. What changed, and what each was worth (medium, warm page cache, quiet, one run each unless noted):
- **Store writes off the publish path.** Before, each file was written to the store before the publish, from the bench's single thread: 1.5 to 3 s of a cold open. They now run after the publish (`ViewService::write_back`). The registry's atomic-publish guard is untouched: a generation holds its own summaries (slice 2), so the disk store is only the reopen cache.
- **Every port on the pool.** Before, the reads, hashes and store calls ran on the calling thread and only the parse was parallel (a thread per parse): 5.7 s. With every port on the four-thread pool, 4 files in flight published at 3,143 ms, 8 at 2,598 ms, 16 at 2,328 ms and 32 at 2,214 ms. Each step is a hand-off to a pool thread and back (66 µs here, a parked vCPU's wake-up), so the pool needs more files in flight than threads. The default is 16; 32 was within noise of it.
- **No store lookup when the store is empty.** A cold open's every lookup misses: 2,160–2,207 ms against 2,214–2,328 ms before (four runs).
- **The first answer does not wait for the open.** The view opens with the request's directory (7 files here) and answers `ModulePartlyIndexed` in about 200 ms (385 ms cold). `settle` then reads the rest; a request on a file still pending reads just that file.
- **Bytes in flight are capped** (`ServiceConfig::read_budget`, 32 MiB; a larger file is read alone), not only the count: 16 files of the 16 MiB maximum would otherwise be 256 MiB, the whole syntax-tier budget. The corpus's files never reach it (medium's mean is 6 KB), and the medium numbers did not move.
- **The store's writes** take 1.5 to 4.3 s after the publish on this VM, more than the stages' 0.3 to 1.5 s for the same writes. The spread follows what the disk did just before (each run deletes the previous stores, and the root filesystem discards freed blocks online) and the write order: one file per entry, created and renamed under the store's lock. Neither plan row includes them, but they hold the service (`&mut self`) while they run, so a daemon writes back in slices between requests (the bench writes 256 at a time). A cheaper write (an entry pack per batch, or a writer that does not take the service) is left to the store's owner (IDX-08, DEC-03's large tier).

Before slice 3 (2026-11-19, slice 2 after its review, another lane building at load about 4), the cold open read, parsed and stored every file before the first answer: 744 ms on small and 5,723 ms on medium (12,847 ms with one parse at a time, the slice's first run). The warm open (153–180 ms small, 620–737 ms medium) is unchanged within noise. The cookie round trip and the whole request now go through the pool (the file's stat, the Git stat set at the start and at the pin, and the cookie's write each hand off to it), so a request costs 0.3 ms p50 where the calling thread took 0.06 ms; that is composition's choice of where a stat runs (IDX-12), far inside plan §1.7's 100 ms freshness target.

- **The cookie** costs well under 0.1 ms through inotify, more than a thousand times inside plan §1.7's 100 ms freshness target; a request that needs a second cookie pays it twice. The 200 ms deadline (`ServiceConfig::new`) is never near.
- **The rescan** is the listing (the walk, `just bench-fs`) plus `git ls-files` plus the stats of every indexed file, 16 at a time on the pool: 96–120 ms on medium. The shell does not narrow a rescan with `git diff` and `status` (`changed_since`), which alone cost more (`just bench-git`: 39 ms for `status` on medium) than every stat does.

#### The settle in slices (IDX-09d)

The daemon settles a view a slice at a time (`SETTLE_SLICE`, 512 files, one background step each; `jfl-composition/src/daemon/views.rs`), so its loop is held for one slice, not the whole view, a rescan during the settle included since IDX-09e (below). `just bench-views` reports each slice's time (what the loop is held for), each write-back slice's, and a request on the opened file asked between each two slices; the full index's time leaves those requests out. `--settle-slice N` overrides the slice (a number above the view's files is the one build of before). A one-off probe drove the release `jfl lsp` on medium (fresh state directory, warm page cache, empty store): definitions back to back from the first answer for 1.5 s, then SIGTERM to the daemon, timed to its exit.

Each publish costs its slice, not the view: generations share the entries their build did not touch (`jfl_application::SharedIndex`, sorted chunks of up to 128 entries behind `Arc`s), and the publish's counts, its store check and the shell's count and deferred set are adjusted by the touched paths. Before that (review round 1), every slice copied, recounted and walked the whole index: about 3.5 ms a slice on medium with a warm store (+8.7 % and +11.6 % on the whole warm open, two runs), quadratic in the view, about +30 % projected on large's warm open.

Measured 2026-11-24 on the 4 vCPU Xeon @ 2.10 GHz VM, **not quiet**: the other lane's work and this lane's Apalache ran throughout, load 2.9 to 4.6. Medium spring-framework (9,294 files), shared-index build, two rounds alternated:

| slice | settle slices | each slice p50 / p95 (empty store) | whole view published, empty store | warm store: whole view (6 opens) | warm store: the settle alone | a request between slices p50 / p95 |
|:--|--:|--:|--:|--:|--:|--:|
| one build (before) | 1 | 4,075–4,291 ms: the loop held for all of it | 4,470 / 4,284 ms | 637–754 ms, median 720 | 421–495 ms | none answered until the end |
| 512 (the daemon's) | 19 | 166–240 / 299–307 ms | 4,350 / 3,538 ms | 643–754 ms, median 723 | 19 × 22–27 ms = 420–510 ms | 1.6–2.4 / 3.5–11.4 ms |

The `jfl lsp` probe, slice 512, three runs at load 4.6: first answer 193–220 ms; 6 or 7 definitions during the settle, each p50 217–268 ms, p95 and max 350–421 ms (each waits for the slice it arrives in); SIGTERM to exit 239–354 ms. Before, a request or SIGTERM behind the settle waited for the rest of it: up to the whole one-build time above. An earlier probe at load 2.6 to 3.0, with the index copied per slice, gave 207–222 ms p50 and 187–199 ms to exit.

- **Full index:** within noise of the one build, cold and warm: the alternated rounds cross on the empty store, and the warm-store open and its settle alone match to within a few percent (median 723 against 720 ms).
- **Large, projected** (elasticsearch, 33,850 files, about 9 s for the whole settle on four threads quiet): 66 slices of about 140 ms (its files are larger: 9.9 KB mean against 5.8), a request or SIGTERM waiting at most about one slice while no rescan is due. A slice's fixed cost no longer grows with the view (a publish copies one pointer per chunk of 64 to 128 entries, a few hundred on large, and walks only the touched entries), so the per-slice overhead stays at medium's, within noise.
- **Quiet numbers are owed:** the slices here are about twice the quiet machine's (the 2.2 s quiet full index makes a 512-file slice about 120 ms).

#### Several worktrees asked at once (IDX-56)

Before, a slice was read only when no question waited, and always for the first view by path. With three or more agents asking
without a pause a question always waits, so the views stayed as their opens left them. Now a slice follows a question
answered, for the view asked about last, held back once questions have to wait for a second (then one every two seconds).

Measured 2026-12-23 on the 4 vCPU Xeon @ 2.80 GHz VM, **not quiet** (another lane's gates and benches throughout, load 6.5 to 9.2), large
elasticsearch, worktrees of one repository under `.claude/worktrees/`, on tmpfs, one `jfl lsp` client each over one cold daemon, asking definition and hover in turn with no
pause; one run each:

| worktrees | first right definition, before | after | every view whole, before | after | longest answer, before | after |
|:--|--:|--:|--:|--:|--:|--:|
| 1 | 11.5 s | 9.8 s | 58.4 s | 60.0 s | 2.1 s | 2.0 s |
| 3 | 18.1, 64.6, 72.4 s | 14.9–15.9 s | 74.9 s | 50.7 s | 2.0 s | 3.0 s |
| 9 | none in 400 s | 21–25 s | none in 400 s | 77.5 s | 5.9 s | 8.0 s |

- **The longest answer is the ninth worktree's first one**, behind eight opens of about 0.7 s each; `jfl lsp` gives up at 8 s, which two of the nine met once in the run above. Four alternated
  rounds of the first answers alone: the ninth came after 6.4 to 8.0 s before and 6.8 to 7.9 s after. With a slice after
  every question and no bound it was 7.6 to 8.0 s, and seven of the nine clients had an error in the long run.
- **A question alone waits as before:** one client leaves the queue empty, so the slices ran between its questions already.

#### The first references of a new worktree (LSP-09)

The first question is `textDocument/references` on a class, in a worktree nobody asked about before, with an empty store. Before, it was
answered from the files read so far. Now the files that write the class's name are looked for and indexed first, and the answer waits.

Measured 2026-12-23 on the machine, load and corpus of the section above; one run each through `jfl lsp`:

| class (places of the name) | first answer, before | first answer, after |
|:--|:--|:--|
| `ShardRouting` (4,026, in 576 files) | 1.3 s: 394 known | 6.4 s: all 4,026 known |
| `Settings` (over the cap of 20,000, in 5,581 files) | 1.2 s: 376 known | 7.3 s: the error (3,352 files left); asked again, all 20,000 at 15 and 22 s in two runs |

- Known is `exact` and `possible` together; what is sent is every `exact` one and the 50 nearest others.
- **A proof may need files that do not write the name:** `ShardRouting`'s first list had 276 `exact`, the settled view's 359. The rest are
  among its `possible`.
- **A very common name, view settled:** proofs used up the 2 s before the other files were read, so five lists of `Settings` in a row knew 7,473 to
  9,525 of the 20,000. With every text read before the first proof all five knew every one, in 2.2 s as before.
- **The others wait longer:** a hover in a second session, beside one that asks for lists without a pause while a worktree of 20,003 small
  files is indexed, had p50 204 and 127 ms before IDX-56 and this and 663 and 678 ms after both (two runs each; the longest 0.8 to 1.3 s in
  each). It is the slices that now run between questions (IDX-56), about two of them to a hover: with IDX-56 alone the p50 was 1.4 s, with
  this too 0.8 s (two runs each, 2026-12-24, load 4 to 5). Ending the look for the name after two slices' worth of files changed nothing that
  could be measured. A smaller slice would shorten the wait and lengthen the indexing; it was not tried.

#### The first symbol search of a new worktree (LSP-21)

`workspace/symbol` is the first question after `initialize` and one opened file, in a worktree nobody asked about before, with an empty store.
Before, it was answered from the files read so far. Now a name that is not among them is waited for, and the file called by it is read first.

Measured 2026-12-24 through `jfl lsp` (a script outside the repository) on a 4-CPU VM, load 4 to 5 with another lane building; release builds of
LSP-20's commit and of this change in turn, medians of three runs (large: of two):

| corpus, query | before | after |
|:--|:--|:--|
| small, exact name | 46 ms: `[]` | 117 ms: found |
| small, prefix / camel humps | 51 / 47 ms: `[]` | 506 / 470 ms: 100 hits, the name among them |
| small, a name that does not exist | 68 ms: `[]` | 537 ms: `[]`, every file read |
| small, empty | 62 ms: 100 hits | 52 ms: 100 hits |
| medium, exact name | 106 ms: `[]` | 147 ms: found (both declarations) |
| medium, prefix / camel humps | 106 / 119 ms: `[]` | 2.2 / 3.6 s: 100 hits, the name among them |
| medium, a name that does not exist | 131 ms: `[]` | 3.5 s: `[]`, every file read |
| medium, empty | 136 ms: 100 hits | 125 ms: 100 hits |
| large, exact name | 0.5 s: `[]` | 0.6 s: found |
| large, prefix | 0.6 s: `[]` | 5.1 s: the error, which names the class and its file |
| large, a name that does not exist | 0.6 s: `[]` | 5.2 s: the error |

- **Each `[]` before was wrong** but the ones for the name that does not exist, which nothing told from the others.
- **A prefix waits for the whole view:** no file is called by it, so nothing says which to read first. Small was whole after 0.5 s, medium after
  2.0 to 4.0 s, large after 15 to 24 s. Until then a search on large that is not for an exact name fails after 5 s, however often it is asked.
- **After a hover** (medium), the first search found one like name before, never the one asked for; after, 0.1 s for the exact name and 2.6 to
  2.7 s for the others, none an error.

#### Rescans during a settle (IDX-09e)

A rescan due while a settle has files left leaves them to the slices (the model's `reconcileStart` with its `leave`): it lists and stats the view, reads what changed elsewhere and the files waiting requests need, and publishes; the slices read the rest. Before, it read every deferred file in one build, in the settle's step or inline in the request that found it due. `just bench-views` ends with the triggers it can drive, on a scratch repository of the checkout's `.java` files with a linked agent worktree (`.claude/worktrees/bench`, the target layout, whose `HEAD` lives outside its root), each on a fresh service with an empty store after one slice: a commit in the worktree (no watcher event; the request's stat sees it and runs the rescan inline), a build file written (a hint naming no `.java` file, which the shell takes as it takes a `.git` change), and a `.java` file created and asked for (the request's part finds it unknown and escalates to a rescan). A lost watch and an overflow are not driven (the bench cannot make the kernel drop a watch or overflow its queue); they set the same rescan, and the component tests cover the path. A one-off probe (as IDX-09d's) drove the release `jfl lsp` on a copy of the same worktree: a definition opens the view, the trigger, definitions back to back for 1.5 s, then SIGTERM to the daemon, timed to its exit.

Measured 2026-11-24 on the 4 vCPU Xeon @ 2.10 GHz VM, **not quiet** (the other lane's gate ran throughout, load 2 to 4.5), medium spring-framework (9,294 files, 8,775 deferred at the trigger), slice 512; before is origin/main with the same bench, two rounds each (the `jfl lsp` probe three):

| trigger | before: the trigger's request | after: the trigger's request | after: longest hold, any step | after: settle steps, p50 | full index, after (before, the request's build included) |
|:--|--:|--:|--:|--:|--:|
| commit in the linked worktree | 2,659–3,030 ms, 8,775 files read inline | 92–99 ms, none read | 218–242 ms | 19, 154–158 ms | 2.8–3.3 s (3.1–3.2 s) |
| build file written (a hint) | 2,381–3,553 ms, 8,775 read | 100–110 ms, none read | 240–258 ms | 19, 143–155 ms | 2.8–2.9 s (2.5–3.7 s) |
| `.java` file created and asked for | 3,542–3,625 ms, 8,775 read | 97–98 ms, none read | 195–256 ms | 19, 145–153 ms | 2.6–3.0 s (3.7 s) |

Over `jfl lsp` (three runs of each): the first definition after a commit took 3,748–4,620 ms before and 102–307 ms after; after a build file, 3,816–3,967 ms before and 193–201 ms after. After, the definitions during the rest of the settle took p50 193–288 ms and p95 288–399 ms (each waits for the slice it arrives in), and SIGTERM to exit 160–534 ms (one slice and its write-back step). Before, a SIGTERM or a frame behind the inline build waited for all of it.

- **Full index:** within noise of before (the settle reads the same files, a slice at a time).
- **Large, projected** (elasticsearch, 33,850 files): before, the request that found the rescan ran about 9 s of reads inline, past the 8 s call budget. After, it runs the rescan's listing and its stats of the files not left (the `sync` rescan, which stats every file, takes 98–110 ms on medium, about 0.4 s projected on large) and the reads of its own files: a few hundred milliseconds, and each later step one slice (about 140 ms quiet).
- **Still whole:** `sync` reads every deferred file in its rescan (its barrier waits for them anyway; the daemon does not serve `sync` yet, and when M2's CLI does, it should answer from the background steps).

### The queries (IDX-10, `just bench-queries`)

`crates/jfl-composition/benches/queries.rs` opens and settles the corpus's view through the view service over the real adapters (as `view_service.rs` does: four pool threads, a scratch store), then measures each query over the published generation:
- **The first query of a generation** builds its name tables (`QueryCache`: every declaration by simple name, the types apart, each type's members by parent, the distinct names laid out for the symbol scan): what the first query after each publish pays.
- **Definition and hover** at 200 reference sites picked by a fixed seed from the view's summaries: the query alone (the request already pinned), and the request plus the query (stat, cookie through inotify, pin, query; plan §1.7's `jfl def` row adds the carrier's framing and IPC to this). The tally says what the definitions answered.
- **The syntax facts** a definition proves `exact` from (IDX-10 slice 2), over every file of the view with a reference site: the parse alone, the parse and one site's walk (what each definition pays, design (a), taken), and every site's walk beyond the parse, summed (what keeping the facts in the summary would add to indexing, design (b), not taken); one thread.
- **Workspace symbols** for 50 type names picked by the same seed: their first three letters, the whole names, their humps' initials, one letter; and the prefixes with a limit of one, which leaves the scan and a single file read (the rest of a default answer, 100 symbols, is the reads of their files' text, checked against the generation's keys).

Measured 2026-11-19 (IDX-10, as committed: resolved names gated to `possible`) on the 4 vCPU Xeon @ 2.10 GHz VM, the other lane idle, load 0.3 to 0.6; three runs of each corpus, the median run's numbers (the others within 0.3 ms on definition and 1.5 ms on symbols); the other symbol kinds were not rerun after the gate, which does not touch them (last run: limit 1 4.6, 6.5 / exact 3.7, 8.4 / humps 4.8, 11.0 / one letter 9.9, 13.3 ms on medium):

| corpus | name tables built | definition alone (p50, p95) | request and definition (p50, p95) | hover alone (p50, p95) | symbols, prefix (p50, p95) |
|:--|--:|--:|--:|--:|--:|
| small junit-framework (1,813 files) | 10.9 ms | 0.17, 0.60 ms | 0.51, 1.09 ms | 0.16, 0.64 ms | 3.9, 5.1 ms |
| medium spring-framework (9,294 files) | 79.2 ms (74–82) | 0.21, 2.30 ms | 0.55, 2.67 ms | 0.18, 2.23 ms | 9.0, 12.1 ms |

What the 200 definitions at reference sites answered (the same picks every run): small 0 exact, 125 possible only, 32 outside the index, 43 unresolved; medium 0, 123, 33, 44. No reference site is on the allowlist of `exact` (only a declaration's own name is), so none is `exact` by design until the syntax-tree resolver; the scope rules' candidate is among the `possible` hits. Before the gate the rules called 46 of the medium sites (66 of small) exact, and the first version 66 (80); two reviews with javac as the oracle showed the rules wrong on constructs they misread.

**Slice 2, the syntax-tree resolver** (2026-11-23, the same VM, three runs of each corpus, the median of each figure; symbols unchanged within noise): what the 200 definitions answered, small 37 exact, 88 possible only, 32 outside, 43 unresolved; medium 34, 89, 33, 44 (javac checks every `exact` over the fixture projects: `jfl-adapter-java`'s `tests/definitions/main.rs`). A definition now parses the request's file when its site's shape could be proved (not a qualified site behind anything but `this.`, not a method reference):

| corpus | definition alone (p50, p95) | request and definition (p50, p95) | hover alone (p50, p95) | a file's parse (p50, p95, max) | parse and one site's walk (p50, p95, max) | every site's walk, summed (design (b)) |
|:--|--:|--:|--:|--:|--:|--:|
| small | 0.83, 6.5 ms | 1.18, 6.9 ms | 0.75, 6.8 ms | 0.13, 1.05, 8.8 ms | 0.11, 0.99, 8.4 ms | 1.5 s beside 0.53 s of parses (1,790 files) |
| medium | 1.02, 7.5 ms | 1.35, 8.1 ms | 0.94, 8.1 ms | 0.18, 1.38, 36 ms | 0.16, 1.31, 33 ms | 14.2 s beside 3.5 s of parses (9,211 files) |

The slice's first version (one run each, 2026-11-19) took 3.1 and 15.4 ms alone on medium (small 2.2, 9.9 ms): it parsed for every site, and its walk out to the unit asked each node for its parent, which tree-sitter answers by descending from the root again (quadratic in depth). A definition picks files by site, so larger files weigh more than in the per-file columns; the largest medium file with sites (316 KB) parses in 34–55 ms, inside definition's 300 ms deadline. The slice 1 rows above are the floor without the parse; against them this is a regression past ADR 0031's 10 %, which the owner accepted on 2026-11-24 (the card).

Against plan §1.7 (the rows measured end to end through a carrier from M1; these are the in-process floor):
- **`jfl def` / `jfl hover`, warm (medium), p50 < 20 ms, p95 < 50 ms:** the request and the query take 1.35 ms p50 and 8.1 ms p95 with slice 2's parse (0.55 and 2.7 ms without it). The first query after a publish added the tables' build, 74–82 ms on medium, which alone was over the p95; since IDX-18 the tables are made from the previous generation's, 1.8 ms p50 with the definition (below).
- **`jfl sym` prefix query, warm (large), p95 < 50 ms:** 12.1 ms p95 on medium for a default answer of 100 symbols, about half of it the reads of the listed symbols' files; the scan grows with the distinct names (96k identifiers on medium), so large (3.6 times the files) projects to about 25–35 ms. Not measured on large here (the corpus is not cached in this sandbox).
- **`fst` was weighed for the symbol scan** (ADR 0025) in a one-off measurement outside the repository on the medium corpus's 96,046 distinct identifiers: a set built in 91–122 ms (plus 7–16 ms to sort the names first), against prefix queries of 0.13 ms where a linear prefix-and-subsequence scan takes 3.6 ms. The names are rebuilt with every generation, so the build would land on the first query after each publish, and the camel-hump search the card asks for is not a prefix or a Levenshtein automaton: not taken (the card's `Decided`).

#### References (IDX-11, the last part of `just bench-queries`)

Fifty method declarations picked by the same seed among names that 200 or more reference sites of the view use (common) and fifty among names 1 to 10 sites use (rare); at each, the references query alone (the request already pinned) and hover, which counts the declaration's references. A references answer scans every indexed summary's sites for the name (a few milliseconds on medium, the floor of a rare name), reads the text of each candidate's file (checked against the generation's key), and parses the provable ones' files for the proof of `exact`; hover counts from the scan and reads only the declaration's own file.

Measured 2026-11-24 on the same 4 vCPU VM, with another lane possibly building beside it; the median of three runs of each corpus with the code as committed (earlier runs while it settled: medium references common 18.8–28.3 ms p50 and 76–115 ms p95 over four, small 5.6–6.4 and 27–37 ms over three; hover on a declaration read every candidate's file then, 22–28 and 84–117 ms on medium's common names, past the `jfl hover` row, so it now counts from the scan):

| corpus | references, common names (p50, p95, max) | references, rare names (p50, p95) | hover on a declaration, common (p50, p95) | hover on a declaration, rare (p50, p95) |
|:--|--:|--:|--:|--:|
| small junit-framework | 6.5, 41.9, 87.7 ms | 1.24, 5.6 ms | 1.46, 4.4 ms | 1.07, 3.6 ms |
| medium spring-framework | 24.1, 104.6, 118.9 ms | 6.0, 13.4 ms | 11.2, 16.1 ms | 5.7, 9.9 ms |

What they answered (the same picks every run): on small, the common names' 50 answers held 3 exact and 9,915 possible sites (the widest name 2,137 sites), 40 complete, 10 incomplete because the method may be used without its name (a supertype outside the index, `Object`'s names); the rare names 46 exact, 123 possible, 39 complete. On medium none is complete: every answer says `annotation processors may generate sources` (spring-framework imports `jakarta.persistence` and `javax.inject`, on the card's list of known processors), and 28 of the common and 24 of the rare also `the target may be used without its name`; 3 exact and 39,371 possible for the common names (widest 8,265 sites), 6 and 138 for the rare. Definition and hover at reference sites are unchanged against main on the same day (definition alone 1.16, 9.9 ms against main's 1.22–1.36, 8.7–9.8 ms; both above IDX-10's 2026-11-23 figures, the VM's day).

Against plan §1.7's **`jfl refs`, warm, a widely used method (medium), p50 < 100 ms, p95 < 300 ms** (deadline 2 s): 24.1 ms p50 and 104.6 ms p95 in process, before a carrier's framing and IPC; the `rg` floor is 0.04 s for a whole-tree scan. The large tier (elasticsearch) was not measured: its corpus is not cached in this sandbox, and its references path (sites from the store through the name postings, plan §5.5) is not built yet (the card's Left).

#### The size of an LSP answer (LSP-03, `just bench-queries`)

For each references answer above, and for fifty seeded type declarations and fifty method declarations asked for their implementations, the lengths of `exact` and `possible` and the bytes of the JSON result `jfl lsp` sends: `textDocument/references` in `exact` mode (the `exact` hits alone) and in `superset` mode (`exact`, then `possible`; `textDocument/implementation` sends the same). A location is about 240 bytes with an absolute `file:` URI (about 60 tokens). Measured 2026-12-21 on small (junit-framework), sandbox, one run (the picks are seeded, so the sizes repeat; the times are one run's):

| answers | `exact` (p50, p95, max) | `possible` (p50, p95, max) | `exact` mode bytes (p50, p95, max) | `superset` mode bytes (p50, p95, max) | query alone (p50, p95) |
|:--|--:|--:|--:|--:|--:|
| references, common names | 0, 0, 2 | 149, 555, 1,519 | 2, 2, 456 | 35,694, 133,978, 362,716 | 6.9, 56.3 ms |
| references, rare names | 0, 5, 9 | 1, 8, 9 | 2, 1,196, 2,134 | 721, 2,134, 2,243 | 1.4, 4.5 ms |
| implementations, types | 0, 0, 1 | 0, 4, 300 | 2, 2, 243 | 2, 954, 73,294 | 3.6, 7.4 ms |
| implementations, methods | 0, 0, 0 | 0, 1, 8 | 2, 2, 2 | 2, 244, 1,992 | 3.2, 5.5 ms |
| implementations, widely used types (200+ sites) | 0, 1, 16 | 1, 300, 300 | 2, 245, 3,951 | 236, 73,294, 73,321 | 9.6, 75.7 ms |

Before SEM-03's resolver almost every reference to a widely used name is `possible`: `exact` mode answers `[]` (2 bytes) for those, and `superset` costs about 9k tokens at the median and 33k at p95. DEC-06 settled that trade on 2026-12-21: `superset`, with `possible` cut to the 50 nearest by default (ADR 0040, plan §2.5; the "default" row below). The `superset` column here is the whole list, which a client gets with `referencesLimit` 0. The implementation rows are the reviews' fixes (same day): local and lambda-body classes, which have no recorded header, are listed as `possible` from every file that uses the type's name, read as code with comments and literals blanked, so each answer reads those files (types p50 1.2 to 3.6 ms, p95 4.2 to 7.4 ms). The widely used types row (the 50 seeded picks among types whose name 200 or more sites use) is that cost's worst case, like references to a common name: p95 76 ms, inside plan §1.7's `refs` row (p95 300 ms).

#### A cut list: `referencesLimit` and the proximity order (LSP-07, `just bench-queries`)

For the same references answers, asked as a `superset` session of `jfl lsp` asks (each `possible` hit ranked by proximity: the asked file, its package, the files importing the declaring type, the rest), the bytes of `textDocument/references`' JSON result with `initializationOptions.referencesLimit` 25, 50 and 100, how many answers each cuts, and where the hits fall. Measured 2026-12-21 on small (junit-framework), sandbox (the picks are seeded, so the sizes repeat; about 4 bytes a token):

| common names (200+ sites), 50 answers | bytes (p50, p95, max) | about tokens (p50, p95) | answers cut |
|:--|--:|--:|--:|
| `exact` mode | 2, 2, 456 | 0, 0 | — |
| `superset` whole (`referencesLimit` 0) | 35,694, 133,978, 362,716 | 8.9k, 33.5k | — |
| `superset`, `referencesLimit` 25 | 5,714, 6,278, 6,545 | 1.4k, 1.6k | 37 |
| `superset`, `referencesLimit` 50 | 11,267, 12,268, 12,673 | 2.8k, 3.1k | 34 |
| `superset`, `referencesLimit` 100 | 22,653, 24,321, 24,559 | 5.7k, 6.1k | 30 |
| **default** (no `initializationOptions`, DEC-06) | 11,267, 12,268, 12,673 | 2.8k, 3.1k | 34 |

The default row was added and the bench rerun with DEC-06 (2026-12-21, 4 vCPU Xeon @ 2.30 GHz, another lane building beside it, one run): every size above repeated, and the default equals `referencesLimit` 50, on the rare names too (721, 2,134, 2,243 bytes, none cut). The ranked query took p50 4.2 ms, p95 26.8 ms on common names and 1.1, 2.6 ms on rare ones, within the noise of LSP-07's run: the cut is made after the query.

The rare names (1 to 10 sites, `possible` max 9) are never cut. The common names' `possible` hits by group (p50, p95, max): the asked file 1, 60, 60; its package 10, 148, 171; files importing the declaring type 0, 269, 1,371; the rest 0, 486, 551. The query asked with and without the ranks, in turns (each order first on half the picks, since the second finds the texts read): common names p50 3.6 and 4.3 ms, p95 37 and 47 ms; rare names p50 1.0 and 1.2 ms, p95 2.8 and 4.7 ms; the ranking (a package comparison and an import scan per candidate file) is below the run's noise (the same picks before LSP-07, unranked: 5.8, 31.0 ms and 1.3, 3.4 ms). In the bench's output "references, X, query alone" keeps its meaning from before LSP-07, the unranked query, and "query alone, possible ranked by proximity" is the ranked one. What the agent reads may be smaller than the JSON: Claude Code formats a `findReferences` result itself (`doc/plugins.md`).

#### The speed gaps before M1's bench gate (IDX-18)

Three gaps against plan §1.7 on medium: the first query after each publish rebuilt the generation's name tables; every definition and hover parsed its file again; and the full index after a page-cache drop was over 2.5 s (now IDX-19's). `just bench-queries` gained the rows that show the first two:
- **after an edit**, on a scratch repository of the checkout's `.java` files made under cargo's `CARGO_TARGET_TMPDIR` and removed after (the pinned corpus is never written; a run cut short leaves only the scratch directory, which the next run removes): its view opened and settled on a service of its own, then a file rewritten (a comment appended), then a definition at a picked site, whose request reconciles and publishes the edit and whose query makes the new generation's name tables; the file put back, the same again. Ten files, each twice (20 samples); the row says how many tables were updated and how many built afresh. The scratch repository costs 3.3–7.0 s to make on medium (copy, `git add`, commit) and 3.5–3.9 s to settle, outside every timed row; it raises the bench's peak RSS by about 75 MiB (its own view, dropped after).
- **same-file definitions:** twenty files with ten or more sites, picked by seed, their ten sites asked in a row, twice. The first pass parses each file at its first site that reads syntax facts and, with the cache, walks the kept tree at the rest; the second pass finds every tree kept. Without the cache both passes parse at every such site. The random sites above rarely ask one file twice, so they hide a cache of parsed trees.
- **`--memory`** (a fresh process, nothing else): what the name tables of the settled view add to the resident set, then what a full cache of trees adds, filled with the view's largest files up to the cache's bounds.

Measured 2026-11-25 on the 4 vCPU Xeon @ 2.10 GHz VM (15 GB), the neighbouring lane mostly idle: load 1.4 to 2.2 at the start of each run. Before is the library of 47f1fce (IDX-17's and IDX-12b's commits) with the same bench file; before and after alternated, three runs of each corpus, the median of each figure (the same-file rows: the run with the median p50). Every definition tally is identical before and after (small 37 exact, 88 possible only, 32 outside, 43 unresolved; medium 34, 89, 33, 44).

| p50 / p95, ms | small before | small after | medium before | medium after |
|:--|--:|--:|--:|--:|
| first query of a fresh cache (builds the tables) | 13.5 | 12.6 | 106.1 | 94.2 |
| after an edit: definition alone (the tables made) | 13.9 / 27.7 | **1.3 / 6.8** | 104.2 / 137.2 | **2.7 / 7.0** |
| after an edit: request (reconcile, publish) and definition | 16.0 / 36.8 | **3.0 / 14.6** | 109.9 / 159.7 | **5.5 / 48.0** |
| definition alone, random sites | 1.11 / 9.2 | 1.24 / 7.9 | 1.52 / 11.5 | 1.39 / 9.0 |
| definition, request and query | 1.62 / 9.7 | 1.78 / 8.4 | 2.15 / 11.9 | 1.96 / 9.6 |
| hover alone, at the definition's site just asked | 1.19 / 9.8 | **0.39 / 1.0** | 1.49 / 10.9 | **0.43 / 2.4** |
| same-file definitions, first pass | 0.49 / 1.40 | **0.20 / 0.94** | 0.58 / 3.3 | **0.24 / 2.8** |
| same-file definitions, the same sites again | 0.46 / 1.34 | **0.16 / 0.43** | 0.55 / 3.2 | **0.21 / 1.5** |
| references, common names | 7.6 / 38.8 | 6.9 / 40.4 | 25.8 / 92.9 | 25.8 / 92.5 |
| references, rare names | 1.82 / 6.5 | 1.75 / 6.4 | 12.9 / 22.4 | 11.8 / 20.9 |
| hover on a declaration, common names | 2.4 / 6.2 | 2.2 / 4.5 | 14.3 / 19.7 | 14.1 / 19.3 |
| workspace symbols, prefix | 4.2 / 5.7 | 4.1 / 5.9 | 9.7 / 13.9 | 8.7 / 12.5 |
| bench process peak RSS at the end (MiB) | 82 | 87 | 428 | 432 |

An earlier series the same morning, under the other lane's gate (load 2.8 to 5.0, the edit rows then on the corpus checkout itself), gave the same picture: after an edit 93.2 / 117.7 ms before and 1.8 / 6.9 ms after on medium; hover at the site just asked 1.35 / 10.7 and 0.32 / 2.2 ms; symbols prefix 8.6 / 10.9 and 8.9 / 13.4 ms (noise in both directions).

- **The first query after a publish** now costs the generation's diff, not the view: the snapshot is made from the previous generation's (a merge of the two path-ordered file lists; unchanged entries moved, the changed files' declarations taken out and put in, every hit renumbered only when a file was added or removed before it). All 20 edits of each run were updates, none a fresh build. 2.7 ms p50 on medium includes the definition itself; before, the tables alone took 92 to 106 ms, over the `jfl def` row's 50 ms p95 and inside every freshness lag. Large's projection drops from about 260 to 330 ms to a few milliseconds, since the diff's cost follows the files changed and one linear pass over the 34k entries. The fresh build is unchanged within noise (one map of names to slots now holds each name's declarations and its types, where two maps and a copied scan table did). Past half the files changed (a branch switch) it builds afresh.
- **Parsed trees are kept** (16, and 64 since PREC-11, at most 1 MiB of text): a later site of the same file is a walk. Hover after a definition at the same site, and the sites of one file asked in a row, take a quarter to a half of what they did; the random sites are unchanged within noise (a random site rarely meets a kept file). References parse their candidates' files through the same cache, which a common name's hundreds of files cycle through, so they gain nothing.
- **Memory** (`--memory`, one fresh process each, the earlier series): the name tables add 20.2 MiB on medium (20.5 before) and 3.6 MiB on small (3.5), about 75 MiB projected linearly to large against the 250 MB syntax tier: unchanged by this card, and the snapshot is now changed in place, so an update never holds two. A full tree cache of the largest files added 13.6 MiB on medium (7 trees, 1 MiB of text) and 11.2 MiB on small (16 trees, 1 MiB), about 11 to 14 times their text (the parses' own garbage included). That is a typical figure, not a bound: a tree's size follows its nodes, so the worst case is linear in the 1 MiB text bound with a larger multiple for a file of tiny tokens, and never more than one fresh parse of the same texts allocates. 16 trees of medium's mean file (6 KB) hold about 1 MiB. Before the byte bound was set, 2 MiB of text held 34 MiB, so the bound is 1 MiB.

**The cold full index** (`just bench-views medium cold`, the same run conditions, alternated): before 3,032 ms median (3,032, 2,848, 3,052; an earlier triple at load 3 to 4.7: 4,069 to 6,056 ms), after 2,883 ms (2,788, 3,076, 2,883): the indexing path is unchanged, so these are the same code under a loaded machine, which cannot tell 2.74 s from 2.5 s. The first answer stayed 351 to 445 ms; small 526 to 554 ms whole. Warm page cache, empty store, medium: 2,595 ms before and 2,398 ms after (one run each); a warm store's whole view 784 to 850 against 686 to 861 ms.

Where a cold open's time goes (`/usr/bin/time` over three cold opens of medium, load 3.6 to 4.7): 26.0 s of user and 9.6 s of system CPU, 8.7 s and 3.2 s an open, against 6.4 to 6.7 s of user time for the parse and summary alone on one thread (`just bench-syntax`); 188k voluntary and 90k involuntary context switches (about 63k and 30k an open, near seven per file: the stat, read and parse hand-offs to the pool and their wake-ups, and the store's writes after the publish); 165 major page faults; 309 MiB read from the disk (about 103 MiB an open: the sources, their directories and inodes, and the binary's pages). Thin LTO with one codegen unit (`--profile bench-tool`), which E1 found 6 to 11 % faster, gave no gain on `just bench-syntax medium`, alternated twice: one thread 6,500 and 6,680 ms against 6,411 and 6,534 ms; the parse is tree-sitter's C, which Rust's LTO does not reach. What remains is on IDX-19's card.

#### The cold full index (IDX-19)

`just bench-views SIZE cold` now prints, under each open, what each part cost the process: user and
system CPU, voluntary and involuntary context switches and bytes read from the disk up to the
first answer, in the settle and in the write-back, the machine's steal time (a neighbour's CPU),
and the RSS after the open (`/proc`). `--runs N` sets the number of cold opens (three by default).

**The profile** (medium, 4 vCPU Xeon @ 2.10 GHz VM, 2026-11-25, 4 pool threads, per cold open):

| part of the open | wall | user CPU | system CPU | switches (voluntary / involuntary) | read |
|:--|--:|--:|--:|--:|--:|
| to the first answer | 370 ms | 0.1 s | 0.23 s | 9k / 0 | 31 MiB |
| settle (the full index) | 2.45 s | 7.3–7.9 s | 0.8–1.0 s | 36k / 20k | 71 MiB |
| write-back (after the publish, outside the row) | 0.6–2 s | 0.4–0.6 s | 1.7–4.7 s | 21k / 2k | 0–2 MiB |

IDX-18's 3.2 s of system CPU an open was mostly the write-back, which the row leaves out. The
first answer is waits on the disk (the watch's walk of 2,800 directories on one thread, then the
listing's `lstat`s); the settle is the parse with the CPUs idle while a pool thread waits on a cold
read. Per file the settle made a `stat` and a read hand-off and a parse hand-off (about three
context switches); callgrind over 400 medium files (glibc) gave the parse 67 % of the instructions,
the cursor walk 12 %, `malloc` and `free` about 6 %, declarations 4 % and reference sites 3 %.

**What changed, each measured alone against the one before it** (alternated, three opens each, the
same machine state; the load average was 1 to 3.5 and the steal 0.1–0.2 s an open throughout, so
read each pair, not the absolute values across pairs):

| change | whole view (medium, cold) | first answer | kept |
|:--|--:|--:|:--|
| before (2ed1547) | 2,700–2,860 ms | 330–410 ms | |
| prefetch: each settle slice asks the kernel to read its files and the next slice's (`posix_fadvise(WILLNEED)`, `SourceTree::prefetch`, a hint) | −150 to −220 ms (four pairs: 2,900 → 2,720, 2,780 → 2,560, 2,700 → 2,560, 2,720 → 2,490) | same | yes |
| mimalloc as the global allocator, `override` (tree-sitter's C too); Linux only | −90 to −240 ms (five pairs, e.g. 2,560 → 2,390, 2,490 → 2,260); settle user CPU 7.3 → 6.4 s | same | yes |
| the watch's directory walk on `ignore`'s parallel walker | −110 to −120 ms (2,290 → 2,190, 2,350 → 2,230) | −100 to −120 ms (about 370 → 255) | yes |
| one hand-off for the stat and the read (a `stat_then_read` port call) | none (2,300 against 2,300; switches −10 %) | none | **no** |
| 32 files in flight instead of 16, with the prefetch | none | none | no |
| settle slices of 4,096 instead of 512 | none | none | no |
| glibc's `malloc` replaced by jemalloc (`LD_PRELOAD`) | −200 ms, like mimalloc | same | mimalloc instead (MIT, maintained, builds with `cc`) |

The prefetch asks for at most the read limit of each file (`posix_fadvise` over `MAX_SOURCE_BYTES` + 4
bytes, never a larger file's whole length), two settle slices at a time; it fills the page cache,
not the process, so `read_budget` does not govern it. mimalloc is the allocator on Linux only: every
measurement here is Linux's, and macOS keeps its system allocator until a `macos.yml` run measures
it. mimalloc with transparent huge pages (its default) held 50–70 MiB more resident memory for the
same speed, so `no_thp` is set; with `MIMALLOC_PURGE_DELAY=0` it gave its memory back at once and
lost the gain (2.6–2.7 s).

**Before and after** (2026-11-25, load 1.7 to 2.5, steal 0.2–0.4 s per three opens; before =
2ed1547's library with this bench, alternated three times, three cold opens each, median of the
nine; each run's value in brackets):

| corpus, page cache dropped, empty store | before | after |
|:--|--:|--:|
| medium, whole view published (plan §1.7: ≤ 2.5 s) | **2,800 ms** (2,846, 2,800, 2,756, 2,791, 2,848, 2,816, 2,743, 2,883, 2,774) | **2,289 ms** (2,192, 2,233, 2,413, 2,289, 2,300, 2,323, 2,296, 2,260, 2,270) |
| medium, first answer | 372 ms | 273 ms |
| medium, settle CPU (user + system) | 7.3–7.7 + 0.8–1.2 s | 6.4–6.9 + 0.7–0.8 s |
| medium, RSS after the open | 84–94 MiB | 110–115 MiB |
| small, whole view published (median of six) | 525 ms | 440 ms |
| small, first answer | 123 ms | 102 ms |
| small, RSS after the open | 27–31 MiB | 34–43 MiB |

The warm rows, one run each, the same session (`just bench-views medium`): empty store with a
warm page cache 2,386 → 2,165 ms whole, first answer 224 → 213 ms; a warm store's whole view
713–790 → 519–573 ms and its first answer 287–337 → 212–253 ms; the cookie round trip 0.079 /
0.141 → 0.079 / 0.193 ms (p50 / p95) and the whole request 0.296 / 0.450 → 0.287 / 0.396 ms;
the rescan with listing 116 → 90 ms; the rescans during a settle 2.2–2.9 → 2.0–2.8 s. The bench
process's RSS over that whole run (four views opened, the store written, 200 requests) was
lower with mimalloc: 201 MiB after the first open and 313 MiB at the end before, 136 and 281 MiB
after (peak 298). A single cold open's process holds 25 MiB more; a longer one, less.

Against plan §1.7 on this VM: the full syntax index of medium, cold, on four cores, is within
2.5 s with about 8 % to spare (2.19–2.41 s over nine opens). Where the rest goes: about 270 ms to
the first answer (the watch's inotify registrations, one round trip to `notify`'s thread each,
about 100 ms; the listing; `git`), and a settle of 6.4–6.9 s of user CPU over four cores, two
thirds of it tree-sitter's own parse. Large is not measured here (the corpus is not fetched in this sandbox): E1's medium-to-large ratio
(6.1×) projects about 14 s against the large row's 13 s, by files (3.6×) about 8.4 s; it is open
(LSP-06's card). What would take more: the extraction's share (the cursor
walk, a third of the instructions with declarations and reference sites), and batching the
inotify registrations (`notify` 8 adds each watch through its event loop; done since, IDX-45 below).

#### The cold index of the large tier (IDX-33)

**Before, on the bench runner, from a cold cache** (`bench.yml` run 51015828328 on 6ed187c, Intel Xeon
6975P-C, 4 CPUs, three opens each):

| | whole view published | first answer | settle: user + system CPU | read by the settle |
|:--|:--|:--|:--|--:|
| large (≤ 13 s) | **13,625, 13,896 and 13,937 ms: over** | 0.85 to 1.11 s | 47.0–47.3 + 1.4 s, 95 % of four CPUs | 387 MiB |
| medium (≤ 2.5 s) | 2,305, 2,244 and 2,277 ms | 0.25 to 0.26 s | 6.9–7.0 + 0.3 s | 70.7 MiB |

A cold disk costs large about 0.45 s against the warm run before it (below, "M1's rows"): the CPU is the limit.

**The profile.** Alone on one thread, large's 33,850 files (334 MB) cost 59.7 s of parse and summary, 0.46 s of
reads, 0.15 s of hashing and 0.12 s of stats (`just bench-views large`, on the loaded VM below: read the shares). The store is
written after the publish, outside the row. So the settle is the parse and the summary, and the four
threads wait for a CPU, not for a disk or each other. By instructions (callgrind over every 40th file of large
and every 10th of medium, parse and summary only, from a one-off program not in this repository):

| part | large | medium | large, after |
|:--|--:|--:|--:|
| tree-sitter's parse | 69.5 % | 68.4 % | 74.9 % |
| of which its lexer (`ts_lex` alone 14.7 %) | 29.8 % | 28.8 % | 32.1 % |
| the walk's steps (`goto_next_sibling` and the like) | 11.5 % | 11.7 % | 10.3 % |
| what a captured node is read for: fields, arity | 5.3 % | 4.8 % | 2.8 % |
| the walk's and the locals' own code | 2.7 % | 2.8 % | 2.8 % |
| declarations | 2.7 % | 3.8 % | 2.9 % |
| sorting and filtering the candidate sites | 2.2 % | 2.1 % | 0.7 % |
| the summary's builder, its name table | 2.2 % | 2.3 % | 2.3 % |
| scans of the text: nesting, `\u` escapes | 1.6 % | 1.7 % | 0.2 % |
| dropping the tree | 1.2 % | 1.2 % | 1.3 % |
| the rest | 1.3 % | 1.3 % | 1.8 % |

**Large has medium's shape.** It costs 1.8 times as much a file because its files are 1.7 times as long.

**What changed, each measured against the one before it** (instructions of the same samples; the summaries and
diagnostics of all 33,850, 9,294 and 1,813 files of large, medium and small are equal before and after, and so
are those of 14,024 of small's and large's files with random edits, 11,214 of them with syntax errors):

| change | large | medium | kept |
|:--|--:|--:|:--|
| step over imports, plain strings and character literals, which hold nothing the walk needs; look for the open class only at a `this(...)` or `super(...)` | −1.8 % | −1.8 % | yes |
| an argument list's arity from its child counts, walked only when it holds a comment or an error | −1.7 % | −1.1 % | yes |
| the scans of the text: brackets counted without branches, a backslash looked for words at a time | −2.2 % | −2.4 % | yes |
| candidate sites without a string in each, and one pass over the places excluded | −1.0 % | −0.9 % | yes |
| bare and type names kept in the walk's order, so only the other sites are sorted | −0.7 % | −0.6 % | yes |
| **all of them** | **−7.2 %** | **−6.6 %** | |
| no search for a call's object when its name comes first | 0.0 % | 0.0 % | no |
| step over modifiers without an annotation, and primitive types | −0.2 % | −0.1 % | no |

Wall time agrees: over ten alternated pairs of every 8th file of large on four threads, −6.8 % (median of the
pairs, −37 to +12 %; twelve earlier pairs −9.3 %); medium, twelve pairs of every 4th file, −3.7 % (−15 to
+9 %). Machine: 4 vCPU Xeon @ 2.10 GHz VM, 2026-12-22, another lane building beside it, load 5 to 8, so these confirm the direction
and not the size. `just bench jfl-instructions small`: `index` −7.3 %, `open` −7.1 %, no other operation worse.

**On the bench runner** (`bench.yml`, `job` `cold-index`, 2026-12-22; each opened three times from a cold cache, in ms.
Every settle read 387.1 MiB of large and 70.7 MiB of medium from the disk, with no CPU steal). The runner class is
`ubuntu-24.04` with 4 CPUs, and GitHub picks the processor: **compare rows of one processor only.** The budgets are
13,000 and 2,500 ms on the reference machine, which none of these is.

| processor | commit | run | large, whole view | large, first answer | medium, whole view | medium, first answer |
|:--|:--|:--|--:|--:|--:|--:|
| Xeon 6975P-C | 69c0ab9 (IDX-33) | 51064155843 | 12,923 / 12,940 / 12,997 | 935 / 876 / 964 | 2,039 / 2,090 / 2,088 | 171 / 201 / 199 |
| | 7662c13 (before IDX-45) | 51170255992 | 13,071 / 12,933 / 12,994 | 1,001 / 871 / 995 | 2,041 / 2,143 / 2,197 | 157 / 271 / 282 |
| | 3681912 (IDX-45) | 51180839447 | 12,906 / 12,926 / 12,921 | 670 / 739 / 771 | 2,054 / 2,086 / 2,088 | 190 / 201 / 202 |
| | 3681912 | 51182956591 | 12,658 / 12,775 / 12,759 | 629 / 727 / 732 | 2,131 / 2,067 / 2,075 | 193 / 197 / 198 |
| Xeon 6973P-C | 7662c13 | 51168951179 | **13,155 / 13,364 / 13,723** | 1,511 / 1,497 / 1,546 | 2,157 / 2,157 / 2,235 | 234 / 340 / 350 |
| EPYC 9V45 | 69c0ab9 | 51062939576 | 12,575 / 13,004 / 12,952 | 1,127 / 1,327 / 1,360 | 1,827 / 1,994 / 2,009 | 172 / 308 / 284 |
| EPYC 9V74 | 7662c13 | 51169549356 | **16,435 / 16,674 / 16,017** | 2,523 / 2,699 / 1,986 | **3,584 / 2,642 / 2,869** | 1,009 / 338 / 495 |
| EPYC 7763 | 69c0ab9 | 51061505513 | **20,598 / 20,861 / 20,730** | 1,580 / 1,777 / 1,777 | **3,197 / 3,433 / 3,383** | 238 / 402 / 397 |
| | 69c0ab9 | 51062188477 | **20,369 / 20,720 / 20,642** | 1,559 / 1,793 / 1,802 | **3,249 / 3,396 / 3,371** | 250 / 387 / 386 |
| | 69c0ab9 | 51063478596 | **20,671 / 20,984 / 21,059** | 1,591 / 1,822 / 1,819 | **3,181 / 3,459 / 3,393** | 252 / 399 / 401 |
| | 3681912 | 51181418175 | **20,073 / 20,287 / 20,266** | 1,248 / 1,472 / 1,427 | **3,276 / 3,316 / 3,298** | 203 / 318 / 320 |
| | 3681912 | 51182192552 | **20,305 / 21,050 / 20,960** | 1,279 / 1,612 / 1,506 | **3,252 / 3,354 / 3,307** | 185 / 334 / 322 |

Bold: all three opens over the budget. 69c0ab9 to 7662c13 is ten more commits (among them IDX-30 and IDX-39 to IDX-43).

- **IDX-33, on the 6975P-C:** large's median went from 13,896 to 12,940 ms, −6.9 %, as projected.
- **Large:** on the 6975P-C now under 13 s in six of six, by 0.6 to 2.6 %. On the 6973P-C and both older EPYCs it was over, on the
  EPYC 7763 by more than half. Which side of the budget it falls on is the processor's doing.
- **Medium is not within its budget on every runner:** it was on the Xeons and the EPYC 9V45, and was not on the EPYC 7763
  or 9V74. The earlier "within on the runner" came from one processor, the 6975P-C.
- **IDX-45** moves the first answer, not the whole view: its section below.

**The C code, three quarters of what is left** (instructions on large's sample; time as the median of 8 to 40
alternated pairs on one thread, load 3 to 8, spread tens of percent):

| build of tree-sitter and the grammar | instructions | time | |
|:--|--:|--:|:--|
| gcc 13 `-O3` (today's) | 0 | 0 | |
| gcc `-O2` | +4.9 % | +6 % | worse |
| clang 18 `-O3` | −3.8 % | +8 % | worse: fewer instructions, slower |
| `-march=x86-64-v3` | −0.1 % | −2 %, noise | nothing, and older CPUs lost |
| no stack protector, no control-flow protection | +1.4 % | +5 %, noise | nothing |
| profile-guided (gcc, trained on every 20th file of medium), over the changes above | −8.7 % | about −3 % on large, −13 % on medium | not before M1; REL-06 times it |
| one early exit for ASCII in the grammar's generated `set_contains`, over the changes above | −5.2 % | about −3 % on large, −6 % on medium | proposed upstream, not carried here |
| both | −13.0 % | about −12 % and −13 % | |

- **Profile-guided** optimisation changes the release build: the two C libraries are compiled twice, with a
  run of a few seconds between, by one compiler and at one object path (gcc finds a static function's profile by
  that path). It took about 2.5 minutes here, most of it building the crates again.
- **`set_contains`** decides whether a character continues an identifier by a binary search of 821 ranges, for every
  character of every identifier. The grammar's crate carries tree-sitter's own template header, so
  the fix belongs upstream; carrying it before a release has it would need a fork or a vendored copy.
  No release of either crate is newer than the pin (2026-12-22);
  tree-sitter's issue 6139 is open on it.

#### The first answer of a cold open (IDX-40)

Where it goes, in ms, three opens each, an empty store and a warm page cache (4 vCPU sandbox VM, other lanes
building, load 5.5 for large and 7.6 for medium, 2026-12-22, on 6921e98; from timers not in this repository):

| part | large | medium |
|:--|--:|--:|
| the watch: the walk of its directories and their registration | 514, 387, 403 | 104, 118, 120 |
| the listing | 149, 320, 168 | 45, 37, 39 |
| `git ls-files` | 74, 84, 69 | 19, 24, 28 |
| the listing's maps and union | 27, 35, 36 | 7, 7, 8 |
| what is read now and what later | 12, 13, 13 | 4, 3, 4 |
| the request's directory, read and parsed | 5, 16, 4 | 4, 4, 5 |
| registry and counts | 13, 21, 14 | 3, 3, 4 |
| the rest | under 2 | under 2 |
| **the whole first answer** | **808, 910, 732** | **194, 212, 225** |

In a later run the walk was 109 of the watch's 748 ms on large and 16 of 130 on medium (medians): the rest is the registrations.

Two prototypes, medians of 30 alternated rounds, load 2.5 to 10: indexing files while the first answer is made, three at a time, and
registering 256 directories a call.

| | large, first answer | medium, first answer |
|:--|--:|--:|
| neither | 1,332 ms | 224 ms |
| early indexing (941 files on large, 426 on medium) | 1,214 ms | 220 ms |
| batches | 870 ms | 134 ms |
| both | 1,036 ms | 150 ms |

Neither showed in the whole view's time, whose spread was tens of percent. Early indexing was not taken; the batches are IDX-45.

#### Watches registered in batches (IDX-45)

**The batch's size**, on large's 15,221 directories (the fs adapter's watch alone, medians of 15 alternated starts, load 5 to 6, from
a program not in this repository; "one" is the call for each directory from before):

| directories a call | one | 16 | 64 | **256** | 1,024 | 4,096 | all |
|:--|--:|--:|--:|--:|--:|--:|--:|
| the start | 408 ms | 353 ms | 360 ms | **350 ms** | 345 ms | 370 ms | 349 ms |
| its longest call | – | 10 ms | 11 ms | **13 ms** | 24 ms | 65 ms | 204 ms |

**The first answer**, from the request to its reply through the built `jfl lsp`, main (e61920d) and this change alternated, an empty
store and a warm page cache each time, the page's VM with other lanes building. "In a row" opens linked worktrees one after
another in one daemon, each while the ones before it are still being indexed:

| | rounds, load | main | batches | faster in |
|:--|:--|--:|--:|--:|
| large, one worktree | 24, 6 to 8 | 1,156 ms | **873 ms** | 20 of 24 |
| large, five in a row, added up | 8, 5 to 7 | 7,515 ms | **5,142 ms** | 8 of 8 |
| medium, one worktree | 24, 8 to 9 | 286 ms | 280 ms | 16 of 24 |
| medium, ten in a row, added up | 10, 7 to 9 | 5,729 ms | 5,142 ms | 6 of 10 |

**The same by its review, on a quieter machine** (load 1 to 4; its parent 4afa1a6 against this change, one worktree, a new daemon, an
empty store, a warm page cache, the order swapped each round):

| | watches | rounds | parent | batches | faster in |
|:--|--:|--:|--:|--:|--:|
| large | 15,222 | 24 | 851 ms | **536 ms** | 24 of 24 |
| medium | 2,804 | 40 | 189 ms | **122 ms** | 40 of 40 |
| small | 803 | 40 | 70 ms | **51 ms** | 40 of 40 |

**Medium's gain is real:** about a third, hidden in the first table by the load (its median pair differs by 3 ms). The review also timed what
an open holds up, with large opening: another client's longest wait 1,076 to 1,413 ms before and 916 to 1,167 after; SIGTERM 558 to
583 ms before and 453 to 494 after.

**From a cold cache, on the bench runner** (the first answers in the table of IDX-33's section):

- **Large gains:** on the Xeon 6975P-C the median went from 995 ms (7662c13, the parent) to 739 and 727 ms, about −26 %. On the
  EPYC 7763 from 1,777, 1,793 and 1,819 ms to 1,427 and 1,506 ms, about −18 %, but its before is 69c0ab9, eleven commits
  earlier.
- **Medium's gain is not clear there.** On the 6975P-C the opens after are 190 to 202 ms; those before are 157, 271 and 282 ms on the parent, but
  171, 201 and 199 on 69c0ab9. On the EPYC 7763 the medians went from 397, 386 and 399 ms to 318 and 322, across those eleven commits. So the
  proof for medium is the review's, on a warm cache.
- **The whole view** does not move beyond its spread: at most 2 % on the 6975P-C, nothing on the 7763.

In the first table, large stops at five because
ten need about 152,000 watches and this VM allows a user 125,000 (`max_user_watches`), shared with the other lanes. Past
that limit a view opens unwatched and claims nothing complete, as before.

`just bench jfl-instructions small`: all eight operations within 0.1 % of main (`open` 7.761 G for 7.762 G, `index` 7.593 G for both). The
gain is waiting, not work, so an instruction count does not show it.

#### Other JVM languages (IDX-16)

The listing now records other JVM languages' sources and Gradle build scripts by name (no stat, no read), the tracked ones are unioned in from the same `ls-files` call (more pathspecs), and references, definition, hover and workspace symbols withdraw `complete` for them. Measured 2026-11-24 on the same VM with another lane building beside it, `just bench-views medium` and `just bench-queries medium` on main (73f88eb, load about 6 on 4 vCPUs) and then with the change (load 2 to 3 for the last run): the listing with stats 29 → 23 and 30 ms, the rescan with listing (median, which runs the `ls-files`) 125.8 → 98.7 and 118.7 ms, a warm-store open to the whole view 754–760 → 619–735 ms, the whole request p50 0.251 → 0.250 ms; references alone, common names, p50 25.1 → 31.6, 31.4 and 22.9 ms over three runs (p95 91 → 115, 134 and 99 ms), rare names 10.5 → 8.1, 7.6 and 6.3 ms: noise in both directions, since the queries add one path lookup per answer. Re-measure the common names on a quiet machine, interleaved with main's, before M1's bench gate takes them as a baseline. What changed is what they answer: spring-framework holds 436 such files (396 `.kt`, 17 `.groovy`, 13 `.aj`, 6 `.bsh`, 4 `.jsp`; its 34 `.gradle` scripts count for build logic only), and each of its 100 references answers adds `436 files in other JVM languages not indexed`, as do its workspace symbols (exact names: 7 incomplete before, 50 of 50 after); its definitions, proved ones included, all withdraw `complete` too, since its 13 aspects (in `spring-aspects`, not build logic) can see every file. junit-framework holds 164 (154 `.kt`, 6 `.jte`, 4 `.groovy`; 79 `.gradle.kts` scripts scoped), so its 40 complete common-name and 39 complete rare-name references answers are now incomplete, which they should have been.

#### The share of `complete` (IDX-34, `just bench-complete`)

`crates/jfl-composition/benches/completeness.rs`, a mode of the queries' bench: at 400 declarations of each group, drawn with replacement by a fixed seed over the whole view, references, hover's counts and implementations; at 400 use sites, the definition. A share is good to about 5 points. "Only other languages" counts the answers whose one reason is other languages' files, so what a rule about those files can free at most. Reported, never gating.

Before IDX-34's rule, 2026-12-23, the commit that adds the bench. The numbers are counts by a fixed seed over a pinned corpus, so they do not depend on the machine. Hover's counts equal references in every row. "With the rule" is IDX-34's second commit, the same day, and "places listed" its third; medium stays as it was in every row.

| asked, of 400 | small: complete | small: only other languages | small, with the rule: complete | small, with the rule: only other languages | small, places listed: complete | small, places listed: only other languages | medium: complete | medium: only other languages |
|:--|--:|--:|--:|--:|--:|--:|--:|--:|
| references of types | 0 | 397 | 350 | 47 | **395** | 2 | 0 | 0 |
| references of methods | 0 | 338 | 250 | 88 | **335** | 3 | 0 | 0 |
| references of constructors | 0 | 244 | 0 | 244 | **0** | 244 | 0 | 0 |
| references of fields and other members | 0 | 358 | 313 | 45 | **357** | 1 | 0 | 0 |
| implementations of types | 0 | 397 | 345 | 52 | **345** | 52 | 0 | 0 |
| implementations of methods | 0 | 400 | 346 | 54 | **346** | 54 | 0 | 0 |
| definitions at uses | 66 | 0 | 66 | 0 | 66 | 0 | 0 | 63 |

On small the rest is `ImplicitUses` (62 methods, 156 constructors, 42 fields and other members) and `TargetDeclaredTwice` (3 types). On medium `GeneratedSourcesUnknown` was on every references and implementations answer until IDX-52 (below), so no rule about other languages alone could show there; and its 13 AspectJ files count for every target (IDX-48).

**Against `rg`.** The recipe lists every token of every tracked file of another JVM language and of every Gradle script with ripgrep, taking nothing from our listing or our reading. Each such file that holds the target's name must be in a references answer, or the answer must be incomplete; anything else is a miss.

| corpus | such files, scripts | answers | whose target's name one holds | listed | covered by an incomplete answer | missed |
|:--|--:|--:|--:|--:|--:|--:|
| small, before | 164, 79 | 1,600 | 360 | 0 | 4,204 | 0 |
| small, with the rule | 191, 52 | 1,600 | 360 | 0 | 3,677 | 0 |
| small, places listed | 191, 52 | 1,600 | 360 | 2,935 | 334 | 0 |
| medium, before and with the rule | 436, 33 (one more is empty) | 1,600 | 353 | 0 | 5,690 | 0 |
| medium, places listed | 436, 33 | 1,600 | 353 | 3,323 | 2,367 | 0 |

Before the rule no answer was `complete`, so it found nothing by construction. With it, 527 of small's pairs of an answer and a file that holds its target's name lie outside a complete answer on purpose, each told by a rule the bench writes for itself: 125 in build scripts (533 once more answers are complete, with the places listed), which cannot see the target (plan §2.1), and 402 for a private target in a language that refuses private members. 27 of small's scripts are precompiled script plugins below a `src` directory, so with the rule they are sources. That it can find a miss: `just bench-complete small plant`, which takes every answer for complete, reports 2,935 missed. It looks for the name itself and not for its other forms (`x` for `getX`); `tests/definitions/other_languages.rs` holds those.

**What hides a file.** The rule knows which characters, escapes and markup leave names as they are written, and a file with anything else counts for every target. That is no file of small's 243, the 13 AspectJ files of medium's 470, and 7 of large's 713, all of them build logic. Against a first form that listed the spellings that hide a name, the rule's review (a wider allowlist, Groovy 6's operators, script plugins as sources) cost small 3 of 400 methods' references and 4 of 400 methods' implementations, and nothing in the other groups. Its last review widened the Groovy annotations that count from 27 to 51, which cost small nothing in any group. A warm open takes as long with either (nine each, in turn, on small and on medium).

**What the reading costs.** 2026-12-23, 4 vCPU Xeon at 2.30 GHz, nothing else running; the commit before the rule and the rule in turn, three runs each, medians (`just bench-views`, `just bench-queries`). The rule reads 243 more files on small, 470 on medium.

| | small: before | small: with | medium: before | medium: with |
|:--|--:|--:|--:|--:|
| cold index (empty store, warm page cache) | 308 ms | 313 ms | 1,807 ms | 1,792 ms |
| open over a warm store | 85 ms | 97 ms | 353 ms | 382 ms |
| rescan with listing | 19.6 ms | 21.7 ms | 76.6 ms | 76.1 ms |
| peak memory after the open | 36.0 MB | 36.9 MB | 107.6 MB | 108.5 MB |
| references, common names, p50 / p95 | 3.4 / 24.7 ms | 3.7 / 26.0 ms | 14.3 / 64.4 ms | 14.9 / 65.3 ms |
| references, rare names, p50 / p95 | 1.0 / 3.5 ms | 1.1 / 3.6 ms | 5.1 / 8.7 ms | 5.6 / 9.8 ms |
| implementations of types, p50 | 3.1 ms | 3.3 ms | 20.2 ms | 22.4 ms |
| hover on a declaration, common names, p95 | 2.1 ms | 2.1 ms | 11.0 ms | 11.5 ms |

A warm open pays most, 12 ms on small and 29 ms on medium, since these names are not in the store; the cold index does not show it, so nothing was put on disk. A query pays about 1 µs a file. Large, one run each: 12.1 s before and 10.1 s with, the first on a colder page cache, so no more than "no slower"; memory 465 and 464 MB.

**What the places cost** (the same machine and day, `just bench-complete`). Of the 1,600 references answers 251 on small and 256 on medium have places in other languages: p50 8 and 10, p95 145 and 555, the most 291 and 783. Each file with one is read again, only while its content is the pinned one. Reading and placing took 1.6 ms for the 291 places of `assertEquals` in 43 files (its references answer, 1,092 `possible`, takes 34 ms), and 4 to 6 ms for the 650 to 780 places of `isNull`, `getName`, `setName` and `name` in 70 to 90 files (answers of 20 to 260 ms); `OR` took 13 ms, the slowest seen. Hover reads none of them: it counts from the names in memory, and for a member equals references in every answer. Memory after the open: 37.7 MB on small as before, 109.6 MB on medium from 108.7.

**Against the commit before the rule** (small, both commits built and run in turn on a 4 vCPU Xeon at 2.10 GHz): `just bench jfl-instructions` counts 4.23 billion instructions for `references` against 4.05 (+4.7 %), +1.4 % for `open`, +1.0 % for `name_tables` and +0.4 % or less for the rest; `just bench jfl-lsp`, 16 pairs of runs in turn on the same machine: a whole open takes 15 ms (4.5 %) longer, 333 to 349 ms, the longest request during it is 12 ms shorter, references about 5 % longer (0.2 ms at p50, 0.5 at p95); first answers and diagnostics show no difference beyond the runs' own.

**Implementations** list no such place, and only ask each file's names for the type and every subtype found: on medium, through `jfl lsp`, the median of three, two rounds each in turn, 376 and 380 ms before and 397 and 403 with for `Aware` (1,311 answers), 211 and 218 against 223 and 227 for `Ordered`, 153 against 158 and 159 for `BeanFactory`.

**A hostile file** of another language, one line of 15 MB with the name all over it: references answer in 0.2 s when nearly all of it is not ASCII and in 0.1 s when all of it is, cut at 20,000, and another client's hover waits 3 ms at most (one run each).

**Their order.** They rank after every Java candidate, so the 50 an LSP client gets lose no Java one to them: a name as common as `getName`, called as `name` in Kotlin and Groovy, has 665 places on medium beside 5,038 in Java. The query's own cap (20,000) is never reached.

### Likely definitions (PREC-01)

Where nothing is proved, `jfl lsp` sends what the scope rules bind (ADR 0045). Measured 2026-12-24 through the real `jfl lsp` on the 4 vCPU Xeon at 2.10 GHz: 6,000 uses a corpus, drawn with a fixed seed from all that javac 21 reads in it, library names included, each answer held against javac's binding. Small had most of its libraries on javac's classpath, medium and large none. `just precision`, below, has measured them since.

| | small | medium | large |
|:--|--:|--:|--:|
| uses of a declaration of the view | 3,437 | 3,623 | 4,393 |
| answered before, all proved | 26 % | 32 % | 12 % |
| answered now | 71 % | 70 % | 52 % |
| uses with a likely answer, library names included | 1,519 | 1,357 | 1,749 |
| of these, the declaration alone | 86 % | 93 % | 82 % |
| the declaration among two to five | 12 % | 5 % | 15 % |
| the class, where its argument count leaves two constructors or more | 0.5 % | 1.9 % | 2.4 % |
| another place than javac's | 23 (1.5 %) | 5 (0.4 %) | 11 (0.6 %) |

**The last row, read one by one, is mostly not jfl's error**: javac puts `value` at the constant of `@Execution(CONCURRENT)`, and `Object`'s constructor at the interface of `new Node() { … }`, where jfl names the constant and the interface. Without those, none on small and medium is wrong and 5 on large are: twice `new R(…)` of a record that declares another constructor beside its canonical one, twice a member of a nested class whose supertype is not in the view, which an outer class has too, and once `super(…)` in a class named like its superclass.

**Not answered:** a call on a variable or a chain, whose candidates only share the name (PREC-05 reads the receiver's written type), and more than five overloads.

**It costs nothing to ask.** `just bench jfl-instructions small`, before and after: the eight counts within 0.03 %. `just bench jfl-lsp`, three runs of each in turn, the middle one: definition p50 / p95 on small 0.65 / 1.32 ms before and 0.67 / 1.35 after, on medium 0.71 / 1.14 and 0.56 / 0.82; the runs differ among themselves by as much.

### Likely definitions that a call does not fit (PREC-18)

**The share of wrong likely definitions on large is 7.35 %, where this page said 0.09 %** (2026-12-29). javac had no library, so it left those calls unbound, and `just precision` counts an answer at an unbound use neither right nor wrong. With
`lucene-test-framework` and `lucene-core` 10.5.2 and JUnit 4.13.2 on its class path, 1,714 uses of the view's declarations bind otherwise, and 2,786 of 37,922 likely definitions are of
another place. 2,748 of them name one test base class, by four methods, so it says little about other repositories. No proof and no `complete` was wrong.

Definitions at 200,000 uses (small 170,403 and lombok 224,683, all of them), before and after the check of PREC-18, compared answer by answer:

| | small, 19 libraries | medium, none | lombok, Lombok alone | large, the three |
|:--|--:|--:|--:|--:|
| likely answers before | 18,472 | 14,796 | 16,253 | 37,922 |
| of another place, before | 6 | 6 | 1 | 2,786 (7.35 %) |
| of another place, after | 6 | 2 | 1 | 1,482 (4.05 %) |
| right ones withheld | 0 | 0 | 0 | 0 |

The other figures of `just precision` for small, medium and lombok, references included, are the same at 96340dc and with the check. Large's references were not measured again: only definition and hover ask the check.
The table's rows were taken with PREC-18's commit on an older main, together with a switch that writes each answer down and is not landed.

### Likely definitions and the cached JARs (PROJ-11)

2026-12-29, the same uses, and the same switch, not landed, that writes each answer down; it also gives the queries the JARs. Before is PREC-18; with no JAR every answer is the same as before (large, compared one by one).

| | small, 20 JARs | lombok, the same 20 | medium, the same 20 | large, the three |
|:--|--:|--:|--:|--:|
| likely answers before | 18,472 | 16,227 | 14,792 | 36,618 |
| likely answers after | 18,465 | 16,227 | 14,791 | 35,102 |
| of another place, before | 6 | 1 | 2 | 1,482 (4.05 %) |
| of another place, after | 6 | 1 | 2 | 35 (0.10 %) |
| right ones withheld | 7 | 0 | 1 | 69 |
| library types asked for, and read with those above them | 431, 54 | 515, 6 | 1,550, 29 | 5,487, 286 |

**The gain rests on one test base in one repository**: the 1,447 wrong ones that are gone name four methods of it. The JARs are the ones javac was given for large, so a real cache, with more libraries and more versions, may withhold more right ones; that
is not measured. No proof and no `complete` was wrong, and none changed. Medium's 20 JARs are small's, so few of its libraries are among them.

**What a request pays:** the same uses asked with no table and with it, in turn, 12 rounds in process; each figure is the median of the rounds'. 4 CPUs at 2.60 GHz, shared, load 2 to 5. "Above" is the uses with a likely answer and a library type above it. Times in µs, without and with the table; the last column is the change at p95, paired by round.

| | uses | p50 | p95 | p95, paired |
|:--|--:|--:|--:|--:|
| small, definition, above | 1,059 | 262, 262 | 635, 639 | −0.7 % |
| small, definition, all | 3,000 | 269, 268 | 690, 686 | +0.2 % |
| small, hover, above | 400 | 262, 267 | 664, 667 | +0.7 % |
| small, hover, all | 400 | 319, 316 | 751, 741 | −1.9 % |
| large, definition, above | 3,000 | 532, 515 | 1,587, 1,607 | +1.3 % |
| large, definition, all | 3,000 | 462, 463 | 2,410, 2,394 | +0.2 % |
| large, hover, above | 400 | 572, 572 | 1,696, 1,730 | +2.3 % |
| large, hover, all | 400 | 480, 477 | 2,652, 2,610 | +0.8 % |

The same without a table, asked a second time in each round, differs from the first by up to 3.4 %, so none of these is a difference.

**The daemon's memory on large**, `jfl daemon` of a release build, the median of 3 starts, RSS in MiB: when the view is whole, at its peak until 4 s after the run, and then.

| Gradle's cache | view whole | peak | after |
|:--|--:|--:|--:|
| none | 490.9 | 493.1 | 486.3 |
| the three JARs | 491.0 | 496.1 | 488.4 |
| 1,237 JARs, a stand-in of 22 repeated | 491.9 | 511.8 | 511.2 |

So a cache of large's size costs about 25 MiB (5 %).

**The gating rows of plan §1.7, on medium**, `just bench jfl-worktrees medium` with no JAR cached, 2026-12-29, median and range in MiB, the two builds in turn on a busy machine (load 3.5 to 5):

| | before, 6 runs | after, 3 runs |
|:--|--:|--:|
| `rss_base_peak` | 116.3 (113.1 to 116.8) | 115.1 (114.3 to 119.0) |
| `rss_base` | 116.3 (112.2 to 116.8) | 114.4 (114.3 to 115.1) |
| `rss_per_worktree/10` | 23.9 (23.0 to 25.0) | 24.1 (23.8 to 24.4) |

Before the views that ask for the same types shared one list of them, the last was 24.6 (23.3 to 25.3, 6 runs). On that earlier build, with the 1,237 JARs in the cache, `jfl-memory` on medium peaks at 115.1 to 119.9, and with none at 115.4 to 119.7 (3 runs each).

**No figure of the suites that start `jfl` depends on what the machine has cached:** they give the daemon an empty home of the run's own, so no Gradle or Maven cache and no Git configuration of the user's; a suite that is to measure a cache names a home (`home` under `[run]`). Before 2026-12-29 the daemon had the user's own home, so if a figure moves at that point, the set-up is one of the things that changed.

### Usefulness against javac (PREC-02, `just precision`)

`tools/javac-bindings/CorpusBindings.java` has javac 21 attribute a corpus's sources as they are, errors included, and writes where each name binds. `crates/jfl-composition/benches/precision.rs`, a mode of the queries' bench, draws places from that list by a fixed seed, asks the queries there in process, and takes the answers through `jfl lsp`'s own translation, as a client that sets no option gets them. Definition is asked at 200,000 uses, and at 200,000 uses of variables, type variables and packages; references at 12,000 used declarations and at 1,000 methods whose name is used 200 times or more. On small that is all there are.

Measured 2026-12-24 with the product of 74a17d7 (large: of 8c9afa8), in the sandbox (Intel Xeon at 2.10 GHz, 4 vCPU, 16 GB, shared; other builds beside it):

| | small | medium | large |
|:--|--:|--:|--:|
| uses javac binds; those it cannot without the libraries | 154,585; 43,805 | 945,912; 388,176 | 2,297,713; 445,267, packages not counted |
| definitions asked; at uses of a declaration of the view | all; 102,430 | 200,000; 136,024 | 200,000; 146,391 |
| **of these, proved** | 27.7 % | 32.6 % | 12.9 % |
| **answered right** (proved or likely) | 72.0 % | 69.9 % | 51.5 % |
| a constructor's; a field's | 99; 87 % | 91; 89 % | 90; 66 % |
| a method's; a type's | 47; 89 % | 29; 92 % | 28; 67 % |
| **likely answers of another place than javac's** | 6 of 45,293 (0.01 %) | 12 of 50,771 (0.02 %) | 83 of 56,548 (0.15 %) |
| definitions `complete` | 18.4 % | 0 | 9.5 % |
| used declarations asked for references; their uses | all 11,696; 104,758 | 12,000; 106,524 | 12,000; 160,589 |
| **their uses proved** | 27.1 % | 29.9 % | 12.7 % |
| in the list sent | 73.3 % | 72.0 % | 51.3 % |
| references `complete` | 86.1 % | 0 | 0 |
| common methods asked; their uses | all 735; 16,395 | 1,000; 15,855 | 1,000; 33,615 |
| their uses proved | 3.1 % | 3.0 % | 0.2 % |
| **among their first 50 places, another class's** | 61.1 % | 75.2 % | 66.8 % |
| uses of variables, type variables and packages asked; likely answers there, all wrong | all 100,549; 6 | 200,000 of 596,816; 7 | not run |
| **wrong proofs; `complete` lists without a use** | 0; 0 | 0; 0 | 0; 0, variables not looked at |
| places the references prove, held against javac | 28,933 | 32,305 | not counted |
| not held: javac cannot bind it; in a file javac did not read; no row | 21; 770; 0 | 7; 0; 0 | not counted |
| the recipe's time, built | 1.8 to 2.4 min | 6.0 to 8.0 min | 28 min, without the variables |

**What the judge cannot see** (PREC-19): where a library is missing, javac leaves a call unbound, and a likely answer there counts neither right nor wrong. So `likely_wrong` is a share of what javac can judge, and a wrong likely answer is most likely
to be in the rest. `just precision` asks 200,000 of those uses too, and gives the likely answers there as a share of all likely ones: `likely_not_judged`, and by itself `likely_not_judged_in_static_imports`. Measured 2026-12-29, definitions, with the
product before PROJ-11 landed (the product's own check of cached JARs was off). With PREC-21, by which more is likely, small has 15.3 % and lombok 3.7 %:

| | uses javac cannot bind | likely answers there | of all likely answers, not judged | of this, names in static imports |
|:--|--:|--:|--:|--:|
| small, no library | 43,805 | 3,345 | 15.4 % | 9.7 |
| small, 19 of its libraries | 23,336 | 3,315 | 15.2 % | 9.7 |
| medium, no library | 388,176 | 3,230, from a draw | 4.4 % | 1.9 |
| lombok, Lombok alone | 80,896 | 1,071 | 4.1 % | 3.6 |
| large, Lucene's two JARs and JUnit 4 | 264,872 | 65,200, from a draw | 12.3 % | 1.4 |

- **A name in a static import was unbound whatever is on the class path:** javac keeps no binding for it. That was a gap of this measurement and no missing library, and most of what small and lombok did not judge. **The oracle now binds it** (PREC-19's second commit) to the
  static members of that name that the class has or inherits and the file may use (JLS 7.5.3), unless a type above the class is unknown. A name of several members, as of overloads, is judged by itself (`uses_importing_several`): `importing_several_answered` is the share
  that leads to one of them: all of 1,131 on small and all of 27 on lombok. Before PREC-27 it was 59.33 % on small, for of six or more members none was sent; now the first five are. No answer at such a name was wrong, and no `complete` list lacked one. What is still not judged, of all likely answers: 8.65 % on small, 0.5 on lombok.
- **Some calls were judged by a guess of javac's.** Where a parameter's type is unknown, javac takes two overloads for one method declared twice and drops the second, so a call that it could not tell apart counted as bound. 647 uses on small and 15 on lombok were such, and are
  now not judged. `tools/javac-bindings/imports` has a case of each, compared before small is read.
- **The figures before and after that commit are of different questions**, the product being the same: small's `imports_proved` goes from 66.76 to 58.20 and lombok's from 89.66 to 82.17, since a static import's name is now among the names of imports and is not proved. The pins' other
  moves are in the commit's message. The table above is of before. **`common_methods_proved` rises for the same reason and is no better answer:** the 647 calls are no uses any more, so nine methods have too few to count as common (735 before, 726 after).
- **Large again on 2026-12-30, with PREC-21's product,** the three JARs given to javac and to jfl, definitions alone: 35 of 35,188 likely answers are of another place with the rows from before that commit, as after PROJ-11 (35 of 35,102). With its rows it is 31 of 35,646,
  of another draw of 200,000 uses. No proof was wrong, and 0.7 % of the likely answers were not judged: jfl now withholds the method that made up most of the 12.3 %.
- **On large one method makes up most of it:** 40,977 of the 49,245 likely answers drawn (83 %) name one method of the test base, whose argument is a matcher of Hamcrest, which is not among the JARs. So large's `likely_wrong` says little about the
  method that its tests call most, and little about other repositories.
- `just precision small` first judges `tools/javac-bindings/library` with its one library and without it: the share has to be none, and then all.

**With Lombok** (PROJ-06, `just precision lombok`): javac runs Lombok's own processor (1.18.38, `scripts/lombok-fetch.sh`), over 2,942 files of fineract, its modules without the largest one, the generated clients and the end-to-end tests. What it
added is what javac holds after the processor and its parser had not read; jfl's table of features has no part in it. An `exact` at a use of such a member is a wrong proof. javac then reads the files again without the processor, since a proof has to hold whether Lombok runs or
not: where the two bind a use to different declarations, an `exact` of either is wrong too. Where the second cannot judge, for want of the type of a generated member, the first alone does: `exact_judged_with_lombok_only` counts those proofs. A pick among
overloads counts as not judged only where the first reading's method could have been picked too, in the type that the second selects from; `tools/javac-bindings/lombok` has a case of each kind, compared before the corpus is read.
A call that Lombok sends elsewhere (`@ExtensionMethod`, `@Helper`) is held against what is called then, and an `exact` at a name that it took away is wrong. With Lombok the uses that javac cannot bind are asked as well: no proof there can be called
wrong, so their number is pinned (`exact_at_unbound_uses`). A constructor it added counts as its class, and those uses and the proofs at them
are counted by themselves, a definition's and a reference's.
**Not seen:** a `@Delegate` of a type that is in no file adds nothing and Lombok does not say so; its uses are among those that javac cannot bind.
Every use and every used declaration is asked, as on small. Measured 2026-12-25, before PROJ-06's rule and with it, on the same machine, in 5.7 min with the build of the bench:

| | lombok | with PROJ-06's rule, step 1 |
|:--|--:|--:|
| uses javac binds; those it cannot without the libraries | 224,683; 80,896 | |
| of the view's declarations; of what Lombok added; of a constructor it added | 139,413; 12,456; 699 | |
| uses bound otherwise without Lombok; that only the reading with it judges | 0; 2,236 | |
| definitions proved; answered right; `complete` | 19.5 %; 64.8 %; 12.1 % | 22.7 %; 67.2 %; 14.1 % |
| used declarations asked for references; their uses proved; `complete` | all 19,529; 19.1 %; 20.7 % | 22.2 %; 20.7 % |
| common methods' uses proved; in the list sent | 0.5 %; 21.1 % | 11.4 %; 30.7 % |
| `complete` definitions at uses of what Lombok added; names it took away | 0; 19, none proved | the same |
| proofs that only the reading with Lombok judges; at uses that javac cannot bind | 39; 21 | 49; 50 |
| **wrong proofs; `complete` lists without a use** | 0; 0 | 0; 0 |

The proofs of the last row but one were all read by hand and are right: by the number of arguments, or for want of an overload.

**PREC-10** (2026-12-25): one Groovy file under fineract's `buildSrc`, with an escape that the reader did not know, had counted as declaring every type, so that no import was proved. It speaks for build
logic alone now, and it is read.

| lombok | before | with PREC-10 |
|:--|--:|--:|
| **names in imports proved** | 0 % | 89.7 % |
| definitions proved; answered right; `complete` | 22.7 %; 67.2 %; 14.1 % | 45.8 %; 72.5 %; 28.4 % |
| used declarations' uses proved; references `complete` | 22.2 %; 20.7 % | 44.2 %; 20.7 % |
| common methods' uses proved; in the list sent | 11.4 %; 30.7 % | 13.1 %; 31.4 % |
| likely answers of another place | 4 of 62,138 (0.01 %) | 10 of 37,204 (0.03 %) |
| proofs that only the reading with Lombok judges; at uses that javac cannot bind | 49; 50 | 72; 95 |
| wrong proofs; `complete` lists without a use | 0; 0 | 0; 0 |

Six likely answers more are of another place: the constructor written in a class, where the call is of one that Lombok or the record adds; the class was offered before, which is right.
PREC-12 offers both: 1 of 37,232 is of another place, and 97.8 % of the uses of a constructor are answered right, where it was 96.8 %. An answer of two places counts as right when one of them is. **Small and medium did not move**; of their names in imports 66.8 % and 94.5 % are proved. That share is
pinned by itself (`imports_proved`), since most other proofs rest on an import's: at 0 % it would have shown the file weeks before.

**Since then** (the same recipe and corpora; "right", "another class's" and the common methods' uses did not move unless said):

| | small | medium |
|:--|--:|--:|
| PREC-03, the import's own name: definitions proved; `complete` | 34.1 %; 22.6 % | 38.9 %; 0 |
| used declarations' uses proved; in the list sent | 33.3 %; 77.0 % | 37.5 %; 77.6 % |
| wrong proofs; `complete` lists without a use | 0; 0 | 0; 0 |
| PREC-03, `Type.member` and the single static import, with the allowance: definitions proved; `complete` | 40.4 %; 26.8 % | 41.0 %; 0 |
| used declarations' uses proved; in the list sent | 38.6 %; 79.3 % | 37.3 %; 76.2 % |
| common methods' uses proved; in the list sent | 16.6 %; 40.2 % | 4.8 %; 44.3 % |
| wrong proofs; `complete` lists without a use | 0; 0 | 0; 0 |
| PREC-04, a type of the package in the same directory: definitions proved; `complete` | 47.5 %; 31.5 % | 49.0 %; 0 |
| used declarations' uses proved; in the list sent | 45.6 %; 82.2 % | 44.8 %; 79.2 % |
| common methods' uses proved; in the list sent | 24.2 %; 46.9 % | 6.2 %; 44.3 % |
| wrong proofs; `complete` lists without a use | 0; 0 | 0; 0 |
| PREC-04, a test's use of its module's main types: definitions proved, of them by the standard source layout; `complete` | 47.5 %, 0.03 %; 31.5 % | 52.1 %, 3.1 %; 0 |
| used declarations' uses proved, of them by the layout; in the list sent | 45.6 %, 0.03 %; 82.2 % | 47.5 %, 2.7 %; 79.6 % |
| common methods' uses proved; in the list sent | 24.2 %; 46.9 % | 6.5 %; 44.3 % |
| wrong proofs; `complete` lists without a use | 0; 0 | 0; 0 |
| PREC-11, the type before a dot: definitions proved; `complete` | 51.2 %; 33.9 % | 56.7 %; 0 |
| used declarations' uses proved; in the list sent | 49.1 %; 84.1 % | 51.1 %; 82.1 % |
| common methods' uses proved; in the list sent | 24.2 %; 46.9 % | 6.5 %; 44.3 % |
| wrong proofs; `complete` lists without a use | 0; 0 | 0; 0 |
| PREC-11, `this.x` beside a variable `x`: definitions proved; `complete` | 51.9 %; 34.4 % | 58.2 %; 0 |
| used declarations' uses proved; in the list sent | 49.8 %; 84.1 % | 52.6 %; 82.1 % |
| common methods' uses proved; in the list sent | 24.2 %; 46.9 % | 6.5 %; 44.3 % |
| wrong proofs; `complete` lists without a use | 0; 0 | 0; 0 |
| PREC-11, through an interface reached by two paths: definitions proved; `complete` | 53.2 %; 35.3 % | 59.9 %; 0 |
| used declarations' uses proved; in the list sent | 51.1 %; 84.5 % | 54.1 %; 82.7 % |
| common methods' uses proved; in the list sent | 24.4 %; 46.9 % | 9.8 %; 47.1 % |
| wrong proofs; `complete` lists without a use | 0; 0 | 0; 0 |
| PREC-06, a lambda's body: definitions proved; `complete` | 55.6 %; 36.9 % | 62.0 %; 0 |
| used declarations' uses proved | 53.5 % | 56.0 % |
| common methods' uses proved | 25.2 % | 10.6 % |
| wrong proofs; `complete` lists without a use | 0; 0 | 0; 0 |
| PREC-06, a `switch`: definitions proved; `complete` | 55.7 %; 36.9 % | 62.2 %; 0 |
| used declarations' uses proved | 53.6 % | 56.2 % |
| common methods' uses proved | 25.2 % | 10.6 % |
| wrong proofs; `complete` lists without a use | 0; 0 | 0; 0 |
| PREC-06, initializers: definitions proved; `complete` | 56.5 %; 37.4 % | 63.2 %; 0 |
| used declarations' uses proved | 54.3 % | 57.1 % |
| common methods' uses proved | 25.4 % | 10.8 % |
| wrong proofs; `complete` lists without a use | 0; 0 | 0; 0 |
| PREC-05, a member behind a local variable or a parameter: definitions proved; `complete` | 59.1 %; 39.2 % | 68.8 %; 0 |
| used declarations' uses proved; in the list sent | 56.9 %; 85.5 % | 62.8 %; 84.5 % |
| common methods' uses proved; in the list sent | 29.8 %; 50.6 % | 21.1 %; 51.5 % |
| wrong proofs; `complete` lists without a use | 0; 0 | 0; 0 |
| PREC-05, a member behind a field: definitions proved; `complete` | 59.9 %; 39.7 % | 71.0 %; 0 |
| used declarations' uses proved; in the list sent | 57.7 %; 85.6 % | 64.6 %; 84.9 % |
| common methods' uses proved; in the list sent | 30.4 %; 51.0 % | 25.7 %; 53.0 % |
| wrong proofs; `complete` lists without a use | 0; 0 | 0; 0 |
| PREC-05, a member behind `new`, a cast and a `var` made by `new`: definitions proved; `complete` | 60.1 %; 39.8 % | 71.2 %; 0 |
| used declarations' uses proved; in the list sent | 57.9 %; 85.7 % | 64.8 %; 85.0 % |
| common methods' uses proved; in the list sent | 30.7 %; 51.3 % | 26.1 %; 53.1 % |
| wrong proofs; `complete` lists without a use | 0; 0 | 0; 0 |

On lombok PREC-11 as a whole: definitions proved 45.8 to 53.6 %, `complete` 28.4 to 33.3 %; used declarations' uses proved 44.2 to 51.7 %; common methods' 13.1 % as before; likely answers of another place 1
of 26,459; 0 wrong. No proof is new among those that only the reading with Lombok judges (72), nor at uses that javac cannot bind (95).

After PREC-06 the lists sent hold 84.7 % of the used declarations' uses on small and 83.1 % on medium, and 47.0 % and 47.4 % of the common methods'.
On lombok PREC-06 as a whole: definitions proved 53.6 to 58.1 %, `complete` 33.3 to 36.0 %; used declarations' uses proved 51.7 to 56.1 %; common methods' 13.1 to 13.2 %; 0 wrong. 38 proofs are new among
those the reading without Lombok does not judge: 17 that only the one with Lombok does (89 now), 21 at uses that javac cannot bind (116 now). Each of the 38 was read in its source, and each is right: a type or a
constant by its single import, or a method of the class itself, the only one of the name with that number of arguments.

**What PREC-06 costs** (2026-12-26, the same machine): nothing that shows. `just bench jfl-instructions small`, in millions: `definition` 713, `hover` 403, `references` 1,605 (1,619 before), `index` 7,647 as before.
Of the 1,000 cold places below, the same 368 parse their file and 343 are proved for 320; `definition` stays at 0.22 / 3.6 ms, p50 / p95 (taken before two rare refusals were added, a label read past its arrow and
Lombok's locals). The variables of a callable are collected once a file: looked for again at each
use, a class whose initializers have 16,000 names took 0.9 s and had 176 of them proved before the deadline (`scopes::tests::should_read_a_long_body_once_when_many_of_its_names_are_asked`).

**What PREC-11 costs** (2026-12-26; Intel Xeon at 2.10 GHz, 4 CPUs, 16 GB). A name before a dot asks for a parse at places that were answered without one. `just bench jfl-instructions small`, in millions:

| | before (2327ba6) | the three rules, 16 trees kept | and no parse where a field may hide the name, 64 trees |
|:--|--:|--:|--:|
| `definition` | 690 | 1,812 (+162 %) | 713 (+3.3 %) |
| `hover` | 401 | 1,770 (+342 %) | 403 (+0.6 %) |
| `references` | 1,758 | 1,756 | 1,619 (-7.9 %) |

The five rounds of `definition` and `hover` over the same 50 places measure repeats, so a cache of trees that is one file short shows as +160 %: the 50 places parsed 15 files before and 17 with the rules, where 16 were
kept. So the cold cost was taken by itself: 1,000 other random places of small, each asked once, the median of seven alternated runs with other builds beside them (load 2 to 3):

| | before | with PREC-11, 16 trees | with PREC-11, 64 trees |
|:--|--:|--:|--:|
| places that parse their file; that are proved | 371; 276 | 411; 320 | 368; 320 |
| `definition`, p50 / p95 | 0.22 / 3.92 ms | 0.27 / 4.14 ms | 0.22 / 3.62 ms |
| `hover`, p50 / p95 | 0.21 / 3.76 ms | 0.26 / 4.13 ms | 0.21 / 3.64 ms |
| the 1,000 definitions together | 796 ms | 871 ms | 749 ms |

After them the process holds 59.5 MiB with 64 trees and 47.0 with 16; at most 1 MiB of text is kept in trees as before, about 14 MiB of them.

**PREC-05's first step, members behind a local variable or a parameter** (2026-12-26, the same machine). On lombok: definitions proved 58.1 to 60.2 %, `complete` 36.0 to 37.4 %; used declarations' uses
proved 56.1 to 58.2 %; common methods' 13.2 to 14.4 %; 0 wrong. 29 proofs are new at uses that javac cannot bind; all were read and are right.
`just bench jfl-instructions small`: `references` 1,605 to 1,619 M (+0.9 %), the other seven within 0.2 %.
The 1,000 other places, each asked once, the medians of seven alternated runs under load 6 to 8, taken without PREC-06, which parses no other file:

| | before | with the step |
|:--|--:|--:|
| places that parse their file; that are proved | 368; 320 | 395; 337 |
| `definition`, p50 / p95 | 0.23 / 3.76 ms | 0.25 / 4.04 ms |
| `hover`, p50 / p95 | 0.21 / 3.80 ms | 0.24 / 4.18 ms |
| the 1,000 definitions together | 787 ms | 839 ms (+6.6 %) |
| the 1,000 hovers together | 776 ms | 851 ms (+9.7 %) |

It is the parses: a place behind a value named none before, and was answered without one.

**PREC-20: nothing is proved from what a file with a syntax error may lack** (2026-12-29; 4 vCPU Xeon at 2.60 GHz, another lane computing beside it). No figure of `just precision` small, medium or lombok moves, for no file that javac reads there is taken for broken: none of the 52,258 of the four corpora. 21,679 definitions
and 362 reference lists of large are answered as before, to the byte.

What it costs is the walk that reads a file, held to where Java has each construct. `just bench jfl-instructions`, instructions before and after:

| | small | lombok |
|:--|--:|--:|
| `index` | 7,647 to 7,879 M (+3.0 %) | 47,339 to 48,729 M (+2.9 %) |
| `open` | +2.9 % | +2.9 % |
| `name_tables` | +0.7 % | +0.4 % |
| `definition`, `hover`, `references`, `symbols` | +0.2, +0.2, +0.1, +0.2 % | +0.1, +0.1, +0.1, +0.1 % |

A file made to be slow, with 3,000 classes in each other and 100,000 constructors in the innermost (533 KB), takes 4.5 s until it is read, and took 4.7 s; as many constructors in one class take 2.4 s and took 1.8 s.

What a broken file takes from the others: of 5,945 names of lombok whose target is elsewhere, 4,122 are proved; 4,065 with a `;` gone from one widely used class, 4,030 from three. Before, it was 4,122 each time, right in this sample. Where the break loses or moves a member it was not: of 21,200 questions about
the other files after 2,650 hand-made breaks of a small class, 3,330 were `exact` at another place than the whole file's, and none is now.

**PROJ-12: what a file with a syntax error leaves** (2026-12-31). `just precision small` breaks 200 files of a clone, each by one sign of one method, a blank in its place, so that javac's places of the whole text stay true, and asks for the names in them outside that method and for up to 100 uses of each in whole files:

| | |
|:--|--:|
| `broken_answered_inside`: names in the broken files, answered right | 76.57 % |
| `broken_answered_outside`: names in whole files, of what a broken one declares | 70.07 % |
| `broken_another_first`: another place is the first, often another overload of the list | 1.32 % |
| `broken_wrong_proofs`, `broken_complete` | 0, 0 |

All 21485 uses are asked in one run over all the broken files. No other figure of small moves by it, for none of its files has an error. The corpus is never written to: the program breaks only a checkout that the recipe marked. `just precision small plant` spoils one answer there too.

**PREC-13: the members of a value whose type is known** (2026-12-31; the same machine). `just precision`, before and after, in %. Where a member is not proved behind a value whose type is, the answer has that type's own members of the name, as likely, and not every member of the view by the name, which leads nowhere over LSP:

| | small | lombok | medium |
|:--|--:|--:|--:|
| definitions answered right | 78.28, 78.89 | 80.89, 84.82 | 87.85 after |
| likely answers | 20,490, 21,124 | 23,316, 28,819 | 32,282 after |
| of these, of another place | 6, 6 | 1, 1 | 8 after |
| of these, where javac says nothing | 8.11, 7.93 | 0.46, 0.68 | 2.14 after |
| `broken_answered_inside` | 76.57, 77.04 | | |
| `broken_answered_outside` | 70.07, 71.08 | | |
| `broken_another_first` | 1.31, 1.39 | | |

So 5,503 more likely answers on lombok and 634 on small, and no more of them at another place than before. Each of lombok's 5,503 leads to the right member among its places: 4,522 have one place, 981 have two to five, and the first is the right one in 4,997 (90.8 %). Of all, 5,259 wait because a parent outside the view or a generator may declare the member, and 244 because the overload is not proved. What is proved and what is `complete` did not move, nor any proof's place.

**PREC-21: what rests on the standard source layout alone is likely, not proved** (2026-12-29; the same machine, another lane computing beside it). `just precision`, before and after, in %; "by the layout" is what is likely now for want of the build's word alone, as a share of the uses of the view's declarations:

| | small | lombok | medium | large |
|:--|--:|--:|--:|--:|
| definitions proved | 60.11, 60.03 | 69.12, 66.73 | 71.16, 64.74 | 30.44 after |
| of definitions, by the layout | 0.08 | 2.39 | 6.42 | 0.05 |
| definitions `complete` | 39.83, 39.78 | 42.89, 41.40 | 0, 0 | 22.28 after |
| used declarations' uses proved | 57.88, 57.80 | 66.82, 64.47 | 64.78, 59.18 | 26.22 after |
| of references, by the layout | 0.08 | 2.35 | 5.60 | 0.05 |
| common methods' uses proved | 30.72, 30.71 | 25.25, 24.95 | 25.88, 20.56 | 6.84 after |

What is proved falls by the layout's share, to a digit of the last place. What is answered right and what is in the list sent stay as they were, for the place given is the same; no proof is wrong and no `complete` list lacks a use. On medium no answer is `complete` before or after, for its files in other languages. Large was not run on the commit before; its share of the layout says what it lost.

**What was withdrawn and javac can judge agreed with it each time:** 83 of 83 definitions on small, 3,337 of 3,337 on lombok, 8,737 of 8,737 on medium and 67 of 67 on large. **That does not show the layout right.** javac is given every file of the view at once here, with no library and no build, so it takes for granted what the layout says; a build that leaves a
file out, or compiles another in its place, is what neither sees. So the figure says what the rule costs, and not how often it would have been wrong.

The pins of lombok that move are in the commit, with the owner's word (2026-12-29: "Yes, make them likely until Gradle confirms"). Small's figures stay within their allowances, and its pins stay. `lombok.known` loses 20 proofs at uses that javac cannot bind, and gains none.

**PREC-23: nothing is proved from one build of a worktree into another** (2026-12-30; the same machine, other lanes computing beside it). `just precision`: lombok and medium have no such proof, and no figure of theirs is worse than its pin. Small, before and after, in %:

| | before | after |
|:--|--:|--:|
| definitions proved | 59.57 | 59.50 |
| names in imports proved | 58.20 | 57.84 |
| uses of used declarations proved | 57.37 | 57.31 |
| lists of references `complete` | 85.92 | 85.92 |
| definitions answered right | 78.28 | 78.28 |
| proofs at uses that javac cannot bind | 1,061 | 1,047 |

0 wrong. The two runs were compared use by use: 72 proofs are lost, 40 of them names in imports, and none is new. All 72 lead out of one of four samples, each a build of its own, into the library's build. javac, which is given both at once here, says that all 72 were right; a sample's own build takes the library as a published JAR.
The 14 at uses that javac cannot bind are in two files of one of these samples and lead the same way. Two pins of small move for it, `imports_proved` and `exact_at_unbound_uses`; the fall is the rule's (ADR 0049). `just bench-complete` holds its pins on small and on `medium-without-aspectj`. Large is not run. `just bench jfl-instructions small`: definition +0.22 %,
hover +0.25 %, references +0.24 %, the other five within 0.01 %. A second try for each name that asked for a premise, though the first bound it, adds nothing to that.

**PREC-26: a name is likely where something in reach says that it may mean another class than the view's** (2026-12-30; the same machine, other lanes computing beside it). `just precision` before and after, in %, with no JAR cached, as every suite runs. All of it is the rule for `Enum` and `Record`, whose members a later JDK may add to:

| | small | lombok | medium |
|:--|--:|--:|--:|
| definitions proved | 59.50, 58.43 | 66.30, 64.28 | 64.33, 64.15 |
| definitions `complete` | 39.43, 38.72 | 41.23, 39.97 | 0, 0 |
| used declarations' uses proved | 57.31, 56.34 | 64.07, 62.08 | 60.31, 60.13 |
| common methods' uses proved | 31.23, 30.98 | 24.95, 21.67 | 23.30, 23.18 |
| names in imports proved | 57.84, 57.84 | 82.17, 82.17 | 92.46, 92.46 |
| lists of references `complete` | 85.92, 85.92 | 20.73, 20.73 | 0, 0 |

0 wrong before and after. **javac calls every withdrawn proof right that it can judge:** about 1,100 definitions on small and 2,830 on lombok, for none of the proofs before was wrong. The places stay in the answers, as likely. `jfl`'s list has the members of the JDKs so far, so none of these was wrong with one of them: this is the price of a promise about later ones.

The pins, old and new. Small: `definitions_proved` 59.65, 58.43; `references_proved` 57.45, 56.34; `common_methods_proved` 31.23, 30.98; `definitions_complete` 39.53, 38.72. Lombok: `definitions_proved` 66.3, 64.28; `references_proved` 64.07, 62.08; `common_methods_proved` 24.95, 21.67; `definitions_complete` 41.4, 39.97; `definitions_by_layout` 2.39, 2.34; `references_by_layout` 2.35, 2.3. And one count of small, of the proofs where javac binds nothing: `exact_at_unbound_uses` 1047, 1043.

**`definitions_complete` falls here as it did for PREC-21, by the owner's decision in ADR 0049 and not to prevent a wrong `complete`,** so it is no row of the table under "When `precision` is red". The two together, in points: lombok 1.49 and 1.43, 2.92; small 0.05 and 0.81, 0.86. Another fall of it on lombok goes to the owner first.

**What cached JARs cost.** No corpus has a cache of its own, so two were made for each: 1,237 files of six third-party JARs repeated, and the same with the repository's own modules besides, as a published older version would have them (a JAR for each `src/main/java`, its classes by name alone). "Not read" is a table that knows of no JAR what it has: so it is before the first look has ended, and with one JAR whose directory cannot be read. Definitions proved, then names in imports proved, in %:

| | small | lombok | medium |
|:--|--:|--:|--:|
| no cache | 58.43, 57.84 | 64.28, 82.17 | 64.15, 92.46 |
| third-party JARs alone, the usual case | 58.43, 57.84 | 64.28, 82.17 | 64.03, 92.20 |
| the repository's own published JARs too | 26.19, 10.70 | 40.93, 35.11 | 37.18, 20.67 |
| not read | 26.09, 10.42 | 40.93, 35.11 | not run |

So whoever has the repository's own modules in a cache gets nearly every import out of a source root as likely until the model says what the build takes. The made JARs lie in Gradle's `modules-2`; `~/.m2/repository` is asked by the same rule, so `publishToMavenLocal` and `mvn install` cost the same, and a Maven build of several modules has that after its first `install`. **One JAR that cannot be read costs as much**, since it may have any class; one of which only the packages are known costs those. Of the 683 different JARs on this machine (two versions of Gradle, Maven and the corpora; no build's cache is here) none is refused but two empty files, a test's data, and the largest is a twentieth of our caps or less in its directory and a sixth in its entries. PREC-29 names such a JAR in `status`.

**How long the first look takes** (PREC-29; the same made caches, 1,237 to 1,276 JARs, files in memory, one job at a time, six looks each by a loop in the bench that is not committed): small 2.1 to 2.4 s, lombok 4.6 to 6.2 s, medium 4.8 to 5.5 s. A look not asked for the views' packages, on which alone the imports rest, takes as long: nearly all of it reads class files for supertypes.

Third-party JARs cost medium 0.12 points, for some have a class of its full name; small and lombok nothing.

**The list of Gradle's own packages costs nothing here:** no corpus of the three declares a class in one of them.

**Until the first look has ended every import out of a source root is likely,** with the figures of "not read", and the reason says to ask again. It begins once the view is read. One thread, files the system had read before, a busy machine: 2.1 s with 1,255 JARs for what small asks, 2.3 to 2.4 s with 1,237; for what lombok asks 4.7 to 7.0 s with 1,276. Most of that is the made cache's: one of its six JARs is very large. A cold disk was not measured. For what medium asks it took 4.8 to 5.5 s with 1,237 to 1,260 and ended at the 2 GB of a run, with the classes known and the types above the view's not, for the large JAR is there 206 times; the average JAR here has a directory of 36 KB. The names of the classes add nothing to it that can be told from noise (small, three looks each: 2.11, 2.12 and 2.12 s without, 2.13, 2.14 and 2.14 s with them).

`just bench jfl-instructions small`, against the commit before: definition +0.45 %, hover +0.52 %, references +0.44 %; symbols, the index, the walk, opening and the tables of names within 0.05 %. The premises make no second pass now but for a proof that failed: the scope rules, and the question which names are worth a proof, are asked once, with each premise granted.

**PREC-22: nothing is proved where a tool other than Lombok changes written classes** (2026-12-29; the same machine, other lanes computing beside it). Of the corpora only medium shows a sign, in one project that AspectJ compiles. `just precision medium`, before and after, in %:

| | before | after |
|:--|--:|--:|
| definitions proved | 64.74 | 64.53 |
| used declarations' uses proved | 59.18 | 59.07 |
| common methods' uses proved | 20.56 | 20.56 |

What is withdrawn is likely, at the same place. No proof is wrong and no list falsely `complete`, before or after. Every figure of small and lombok is as before. No pin moves.

**And no list of medium without its AspectJ files was `complete` any more**, which `just precision` cannot show: medium's own `.aj` files withhold every list there. The card did not run `just bench-complete`, against step 2 of "When `precision` is red", and that job was red on `main` (2026-12-30).
The copy had lost its `.aj` files and kept AspectJ's compiler, so with `@DeclareParents` in Java files of other projects one project was changed, and that took `complete` from every list of the view. Two things were put right: references that need no unwritten use keep `complete` (plan §2.1), and the copy has no AspectJ at all.
`just bench-complete medium-without-aspectj`, how many of 400 references answers are `complete`, 0 places missed in each run:

| | types | methods | constructors | fields |
|:--|--:|--:|--:|--:|
| the pins, from IDX-62 | | 258 | | 348 |
| PREC-22, the copy with the compiler | 0 | 0 | 0 | 0 |
| the narrower rule, the same copy | 382 | 57 | 0 | 347 |
| the narrower rule, the copy without the compiler | 384 | 269 | 0 | 348 |

The third row is what a view keeps whose one project AspectJ compiles, with an aspect in Java that adds to classes: any `public` method of a class that can be extended may be lent by a changed class, so most methods stay without `complete`. The new copy exercises nothing of the rule; `tests/definitions/class_tools.rs` holds it.
The pin of methods moves up, 258 to 269. By reading, the copy is not where the 11 come from: before PREC-22 no answer read a compiler in a build file. They are then answers that got better since IDX-62; which card gave them was not looked for.

**PROJ-10's second step, first part: a builder's calls lead to what they set** (2026-12-29; 4 vCPU Xeon at 2.60 GHz, another lane computing beside it). `just precision lombok` judges the calls of the methods that Lombok wrote for a builder, and pins what it finds. Of 805 calls that set a field 96.40 % lead to it and are listed in its references;
of 301 that start or end a chain 94.68 % lead to the class; none of both leads elsewhere (`builder_calls_led_elsewhere`). 43 of the 45 that lead nowhere are behind `Outer.Inner.builder()`. No other figure of small, medium or lombok moves, `references_complete` neither: those fields' lists were not `complete` before.

**`accessor_uses_listed_unbound`, 17, is new.** The references of a field list 17 calls that javac binds to nothing, for want of the type of an argument from a library. They were read: each chain starts with the field's class. Before, no list had such a call, and the bench would have called it another field's.
A number that moves is to be read again; `accessor_uses_listed_elsewhere` stays 0 for the calls that javac binds.

Through the daemon on lombok, warm, the two builds in turn, three times each place, p50 / p95 / max in ms:

| | places | before | after |
|:--|--:|--:|--:|
| definition, calls on a builder | 955 | 0.78 / 2.04 / 4.2 | 0.99 / 1.42 / 2.8 |
| the same, of `id` and `name` | 46 | 0.75 / 0.92 / 1.1 | 1.03 / 1.54 / 2.2 |
| definition, every `.id(` and `.name(` | 2,255 | 1.76 / 4.89 / 17.1 | 1.79 / 4.99 / 19.1 |
| references, fields in files with `@Builder` | 814 | 5.85 / 14.2 / 93 | 7.61 / 16.8 / 97 |
| the same, of `id` and `name` | 37 | 13.9 / 18.9 / 19.9 | 15.7 / 20.8 / 26.0 |
| references, `id` and `name` of other classes | 466 | 31.4 / 69.0 / 215 | 31.7 / 67.7 / 216 |

The first question of a fresh daemon, medians of 8 starts: the references of such an `id` 104 to 113 ms, of the slowest `id` of the corpus (no builder) 216 to 223 ms (at most 388 and 371), a definition behind `builder()` 1.1 to 2.7 ms, for the file is parsed now. `just bench jfl-instructions`, against the commit before:
small definition +0.16 %, hover +0.17 %, references +0.05 %; lombok definition +0.61 %, hover +0.30 %, name tables +0.22 %, references +0.06 %; the others within 0.02 %.

**PROJ-06's second step, S3b: the implementations of a method list the fields whose accessors take its place** (2026-12-29; the same machine kind). `just precision lombok` asks the implementations of the 520 written methods that have the name of one that an accessor implements, by javac with
Lombok, and pins three figures: `accessor_implementations`, the 99 pairs of a method and a field whose accessor is what a class has for it; `accessor_implementations_listed`, 100 % of them; and `accessor_implementations_wrong`, 0. With 99 pairs one is worth a whole percent, so the allowance of the share is 2.1: one or two lost by a change elsewhere do not
fail it, three do. A field listed wrongly fails it at once. 11 more fields are listed in files that javac did not read and are not judged. No other pin moves.

549 methods of the corpus's interfaces and abstract classes that are named like accessors, `jfl/implementations` through the daemon, warm, the two builds in turn: p50 27.4 to 27.9 ms, p95 114 to 118 ms, p99 142 to 144 ms, max 151 to 154 ms; 114 fields listed, none before, and the exact hits and `complete` are the same.
`just bench-queries small`, 10 pairs in turn: implementations of methods, of types and of widely used types level (-0.4, -0.7 and -1.1 % at p50, the medians of the pairs).

**PROJ-06's second step, third slice: a field's references list the calls of its accessors** (2026-12-29; 4 vCPU Xeon at 2.60 GHz). `just precision lombok` asks the references of the 2,159 fields that javac with Lombok binds a call of an accessor to, and pins two figures: `accessor_uses_listed_at_their_field`,
67.97 % of the 11,014 calls, and `accessor_uses_listed_elsewhere`, 0. 5,568 listed calls are in files that javac did not read and are not judged. 0 wrong proofs and no false `complete` on small, medium and lombok; no other pin moves.

| | before | after |
|:--|--:|--:|
| those 2,159 fields, `textDocument/references`, warm, p50 / p95 / p99 / max | 1.5 / 4.5 / 7.6 / 158 ms | 9.2 / 23.5 / 44.4 / 196 ms |
| the slowest of them, the first question of a fresh daemon | 87 to 150 ms | 237 to 326 ms, median 287 (14 starts, 5 over 300) |
| the same field, asked again | 0.5 to 1.2 ms | 147 to 270 ms, median about 185 |
| `just bench jfl-instructions` small: definition, hover, references, symbols | 439, 408, 919, 1,238 M | 284, 252, 740, 884 M |
| the same on lombok | 675, 662, 6,440, 2,735 M | 344, 331, 5,091, 2,183 M |

Another lane was computing beside these runs; on a quieter machine the slowest took 230 to 278 ms cold. It is a field whose accessors have a common name: the allowance for proofs ends after some of the files, and the answer counts the rest as not checked. **The fall in instructions is none of the accessors' doing:** a file's line index now passes over 16 bytes at a time where they hold no line end and nothing but ASCII, and that
change alone, on the commit before, gives -35.4 % for definition and -38.2 % for hover on small. `just bench-queries small`, 12 pairs in turn: references of common
names 12.9 % faster at p50 (the median of the pairs), of rare names 11.3 %, of widely used types level. Three rounds before had shown the rare names' row 22 to 24 % slower; its pairs lie between -30 and +51 %, so three rounds do not judge it.

**PROJ-06's second step, second slice: a call of an accessor leads to its field** (2026-12-28; the same machine kind). `just precision lombok` learns two figures: `uses_of_accessors`, the calls of a field's accessor that javac with Lombok binds (11,014), and `accessors_led_to_their_field`, the share
with one likely answer that is that field (69.07 %, pinned). An answer elsewhere counts in `likely_wrong` (0.03 %): 6 of these calls, each listing written methods of the name as it did before. Before, these calls were not judged; no other figure moves. `just bench jfl-instructions`: small definition +0.03 %, hover +0.03 %; lombok
definition +0.12 %, hover +0.14 %.

**PROJ-06's second step, first slice: accessors by name** (2026-12-28; the same machine kind). On lombok: definitions proved 63.0 to 68.9 %, `complete` 39.1 to 42.8 %; used declarations' uses proved 61.0 to 66.6 %; common methods' 16.2 to 24.3 %; 0 wrong. 112 proofs are new that javac judges by half
(159 and 888 now); all were read. `just bench jfl-instructions`: small within 0.4 %; lombok `references` 11,420 to 11,642 M (+2.0 %), `name_tables` +0.9 %, the other six within 0.6 %.

**PREC-05's second step, members behind a field** (2026-12-28; Intel Xeon at 2.60 GHz, 4 CPUs, 16 GB). On lombok: definitions proved 60.2 to 63.0 %, `complete` 37.4 to 39.1 %; used declarations' uses
proved 58.2 to 61.0 %; common methods' 14.4 to 16.2 %; 0 wrong. 701 proofs are new that the reading without Lombok does not judge, 20 that only the one with Lombok does (109 now) and 681 at uses that javac cannot
bind (826 now); how each was read is in PREC-05's card. `just bench jfl-instructions small`: `references` 1,619 to 1,636 M (+1.0 %), the other seven within 0.4 %.
The same 1,000 places against the commit before PREC-06 (71cfc49), so that the steps add up in one table. Each place counts by the best of its fourteen
runs, alternated, under load 2.3 to 3.7. This table was corrected later that day: the first one, by seven runs of 2026-12-26 on a more loaded machine (load 5 to 6), said +6.4 % and +7.7 %, which was too little.

| | before | with PREC-06 and both steps |
|:--|--:|--:|
| places that parse their file; that are proved | 368; 320 | 398; 365 |
| the 1,000 definitions together | 762 ms | 823 ms (+8.0 %) |
| the 1,000 hovers together | 750 ms | 817 ms (+8.9 %) |

**PREC-14, a name's facts from a parse of its member** (2026-12-28, the same machine). tree-sitter is given the file without the members, types and imports that hold no name asked for. The same 1,000 places against 71cfc49 and against
e5b0817, the commit before; each place by the best of fourteen runs, alternated, the machine's load falling from 5.3 to about 3.3:

| | 71cfc49 | before | with it |
|:--|--:|--:|--:|
| the 1,000 definitions together | 774 ms | 840 ms (+8.5 %) | 229 ms (-70 %) |
| the 1,000 hovers together | 760 ms | 835 ms (+10 %) | 217 ms (-71 %) |

The parses alone, with timers in the build: 1,271 ms for 809 whole files, 104 ms for 924 parts (8.2 %). There are more of them, since another member of a file asked before is a parse of its own.
`just bench jfl-instructions small`, against the commit before: `references` 1,636 to 914 M (-44 %), `definition` 714 to 439 M (-39 %), `hover` 405 to 408 M (+0.7 %), the other five within 0.1 %.
No share of `just precision` moves on small, medium or lombok. **The facts of a part are held against the whole file's** at every name of every file: 182,396 names of small, 1,227,651 of medium and 1,134,834 of lombok, none other and none missing.
`just precision small` does it each time (17 s, pinned at 0) and `just precision medium` too (130 s); lombok's was asked once (250 s).

**PREC-05's third step, `new`, a cast and a `var` made by `new`** (2026-12-28, the same machine, with other work beside it, load 5.7 to 8.3). On lombok, against the commit before: definitions proved 68.9 to 69.1 %, `complete` 42.8 to 42.9 %; used declarations' uses proved
66.6 to 66.8 %; common methods' 24.3 to 25.3 %; 0 wrong, and no new proof is outside of what javac judges without Lombok. `just bench jfl-instructions small`, against the commit before: none of the eight moves by more than 0.4 %.
The 1,000 places of PREC-14's table, each by the best of fourteen runs, alternated:

| | 71cfc49 | before | with it |
|:--|--:|--:|--:|
| the 1,000 definitions together | 781 ms | 232 ms (-70 %) | 231 ms (-70 %) |
| the 1,000 hovers together | 768 ms | 219 ms (-72 %) | 218 ms (-72 %) |

**None of those places is proved by this step**, so its cost was asked apart, at 1,032 places of small behind `new`, a cast or a `var` made by `new` (found by a rough reading of the text; load about 9; fourteen runs, alternated):

| a first definition, in the mean | places | before | with it |
|:--|--:|--:|--:|
| proved now | 174 | 281 us | 352 us |
| a part parsed that proves nothing | 156 | 304 us | 574 us |
| all of them | 1,032 | 287 us | 353 us |

**The memory of kept trees** since PREC-14: over the 1,000 definitions the process grew by 16 to 17 MiB at 71cfc49 (six runs) and by less than 3 MiB in each of twelve runs since. The bounds are the old ones, 1 MiB of text and as much of what was parsed, so a full cache of whole files may still take the
14 MiB above.

On large, after both and with variables looked at: definitions proved 18.5 %, `complete` 13.5 %; uses proved 15.5 %, in the list sent 53.4 %; common
methods' uses proved 0.5 %; likely answers of another place 0.17 %, and 30 at variables; no wrong proof and no `complete` list without a use.
After PREC-04: definitions proved 22.6 %, `complete` 16.6 %; uses proved 19.0 %, in the list sent 55.3 %; common methods' uses proved 0.9 %; likely answers of
another place 0.18 %, and 31 at variables; no wrong proof and no `complete` list without a use.
With the layout: definitions proved 22.7 %, 0.03 % by it, `complete` 16.58 %; uses proved 19.1 %, 0.04 % by it, in the list sent 55.4 %. It gives little there and on small: large's tests mostly
extend a library's class, which may have a member type of any name, and small keeps its tests in modules of their own. No wrong proof and no `complete` list without a use.

**PREC-04 also closes supertypes of the same directory**, so fewer methods may be lent unseen: `just bench-complete small`, references of methods `complete`
at 91.2 % of 400 for 83.0 %, definitions at uses 29.8 % for 25.8 %, and every other row the same; no file missed on any tier. `just precision small`
says `references_complete` 86.35 for 85.33. `just bench jfl-instructions small`: `references` 1.72 G for 1.63 G (+5.6 %, more files that can prove something are parsed),
`definition` -0.2 %, `hover` -2.7 %.
The layout's proofs move no share of `complete` in `just bench-complete` on any tier. The same instructions with them: `references` 1.72 G (-0.4 %), `definition` +0.2 %, `hover` +0.3 %: in the
body of a class that may inherit a type of the name from outside the view, no type is asked for by a parse any more. Without that, the parses for proofs that fail used up the allowance on large, and
fewer of its uses were proved than before.

**PREC-04's third commit, what a type's name means when a file that no table holds may declare it too:** against adfaa83, `just precision` says the same of small and large to the last figure,
and on medium `references_proved` 47.47 for 47.48. Its documentation has 193 samples of one qualified name in Java and in Kotlin, and no proof of an import of one is given any more.
`just bench-complete`, small and medium: every share and reason the same, no file missed. `just bench jfl-instructions small`: `definition` 703 M (+2.0 %), `references` 1.77 G (+1.3 %),
`hover` 413 M (+0.3 %), the rest within 0.2 %.

**What the proofs' allowance costs and spares** (PREC-03, 4 MiB parsed a list; medium): 445 of the 2.5e4 places of 50 widely used types go
unchecked, and 7,699 with 2 MiB. Without an allowance 39.2 % of the uses are proved and 78.1 % are in the list sent. Those 50 lists took 199 to 281 ms at
p95 in four runs and at most 344 ms, common method names 100 to 136 ms at p95, all `just bench-queries medium` on the machine above, with other
lanes building beside most of the runs, so upper bounds, and all but one from before the next paragraph's check.

**A file is parsed only when the tables have something its sites may be proved to be** (PREC-03). Of the 456 files that `references` parsed for its 20 common
names, 9 gave a proof of the declaration asked, 24 of another, and 423 of nothing: mostly, no type of the file has a member of the name
and no import names one of the view. The tables say so before the parse (`Resolver::may_be_member`, `may_be_type`). The definitions proved
are the same share to two decimals on small and medium, and the uses proved rise by 0.1 to 0.3 points, since the allowance now goes to files that can use it.
`just bench jfl-instructions small`, against 43f74ad:

| | before | after | |
|:--|--:|--:|--:|
| `definition` | 3.63 G | 0.68 G | -81 % |
| `hover` | 3.54 G | 0.41 G | -88 % |
| `references` (common names) | 4.24 G | 1.63 G | -61 % |

The other five operations are within 0.1 %. The tables are asked once a file for what its sites have in common, with one step budget a file and under the
deadline: asked again for each site, 2,265 uses of `setState` on large took 2.3 to 3.3 s in the look-up alone, under a 2 s deadline, and take 4.5 ms;
5,000 calls in a made file of 300 nested types 3.0 to 5.4 s, and 1.3 ms (one session of a release `jfl lsp`, three or four requests each, other lanes building).

- **IDX-52, IDX-54 and IDX-55**: `references_complete` on small is 85.64, for wrong `complete` answers now withheld ("When `precision` is red", the table).
- **Right** is the declaration javac binds, among at most five; or its class, where the arguments leave more than one constructor.
- **What "0 false `complete`" covers.** A `complete` list of references without a use that javac knows, and since PROJ-06 a `complete` definition that does not list
  the declaration javac binds, at every use asked. Neither small nor lombok has one.
  A use that javac cannot bind stays unjudged for `complete` too.
- **What "0 wrong proofs" covers.** A proved definition is wrong unless every place it has is right. A proved reference is
  wrong at a use of any other declaration, of the JDK, or of a variable, a type variable or a package: a variable that shadows a field
  is the likeliest wrong proof. A definition proved at such a use is wrong when it names a member or a type of the view, or another file; `jfl` proves none there.
  A record's component is right for the parameter that its compact constructor takes unwritten, which has no other place.
  **Not covered**: a proof where javac cannot bind the name, or in a file it does not read (on small `documentation` and the sources outside `src/*/java`). The run counts both,
  and lists each proof in a file javac read at a name without a row: there is none.
- **The likely answers at variables** (13 on small and medium) name a field that the variable shadows: a pattern variable
  (`x instanceof T name`), or a variable or parameter used inside an anonymous class.
- **Large's column** was run before variables were looked at, and before every place of a proof had to be right.
- **Another class's** is a use of a member of another class, the JDK's included, that neither overrides the asked one nor is overridden by it, among those of the first 50 places that javac can judge.
- **No library is on javac's classpath**: nothing is fetched beyond the corpus. What javac then cannot bind is left out and counted, and so is a call among overloads when an argument's or a parameter's type is unknown, since javac takes any of them; and so is a class that two modules declare, since javac reads all modules as one. On small, 20 JARs (20 MB) would bind about 16,000 places more, five in six of them library names; of the uses of small's own declarations 3 % are lost without them.
- **No deadline can pass in the run**, so an answer that a real one cuts short is not seen, and the figures do not depend on the machine: runs on small, alone and beside the medium run at a load of 8 on the 4 CPUs, gave the same figures to the last digit.
- **The likely wrong ones are of four kinds**, on PREC-01's card. Most on large are a record's canonical constructor.
- **Why all of small's declarations**: a few have most of the uses. With 1,000 drawn, the share proved was 22, 25 or 44 % by the seed; all of them give 27 %. Medium's and large's are samples: compare them only with runs of the same recipe on the same corpus.
- **IDX-53** took references `complete` on small from 86.9 to 86.1 %, by withholding it where a subtype may lend the method; nothing else in the small and medium columns moved. The pin starts after it.
- **The table of PREC-01 differs** by its sample, by javac's libraries on small, and by counting an answer whatever it said.
- **Beside `bench-complete`**, whose groups have as many draws of each kind: here a share is of the declarations as they are, and only used ones.

`just precision small plant` spoils an answer of each kind: eleven wrong proofs and six false `complete` are listed, and it fails. The eleven: a definition with a wrong place beside the right one, one at a variable, one that holds only with Lombok and one at a static import's name, with a place that it does not name; in each of two references lists a use of the JDK's, one of a package (a row like a variable's) and an import of other members; and in one of them the use that holds only with Lombok. The six: a definition, one at a static import's name without one of its members, two lists without a use and two without an import. A likely answer of another place, at a static import's name, is listed too (PREC-19). One more is within the allowance of `likely_wrong`, so the run itself says whether it listed these three counts, and names them when it did not.

#### Generated code beside the answer (IDX-52)

2026-12-25, `just bench-complete`; counts by a fixed seed, so the machine does not matter. On `main` before it, one file that imports a known processor's package withheld every references and implementations answer of the view. Now it withholds those whose target generated code may use (`GeneratedSourcesUnknown`), and the rest say it beside the answer.

| asked, of 400: complete, and in brackets withheld for generated code | small | medium | large | medium without its 13 AspectJ files | large without its 123 Groovy files |
|:--|--:|--:|--:|--:|--:|
| references of types | 395 (0) | 0 (16) | **389** (2) | **384** (16) | 390 (1) |
| references of methods | 358 (9) | 0 (99) | 0 (48) | 0 (86) | 0 (45) |
| references of constructors | 0 (11) | 0 (74) | 0 (68) | 0 (69) | 0 (68) |
| references of fields and other members | 350 (10) | 0 (40) | 0 (22) | **336** (40) | 0 (21) |
| implementations of types | 360 (7) | 0 (55) | **369** (25) | **334** (47) | 374 (21) |
| implementations of methods | 360 (9) | 0 (52) | **381** (16) | **336** (46) | 384 (12) |

The last column is the first version's (2026-12-24) and was not measured again.

- **Small falls** (`references_complete` 86.35 to 85.64): its two JMH benchmarks were not on the list, and no processor was looked for in its Kotlin build logic, whose names count whole, those with other letters or in backquotes too. IDX-52's card has what each rule costs. The statement now stands beside most of its complete answers.
- **Medium stays at 0**, on its AspectJ files alone (IDX-48). The two right columns are scratch copies with those files deleted, to show what each lock holds; they are not the corpus. Even so no method is complete there: a file of another language may lend any of them to another type (IDX-55).
- **Large gives most types, and no method or field,** with its Groovy files or without: other languages' files that are not safe to read by name count for every member. A few answers more or fewer hit the deadline in each run.
- No answer of any of the five contradicted `rg` (0 missed).
- **Instructions** (`just bench jfl-instructions small`, against c2ccaf9): `name_tables` 34.02 to 35.80 million, +5.2 % (every import and annotation name is looked up among the processors); `open` +1.2 %, `definition` +2.2 %, `hover` +3.7 %, `references` +1.5 %, `symbols` +2.2 %.
- **Memory** (`just bench jfl-memory medium`, on the 4-CPU sandbox with other work beside it): `rss_peak` 115.1 to 118.0 MiB in four runs, 112.9 to 115.8 in three of the commit before. The ranges overlap; the means differ by 1.5 %.
- **Fuzzer:** `just fuzz-changes 1 50 150` and `just fuzz-changes 1 30 150 churn`: no wrong answer (its tree has no annotation processor, so this says that nothing else broke).

### The daemon's IPC (IDX-12, `just bench-daemon`)

`crates/jfl-composition/benches/daemon.rs` times the daemon as a client meets it: the test daemon binary (the `jfl daemon` entry) spawned detached through `jfl-process` by a real proxy, in a scratch state directory, release build.

- **Spawn to ready**: a proxy that finds no daemon until the answer to its first request: the spawn lock, the second check, the spawn, the notify handshake, connect, the version handshake and one `jfl/status`. Twenty spawns, each daemon stopped with `jfl/stop` after.
- **Connect and handshake** against a running daemon: a new connection, its handshake request and the daemon's answer, 500 times.
- **A trivial request's round trip**: `jfl/status` (no view in it) on one open connection, 5,000 times.

No corpus: none of it reads a Java file (the queries' costs are the views' and the resolver's suites). Measured 2026-11-19 (IDX-12) on the 4 vCPU Xeon VM (Intel Xeon @ 2.10GHz), one other lane building:

| | p50 | p95 |
|:--|--:|--:|
| spawn to ready | 1.94 ms | 2.29 ms |
| connect and handshake | 50.1 µs | 85.2 µs |
| `jfl/status` round trip | 36.0 µs | 59.6 µs |

The table is the review round's build (2026-11-19): the proxy waits with `poll(2)` instead of
socket timeouts, the notify wait polls the child's pidfd, the daemon writes through a writer task
per connection. The first build measured spawn to ready 1.51 / 1.79 ms, connect and handshake
52.5 / 94.4 µs, the round trip 48.1 / 59.4 µs: the round trip lost its two `setsockopt` calls per
read; spawn to ready gained about 0.4 ms (opening the pidfd, the writer task, and another lane's
build beside it: within this VM's noise for 20 samples).

- **A cold `jfl` call** against a running daemon pays the connect and handshake once (about 0.05 ms) and a round trip per request (about 0.04 ms): together under 1 % of `jfl def`'s proposed p50 of 20 ms (plan §1.7); the first call of a session that must spawn the daemon pays about 2 ms more, before any index exists.
- **The round trip** is the floor every query's answer adds to its own work: two frames through `jfl-protocol`'s decoder, one current-thread runtime hop and the writer task's.

### `jfl lsp` end to end (LSP-02, `just bench jfl-lsp`)

`tools/jfl-bench/src/jfl.rs` drives the release `jfl lsp` as a client would, over its stdio, each
session under `timeout`: a fresh state directory (no daemon, no stored summary), so the cold
session's first definition pays the daemon's spawn, the view's open (its own directory read first,
the rest `Pending` and settled after the answer) and the query; then 2 untimed and 10 timed rounds
of a definition at each of 20 usage sites (seed 1); then a second session started while the
daemon still runs. Plan §1.7's rows from M1 are measured this way (through `jfl lsp`).

Measured 2026-11-24 (LSP-02, after its review: the definition result is the exact locations or
a proved owner's overload set, nothing else) on the 4 vCPU Xeon VM (Intel Xeon @ 2.10GHz, 15 GB),
another reviewer building beside it (load average 3 to 4); one sample each for the single-shot
rows:

| | small (junit-framework) | medium (spring-framework), two runs |
|:--|--:|--:|
| `initialize` (cold process, budget < 200 ms against a warm daemon) | 3.6 ms | 4.1 / 4.5 ms |
| first useful answer from the process's start (budget < 2 s, medium) | 72.4 ms | 232 / 219 ms |
| `initialize`, warm daemon | 3.9 ms | 5.3 / 4.8 ms |
| first definition of the warm session | 5.0 ms | 6.2 / 6.7 ms |
| definition round trip over LSP, p50 | 1.16 ms | 0.72 / 0.70 ms |
| definition round trip over LSP, p95 | 10.5 ms | 4.2 / 4.4 ms |
| definitions with a location in the result (of 20) | 11 | 14 / 14 |

The first build (before the review), on the same VM: `initialize` 3.5–5.3 ms, the first useful
answer 52 ms (small) and 239–243 ms (medium), definition p50 0.66–0.86 ms and p95 2.5–7.7 ms;
19 and 20 of 20 definitions had a location then, because unproved candidates were sent too.

- **`initialize`** never touches the daemon (plan §2.5), so warm and cold are the same work: the
  process's start and one answer on the session's main loop.
- **The first useful answer** on medium is a quarter of a second: the spawn (about 2 ms), the
  open of the request's own directory and the query; the rest of the view (9.2k files) is read by
  `settle` after the answer, which the next request waits behind (an untimed one here), then the
  store's write-back in slices of 256 summaries between requests. Until `settle` has published,
  an answer is partial, and its envelope says so (`ModulePartlyIndexed`; LSP's definition result
  has no place for it).
- **Definition through `jfl lsp`** adds the proxy's link thread and two frames each way to the
  daemon's own cost (`just bench-queries`); well inside plan §1.7's `jfl def` row (p50 < 20 ms,
  p95 < 50 ms), which LSP-06 gates.
- Hover through the proxy is not measured: LSP-03 announces it (the LSP-02 card's "Left").

### Syntax diagnostics through the coordinator (LSP-04, `just bench-diagnostics`)

**Allocator (2026-12-21, IDX-17 slice 3).** Until IDX-17's slice 3, this bench ran on the system allocator, not the
daemon's mimalloc: it named no item of `jfl-composition`, so the crate's `#[global_allocator]`
was not linked into it. Every figure below that predates 2026-12-21 is a system-allocator
figure. The mimalloc baseline (on small: edit p50 0.2045 → 0.1905 ms, p95 1.739 → 1.63 ms, and the coordinator's own cycle about 5 µs → 0.9 µs; six interleaved runs per arm, every run listed) is
in `doc/tasks.md`, under IDX-17's "Done (slice 3)".

`crates/jfl-composition/benches/diagnostics.rs` reads every tracked `.java` file into memory, then
per file, on one thread: opens it in `jfl-application`'s diagnostics coordinator and publishes its
first compile, then times an edit that breaks it (an unclosed class appended) from the
coordinator's `did_change` to the publication it decides: the job's start, the syntax pass
(`jfl-adapter-java`'s parse, summary and diagnostics) and the reply's delivery. The same cycle
without the parse is the coordinator's own share. **In process, no transport:** the compute part
of didChange to `publishDiagnostics`; what a client waits, through `jfl lsp` and the daemon, is
the next section.

Measured 2026-11-24 (LSP-04) on the 4 vCPU Xeon VM (Intel Xeon @ 2.10GHz, 15 GB), another lane
building beside it (load average about 2); one run each:

| | small (junit-framework, 1,813 files) | medium (spring-framework, 9,294 files) |
|:--|--:|--:|
| didChange to publication, p50 | 0.29 ms | 0.40 ms |
| didChange to publication, p95 | 2.38 ms | 3.01 ms |
| didChange to publication, max (the largest file) | 17.2 ms | 61.0 ms (`SpelCompilationCoverageTests.java`, 0.32 MB) |
| the coordinator alone, p50 / p95 | 6.8 / 50.1 µs | 10.7 / 70.7 µs |
| diagnostics published per breaking edit | 1.0 | 1.0 |

- The syntax pass is the cost: the parse and extraction of plan §1.7's per-file row (p95 ≤ 5 ms,
  max ≤ 200 ms), which these rows are inside. The coordinator adds tens of microseconds (the copy
  of the edited text into its `Text` included); one outlier of 49 ms on small, a pause of the
  loaded VM, not reproduced on medium (max 0.58 ms).
- A large file costs its parse: 61 ms for medium's largest, about 12 ms for small's
  (`Assertions.java`, 0.14 MB). The edit re-parses the whole file (no incremental parse yet).

### Pushed diagnostics through `jfl lsp` (LSP-04, `just bench jfl-lsp`)

The `jfl-lsp` suite's cold session declares `textDocument.publishDiagnostics`, and after its
definitions takes `diagnostics` (200) files spread evenly over the corpus's sorted `.java` list,
then its largest: each is opened (its first publication awaited), then a `didChange` that appends
an unclosed class is timed from its write to the publication of version 2 (the proxy's link, the
daemon's coordinator, the syntax pass on its blocking pool, the publication frame and the way
back), then closed (the empty set awaited). What a client waits after an edit.

Measured 2026-11-24 (LSP-04, second slice) on the 4 vCPU Xeon VM (Intel Xeon @ 2.10GHz, 15 GB),
another lane building beside it (load average about 3); release build, one run each on the final
code (a first run, before the disk check at each change became a stat, in brackets):

| | small (junit-framework, 182 files) | medium (spring-framework, 198 files) |
|:--|--:|--:|
| didChange to `publishDiagnostics`, p50 | 0.82 ms (0.98) | 1.08 ms (1.00) |
| didChange to `publishDiagnostics`, p95 | 3.42 ms (4.08) | 5.19 ms (5.79) |
| the largest file | 15.0 ms (24.5), `Assertions.java`, 0.14 MB | 76.3 ms (95.3), `SpelCompilationCoverageTests.java`, 0.32 MB |

- The parse is the cost, as in process (the previous section): the transport adds about half a
  millisecond at the median. Plan §1.7 has no row for syntax diagnostics; after a `didChange` they
  are inside the per-file parse row's maximum (200 ms), the freshness lag's p95 (100 ms) and far
  inside single-file semantic diagnostics' p95 (3 s, E3). A shell edit is another path, not
  measured here: the daemon sees it at its next tick (2 s) or the document's next notification, so
  its lag is up to a tick plus these times.
- Medium's largest file takes about 15 ms more than its in-process parse (61 ms). Not broken down:
  the loaded VM, and a background step of the cold session's daemon (a settle or write-back slice
  runs to its end once started) are candidates.

### M1's rows through `jfl lsp` (LSP-06, `just bench jfl-lsp`, `just bench jfl-worktrees`)

Measured 2026-12-22 on the 4 vCPU Xeon VM (Intel Xeon @ 2.30 GHz, 16 GB), load average 1.4 to 2.9,
no build beside it; release build. Medians over runs: small six, medium three (its
worktree rows four), large two (its worktree rows one). `doc/eval/m1.md` holds them against plan §1.7.

| | small | medium | large (elasticsearch) |
|:--|--:|--:|--:|
| `initialize`, cold / warm daemon | 5.5 / 4.8 ms | 5.5 / 5.0 ms | 5.0 / 4.9 ms |
| first definition, from the process's start | 86 ms | 228 ms | 952 ms |
| whole index, from the process's start (page cache not dropped) | 447 ms | 2.66 s | 14.1, 15.3 s |
| the slowest hover asked before that | 142 ms | 208 ms | 408, 538 ms |
| definition p50 / p95 | 0.96 / 1.7 ms | 1.1 / 1.4 ms | 1.6 / 14 ms |
| hover p50 / p95 | 1.8 / 6.1 ms | 2.4 / 28 ms | 2.2 / 140 ms |
| references p50 / p95 | 7.1 / 14 ms | 23 / 36 ms | 123 / 154 ms |
| `workspace/symbol` p50 / p95 | 28 / 35 ms | 91 / 107 ms | 317 / 378 ms |
| daemon RSS, the checkout alone | 41 MiB | 133 MiB | 583 MiB |
| daemon peak RSS then (`rss_base_peak`, one run) | not run | 131 MiB (138 MB) | 587 MiB (616 MB) |
| RSS per worktree, at 1 / 3 / 10 | 15 / 15 / 16 MiB | 90 / 88 / 90 MiB | 478 / 477 / 474 MiB |
| a worktree's first answer / whole index | 82 / 144 ms | 243 / 793 ms | 1.15 / 3.44 s |
| freshness, edited file, p50 / p95 | 1.8 / 3.0 ms | 2.4 / 2.9 ms | 3.5 / 4.7 ms |
| freshness, another file, p50 / p95 | 2.0 / 3.2 ms | 2.4 / 4.8 ms | 3.3 / 4.1 ms |

- **`workspace/symbol` was a rescan** (until LSP-10, below). A query that matches nothing takes 72 ms on
  medium, as long as a listing of the tree: the request binds a name that is never in the index, so it
  always asks for a new generation (LSP-10).
- **A worktree cost its own copy of the index in memory** here, at the same commit too: the store
  shares summaries on disk, not decoded. Since IDX-29 the views share them in memory (the next section).
- Three earlier medium runs, before the suite waited for the settle, timed definitions during it:
  p95 7.8 to 8.9 ms instead of 1.4 ms. They are not in the table.
- The large peak is from a second run (2026-12-22, other work on the machine, load 3.7 to 5.4); its RSS rows
  agree with the first's (587 MiB alone, 473, 477 and 477 MiB a worktree), its times are not used.
- References are asked at uses of seed-picked types, not of widely used methods: those are in `doc/eval/m1.md`,
  "References to widely used methods".
- The cold rows (`just bench-views SIZE cold`, three opens each, the same day): medium 2,171, 2,381
  and 2,165 ms; large 13,122, 11,847 and 11,668 ms, against 13 s. This VM's disk sits on its host's
  cache, so a dropped guest cache may not be a cold disk.
- The same on the bench runner (run 51006859317 on 7d6d363, Intel Xeon 6975P-C, 4 CPUs): medium 2,227,
  2,289 and 2,346 ms; **large 13,377, 13,446 and 13,742 ms, over 13 s, and that with most of the sources still in
  memory**: its settles read 0, 0 and 6.6 MiB from the disk (medium's 71 each). The job opened large 25 seconds
  after it began to fetch it, and the kernel drops only pages already written back. The bench now calls `sync` first.
- The same from a cold cache (run 51015828328 on 6ed187c, the same CPU; large's settles read 387 MiB each, medium's 70.7): medium 2,305,
  2,244 and 2,277 ms; **large 13,625, 13,896 and 13,937 ms, over 13 s**. The disk adds about 0.45 s; the rest is the
  CPU's, about 48 s of it in 12.8 s of wall time, 95 % of four CPUs ("The cold index of the large tier", IDX-33).
- Both runs were on one processor. The runs since, on five, are in that section, and medium is not within its budget on all of them.

### The rows on one machine (BENCH-08, `just bench-rows`)

`just bench-rows` measures the rows of plan §1.7 that a suite exists for, on macOS or Linux, and writes
`target/bench-rows/<time>/rows.md`: the machine, whether it was idle, its power, and each row against
its budget or "not measured" with the reason. It is no second harness: it runs the suites above and the
view service's bench, three sessions each, and `jfl-bench rows` reads their results.

**On the reference Mac**, idle, on mains power, Low Power Mode off, nothing else open:

```bash
bash scripts/bootstrap-tools.sh && PATH="$HOME/.local/bin:$PATH" just bench-rows purge
```

- **It needs** an Apple silicon Mac, `rustup`, the Xcode command line tools, Git 2.32 or later, the network, and about
  3 GB of free disk beside the tools: 1 GB of corpus, kept (about 200 MB to download), 0.7 GB of build output, and 1 GB that is given back.
  With `purge` it took 35 minutes on a busy 4-CPU Linux VM with the corpus there, about seven of them building; a Mac has not been timed.
- **`purge` is the opt-in for the two cold rows.** It empties the file cache of the whole machine, six times, with
  macOS's own `purge(8)`, which only root may run. **`sudo` asks for your password once, after the download and the builds,
  so stay until then;** refused or not answered, those rows are not measured and it does not ask again. Nothing is lost; every program reads its files from the disk again
  for a while. `just bench-rows` alone never uses `sudo`, and prints the two rows as not measured.
- **To publish: `rows.md` only.** It holds no user, host, path, disk or serial number (a test holds
  it to that). The `.json` and `.log` files beside it do hold paths.
- **Read the "Idle" line first.** Before each step and at the end the CPUs' idle share is taken over two seconds (`top`), up to five times until under 10 % of them and
  under half of one CPU are busy. If that never comes, the file says that its figures do not count, and before which step; on battery or
  in Low Power Mode likewise. What starts and ends during a step is not seen: look at the ranges.
- **A step that fails** is named at the top, and nothing it left is used. Its log is beside the file.
- **After Ctrl-C** up to ten worktrees (1 GB) stay in the corpus cache, and a scratch directory in `$TMPDIR`. The next
  `just bench-rows` or `just bench jfl-worktrees medium` removes both; `bash scripts/bench-corpus.sh clean-worktrees medium` removes the
  worktrees alone. Both go by this harness's own names, and leave those of a run that is still there.

**Memory, and why macOS has other names.** RSS counts every page of the process in memory, the mapped
files' too. Never compare two lines of this table with each other:

| Metric | Linux | macOS |
|:--|:--|:--|
| `rss`, once the view is whole | `VmRSS` | `ps -o rss`: the same quantity, less what the memory compressor took |
| peak RSS | `rss_peak`: `VmHWM`, read at that moment | `rss_peak_at_exit`: "maximum resident set size" of `/usr/bin/time -l`, over the daemon's whole life, so the store's write-back is in it: equal to the other or higher. macOS tells no peak of a running process without `unsafe` |
| peak physical footprint | does not exist | `footprint_peak_at_exit`: "peak memory footprint" of the same tool. What Activity Monitor calls memory: anonymous pages, compressed ones too, and no clean file page. It is shown beside the rows, never held to the RSS budget |

The allocator differs too (mimalloc is Linux's only), so the two systems' figures are two measurements, not one.

**The cold rows, and what is honest.** A fresh copy of the sources would not be cold: writing it puts it in the
cache, and an APFS clone shares its blocks with files already read. So the cache is emptied or the row is not measured. A
cold figure is also printed only with a sign that it was cold: on Linux the process read at least the sources' size from the
disk; on macOS, which tells no process's reads, `vm_stat`'s file-backed memory fell by at least that size when `purge` ran. That is a sign, no proof: it is the whole machine's,
so other files may have left in place of the sources. The row says so there.
`purge` leaves names and attributes that the system keeps apart from file contents, which Linux's drop does not: the
walk may be warmer there.

**What a verdict leaves out.** Requests that never found anything, a view not complete at the end or fewer than three opens measure
nothing. The median is held to the budget; "but not in every run" means that the range crosses it.
"In part" means that the suite asks for less than the row says: worktrees at the same commit, references at types picked by seed, whole
names instead of prefixes, no file of 1.6 MB. The first answer is from the process's start with the sources in memory. The index
runs on four threads whatever the machine has, so a Mac with more cores is not used whole.

**Not run on a Mac yet**: the parsers are tested on Linux against text written from the formats in Apple's published
sources, and the macOS code is type-checked only.

### Memory, part by part (IDX-29)

Measured 2026-12-22 on the 4 vCPU Xeon VM (Intel Xeon @ 2.30 GHz, 16 GB), **another lane building and
benchmarking beside it (load 4.6 to 7)**: the memory figures repeat, the times do not. Before is ef32a57.

**What one view holds.** From a one-off program over the view service and the query cache, **not in this
repository**, so the split below cannot be reproduced from it (the RSS can: `rss_base` of
`just bench jfl-worktrees`). One process per run and an empty store: the index settled and written back, then the
name tables made. *Data* is the bytes asked for; the other columns are the blocks mimalloc really holds for
them (`mi_usable_size`, and its count of blocks in use), before and after this card:

| MiB | medium: data | before | after | large: data | before | after |
|:--|--:|--:|--:|--:|--:|--:|
| summaries: reference sites (16 bytes each) | 19.2 | 27.7 | 21.1 | 126.1 | 181.6 | 138.2 |
| summaries: string text and its spans | 21.1 | 30.3 | 23.0 | 112.9 | 162.9 | 123.7 |
| summaries: declarations (80 bytes each) | 10.5 | 14.9 | 11.6 | 45.5 | 64.1 | 50.0 |
| summaries: imports, type lists, the structs | 3.1 | 3.8 | 3.3 | 14.9 | 19.3 | 15.8 |
| **summaries, total** | **53.9** | **76.8** | **58.9** | **299.5** | **427.9** | **327.8** |
| name tables (`Snapshot`) | 17.1 | 17.7 | 16.1 | 83 | 85.4 | 78.8 |
| the index (2.1, 7.8), the watch (2.0, 12.6), the store's index (1.7, 6.6), the shared map (after) | 5.8 | 7.5 | 7.7 | 27 | 32.3 | 32.4 |
| **blocks in use** | | **102.0** | **82.7** | | **545.6** | **439.0** |
| free blocks in pages that hold others | | 6.7 | 8.3 | | 15.4 | 22.3 |
| free pages not given back, and the allocator's records | | 10.3 | 9.7 | | 3.2 | 27.7 |
| the binary's mapped pages | | 6.4 | 6.3 | | 6.3 | 6.4 |
| **RSS, steady** | | **125** | **107** | | **571** | **495** |

- **Most of what looked like the allocator's cost was ours.** A summary's vectors grew by doubling and were
  then shrunk with `into_boxed_slice`; mimalloc's `realloc` returns the same block while the new size is at
  least half of the old, so a summary kept up to half of each block for as long as it lived: 128 MiB on
  large. `SummaryBuilder::finish` and `FileSummary::from_parts` now copy each part into a block of its
  size, which leaves 28 MiB of size-class rounding. A summary decoded from the store had the same slack (60 MiB
  on large, 388 before and 328 after). The name tables had a smaller one of the same kind: a list of one
  declaration with room for four, and grown parent lists (7 MiB).
- **The peak is the steady state.** `VmHWM` stays within 4 MiB of the RSS once the name tables are made; the
  settle's own peak is below it. Parse trees and source texts are reused, not added.
- **The allocator is not the next step.** glibc's `malloc`, which does shrink, held the same data in 441 MiB
  of RSS on large, 54 less than mimalloc now, and costs the cold index 90 to 240 ms on medium (IDX-19).
- **The large tier of plan §5.5 is not built in the view service**: every view holds whole summaries,
  reference sites included, whatever its size.

**What the exact copies cost a cold index:** nothing measurable. Medium's settle (empty store, warm page
cache, 44 shuffled rounds, load 3.6 to 5.4, the old build run twice as the control): wall 2,464 and
2,560 ms before, 2,447 after; CPU 6,920 and 7,130 ms before, 6,835 after (the paired difference is
27 ± 115 ms against one control and −164 ± 106 against the other). Callgrind over a small run: 8,636 million
instructions before, 8,633 after.

**What else changed:** a summary is held once per `SyntaxKey` while anything holds it (`SharedSummaries`, a
map of `Weak`). Two medium views at one commit held 18,588 summaries for 9,293 keys before and 9,293
after. The map itself costs 0.5 MiB on medium and 2 MiB on large.

| `just bench jfl-worktrees`, MiB | before | shared | shared, exact blocks |
|:--|--:|--:|--:|
| medium, `rss_per_worktree/10` (three runs each) | 90.1, 89.6, 89.7 | 23.1, 23.0, 22.5 | **21.4, 20.9, 21.3** |
| medium, `rss_per_worktree/1` | 89.0, 88.7, 89.2 | 26.0, 21.8, 34.5 | 30.5, 24.3, 25.8 |
| medium, `rss_base` | 132.6, 131.6, 130.2 | 129.6, 132.7, 127.1 | **112.8, 121.3, 118.6** |
| large, `rss_per_worktree/3` (one run; the suite's `counts` cut to 1 and 3) | 476 | 105 | **98** |
| large, `rss_base_peak` (one run) | 582 | 589 | **499** |

The last column is from a later series (load 3.4 to 4.3), alternated with the middle one's build, which gave
22.2, 22.8 and 23.0 MiB a worktree on medium, 134 to 136 for `rss_base`, and 115 and 584 on large.

A worktree 240 commits away (the corpus's `switch` pair, 270 files differ; the one-off program) cost
99 MiB before and 31 shared; 3 % of its summaries are its own. What an extra worktree still costs is its name
tables, its index and its watch.

**Speed**, alternated, medians, before and after the sharing:

| | before | after |
|:--|--:|--:|
| medium, a worktree's first answer / whole index (three runs of ten) | 276 / 1,210 ms | 247 / 1,046 ms |
| medium, freshness p50 / p95, edited file (six runs of 100 edits) | 3.0 / 5.2 ms | 2.6 / 5.2 ms |
| medium, freshness p50 / p95, another file | 2.7 / 4.3 ms | 2.6 / 3.9 ms |
| medium, `jfl-lsp`, references p50 / p95 (three runs) | 23 / 50 ms | 22 / 47 ms |
| medium, `jfl-lsp`, hover p50 / p95 | 2.7 / 33 ms | 2.5 / 32 ms |
| medium, `jfl-lsp`, first definition / whole index | 254 ms / 6.5 s | 219 ms / 4.9 s |

**Freshness on large**, p50 / p95, in the edited file and from another file:

| | edited file | another file |
|:--|--:|--:|
| before (one run, 30 edits, load 5.5) | 6.4 / 11.5 ms | 6.8 / 12.0 ms |
| shared (its pair, load 5.4) | 7.0 / 14.4 ms | 10.0 / 17.6 ms |
| shared (the review's run, 300 edits, load 3) | 5.6 / 8.0 ms | 5.1 / 8.2 ms |
| shared (later pair, 30 edits, load 3.4) | 2.9 / 3.7 ms | 3.5 / 4.3 ms |
| shared, exact blocks (its pair) | 3.1 / 3.8 ms | 3.6 / 4.0 ms |

The one pair that compares before with shared went the wrong way. It is one run each under load, the later
runs are faster than either, and nothing in the change does work per edit that grows with the view, so it
is probably noise; that is not shown. Every figure is within the 100 ms budget.

The whole-index times are the loaded machine's (4.6 to 7.0 s before, 4.6 to 6.2 s after; on large 28 to
54 s in either arm, which says nothing). So the cold index was compared by instructions too: callgrind
over a whole small run counted 1.0 million in `SharedSummaries::share` out of 9.0 billion (0.01 %).

#### Worktrees and name tables (IDX-37)

What a further worktree costs, before IDX-37 (01a2ac1) and after (2026-12-31, release builds, one run each, this VM; the process
holds the view service, a watch and the name tables of every view, no daemon). The worktrees are linked ones of
the pinned corpus, some at the pin, some with commits or edits of their own.

| | Medium before | after | Large before | after |
|:--|--:|--:|--:|--:|
| One view, RSS | 107 MiB | 99 MiB | 472 MiB | 443 MiB |
| Each further view, mean (range) | 22 MiB (12 to 30) | 9 MiB (6 to 13) | 90 MiB (84 to 97) | 33 MiB (22 to 50) |
| All views, RSS (7 and 6) | 241 MiB | 151 MiB | 924 MiB | 606 MiB |
| The highest RSS on the way | 254 MiB | 168 MiB | 961 MiB | 636 MiB |
| 30 views, by that mean | 0.7 GiB | 0.4 GiB | 3.0 GiB | 1.4 GiB |

Name tables were 80 MiB of each further large view, and are 2 to 3 now, by allocated blocks. What is left of a further view is its index, its paths
and its watch.

**Instructions** (small, `jfl-instructions`' program under callgrind, before and after, in millions): `name_tables` 35.4 and 27.8, `symbols` 889.7 and
893.8, `definition` 285.6 and 286.0, `hover` 254.1 and 254.5, `references` 745.4 and 745.6, `open` 8,353 and 8,345, `index` and `walk` the same.
Two ways that were dropped: names in order instead of hashed, `name_tables` 42.5; a scan of all names that pairs each with its declarations before
the name is looked at, `symbols` 995.9.

**After an edit** (medium, `bench-queries`, six runs of 20 edits of each, in turn): the first definition of the new generation takes 1.2 to 1.7 ms at p50 and
2.4 to 3.1 at p95, against 1.3 to 1.6 and 2.5 to 3.8 before: no difference that these runs show.

The parts of large's 34,976 distinct summaries, by allocated block: text 98.5 MiB, spans 29.5, imports 9.5,
declarations 51.8, their lists 2.5, reference sites 142.7, the summaries themselves 5.3. They are held once for all six views.

### `workspace/symbol` without a rescan (LSP-10, `just bench jfl-lsp`)

Measured 2026-12-22 on the same VM, release builds of LSP-06's commit and of this change, three runs
each, before and after in turn from the second pair on. **Another lane was working beside them** (load
average 1.8 to 9.4), so "before" is slower than LSP-06's quiet figures above; each run's p50 / p95:

| | before | after |
|:--|:--|:--|
| medium | 79 / 94, 138 / 214, 117 / 153 ms | 4.2 / 5.5, 4.2 / 6.1, 4.2 / 8.0 ms |
| large | 474 / 1127, 446 / 676, 508 / 700 ms | 16.8 / 25.4, 15.3 / 23.9, 16.5 / 25.3 ms |

An unchanged view publishes no generation, so its name tables (`QueryCache`) are kept as well as its
listing. Definition, hover and references moved within the runs' noise in both directions. On IDX-29's
commit (load 2.1 to 2.6, one run): medium 4.5 / 6.0 ms, large 17.3 / 23.3 ms.

**Against main before it** (7b1d0c5), 12 interleaved pairs on medium and 2 on large, 2026-12-22, load
1.6 to 5.9 with another lane benchmarking; medians, then the pairs' median difference and its range:

| | before | after | difference |
|:--|--:|--:|:--|
| medium, `workspace/symbol` p50 / p95 | 114 / 131 ms | 5.0 / 7.2 ms | |
| large, `workspace/symbol` p50 / p95 | 403 / 457 ms | 20 / 29 ms | |
| medium, definition p50 | 0.78 ms | 0.68 ms | -0.04 ms, -0.34 to 0.17 |
| medium, hover p50 | 1.98 ms | 1.80 ms | -0.23 ms, -1.01 to -0.04 |
| medium, references p50 | 22.5 ms | 21.4 ms | -0.86 ms, -3.07 to -0.37 |
| large, first definition from an empty state (8 pairs, a script outside the repository, load 1 to 3) | 965 ms | 971 ms | |

**What a pin's stats cost.** The corpus has no nested root, no tracked file its listing leaves out and
no file with two names, so it shows none of this. A synthetic repository of 3,000 small files (a script
outside the repository, 100 requests each through `jfl lsp`, load 3.5 to 4), p50 in ms:

| | references: before | after | symbols: before | after |
|:--|--:|--:|--:|--:|
| plain | 0.9 | 0.9 | 25 | 0.9 |
| 100 nested roots | 0.9 | 0.7 | 23 | 0.6 |
| 2,000 nested roots | 0.7 | 2.5 | 57 | 2.3 |
| 4,000 nested roots | 0.8 | 4.6 | 98 | 4.4 |
| 1,000 tracked files in a build's output | 0.7 | 2.3 | 31 | 2.3 |
| 4,000 | 0.9 | 5.8 | 60 | 5.8 |
| 10,000, past the cap: never complete, 4,096 stat'ed in turn, and symbols rescan (a later series, load 1 to 2) | 1.6 | 7.2 | 90 | 101 |
| 3,000 files with a second name | 0.9 | 4.1 | 26 | 3.7 |

About 1 µs a path, 256 to a job and four jobs at once: one job for each path took 28 µs in the review.

**The look above the root** (IDX-68, 2026-12-25, `just bench-queries small` with a loop over the request alone, 5 directories below `/`, two cores
of the shared 4-CPU sandbox under load). Each pin reads the `lombok.config` of every directory above the root. In a job of its own that took 11 to
15 µs, so it goes in the job of Git's stat set, where a request takes 3 to 5 µs more: 129 µs before and 133 µs after (first quartile of the medians of 180 runs of
1,000 requests, the builds in turn; the medians 143 and 146).

**On the first definition and the walk.** The first definition on medium was slower in 9 of 12 and 6 of 8
pairs, by 16 and 25 ms at the median, inside runs that spread over 100. The walk now also looks at each
directory's `.gitignore` and reads the mount table: 47.0 M instructions on small against main's 42.6 M
(`just bench jfl-instructions small`), until its paths were cut from the root by bytes instead of
components: 40.0 M. The other counts are within 0.05 %.

### Worktrees that come and go (IDX-30)

Measured 2026-12-22 on the same VM, release builds of fbb4d11 and of this change, **other work beside
them (load 4 to 8)**. A script outside the repository drove `jfl lsp` on medium: the checkout asked and
settled, then in each cycle a linked worktree made under `.claude/worktrees/` at a new name, asked,
settled, asked again and deleted with `rm -r`, and nothing asked until the next cycle. The daemon's
`VmRSS` in MiB, read at least 2.5 s after each deletion (its tick is 2 s) once it was quiet:

| after cycle | base | 1 | 2 | 3 | 5 | 10 | 20 | 30 | open watches at the end |
|:--|--:|--:|--:|--:|--:|--:|--:|--:|--:|
| before | 112 | 135 | 151 | 176 | 218 | 318 | | | 11 after 10 |
| after | 112 | 133 | 135 | 139 | 140 | 140 | 131 | 135 | 1 |

Before, each worktree ever asked about cost 20.7 MiB for good. After, the RSS stays between 131 and
142 over 30 cycles with no trend (the first ten average 137, the last ten 135). The first cycle's
23 MiB are not given back: every view, name table and summary of the worktree is freed (pinned by
tests), and the next one takes their blocks again, so it is mimalloc's to keep.

**What the look at the root costs.** The counts of `just bench jfl-instructions small` are within 0.03 % of
before on all eight. Three alternated runs each of two suites, before / after:

| | before | after |
|:--|:--|:--|
| `jfl-worktrees` medium, `rss_base_peak`, MiB | 113, 117, 114 | 114, 112, 112 |
| `rss_base` | 113, 117, 111 | 114, 112, 112 |
| `rss_per_worktree/10` | 23.5, 22.3, 22.6 | 22.6, 21.5, 22.1 |
| `jfl-lsp` medium, definition p50, ms | 0.77, 0.44, 0.78 | 0.45, 0.65, 0.71 |
| hover p50 | 1.8, 2.9, 1.9 | 1.1, 1.4, 1.6 |
| references p50 | 21, 30, 26 | 19, 21, 24 |
| `workspace/symbol` p50 | 4.7, 8.3, 5.8 | 4.3, 5.1, 6.1 |

The look runs beside the request's own resolve, on another thread, so no latency shows it.

The table and the runs above are of the tick as first built, which waited for its look. As landed it
sends the look and takes its answer on a later tick; measured again on that build (2026-12-22): 109 to
140 MiB after each of 20 cycles on medium, one watch held throughout, and the eight instruction counts
within 0.03 % of main's.

## The history and the gate (BENCH-04)

`.github/workflows/bench.yml` runs on every candidate, before `main` moves to it (FND-23), weekly and by hand, on one runner class,
**`github-hosted ubuntu-24.04 x64`** (GitHub's free hosted runner for public repositories; the class
is in every report and names the history's series). Its `bench-gate` job runs `just bench-gate`:

1. `jfl-instructions` on small and `jfl-worktrees` on medium (three sessions), each through
   `jfl-bench gate-run`: every metric marked `gates` against the median of the class's last five
   stored runs at the same corpus commit; on one more than 10 % worse, the suite once more; a
   regression is a metric more than 10 % worse in both runs (`tools/jfl-bench/src/gate.rs`). A metric
   the history tracks and the run lost is named beside the regressions.
2. `jfl-lsp` on small (five sessions), reported only.
3. What the history stores, unless a slowdown was planted.

**It blocks** (`mode` `block`, the default since LSP-06): a regression fails the run, and a failed run is
not stored. A suite that cannot be measured fails in either mode (its second run only in `block`). In
`block`, so does what cannot be compared: a new class or a moved corpus pin has no stored run, and a
renamed or removed metric is still in the last five. `mode` `report` turns each into a warning and stores
the run; what it is for is "When `bench-gate` is red", below.

### What gates

Measured 2026-12-22, the spread being `(max - min) / median` of the stored values:

- **the runner**: the first seven stored runs, on 96025e7 and 7d6d363, between which no product code
  changed (runs 50995254858, 50996614302, 50997687823, 50999348128, 51000636802, 51001725573 and
  51002950868; 4 CPUs, 16 GB). They met **four CPU models**: AMD EPYC 9V45 and 9V74 (one run each), Intel Xeon
  6975P-C (three) and Xeon Platinum 8573C (two);
- **the sandbox** (Intel Xeon @ 2.10 GHz, 4 vCPU, 16 GB, shared; load average about 3): six runs of `just
  bench-gate` over unchanged code; the instruction rows are of six later runs, two at a time, since
  the walk's thread is counted.

| Metric | Runner | Spread | Sandbox | Spread | Gates |
|:--|--:|--:|--:|--:|:--|
| `jfl-instructions/small/index` | 8.19 G | 0.00 % | 8.19 G | 0.00 % | yes |
| `…/walk` | 43 M | 0.11 % | 43 M | 0.03 % | yes |
| `…/open` | 8.36 G | 0.00 % | 8.36 G | 0.00 % | yes |
| `…/name_tables` | 34 M | 0.14 % | 34 M | 0.07 % | yes |
| `…/definition` | 3.65 G | 0.00 % | 3.65 G | 0.00 % | yes |
| `…/hover` | 3.56 G | 0.00 % | 3.56 G | 0.00 % | yes |
| `…/references` | 4.07 G | 0.00 % | 4.07 G | 0.00 % | yes |
| `…/symbols` | 1.24 G | 0.01 % | 1.24 G | 0.00 % | yes |
| `jfl-worktrees/medium/rss_base_peak` | 116 MiB | 3.0 % | 114 MiB | 4.2 % | yes |
| `…/rss_base` | 116 MiB | 3.0 % | 114 MiB | 2.9 % | yes |
| `…/rss_per_worktree/10` | 21.6 MiB | 2.7 % | 21.8 MiB | 2.3 % | yes |
| `…/rss_per_worktree/1`, `/3` | 27, 24 MiB | 19, 25 % | 29, 25 MiB | 10, 6 % | no |
| `…/first_answer`, `whole` | 175, 489 ms | 49, 66 % | 207, 721 ms | 6, 7 % | no |
| `…/freshness/*` | 1.8 to 2.1 ms | 39 to 48 % | 2.6 to 3.3 ms | 46 to 67 % | no |
| `jfl-lsp/small/*` (17 times) | 0.4 to 383 ms | 38 to 72 % | 0.8 to 513 ms | 12 to 42 % | no |

Taking every three of the runs as history and every ordered two of the rest as run and rerun, as
LSP-06 did for single shots (98 of 120 failed): **the gating metrics raise no alert, in 420
comparisons of the runner's and 120 of the sandbox's; the others, medians of sessions as they are, would
fail 210 of 420 and 66 of 120.** A median of sessions steadies a time against one slow session, not
against another CPU. So no wall time gates; `first_answer` and `whole`, the steadiest in the
sandbox, are no steadier than the rest on the runner.

**What that leaves unguarded.** The counts are of the operation's own thread and of the walk's (one, where
the product uses several), with no deadline. Not counted: the `git` child processes, the watcher's
thread (62 M over the whole program since IDX-60, 176 to 188 M before, beside `open`'s 8.36 G), what the kernel does in a system call, and everything outside those operations, the daemon,
the IPC and `jfl lsp` included. Nor is waiting: locks, idle threads, the cookie, the disk. A regression
there moves only the reported times: read their charts, and the budgets of plan §1.7 at each milestone.

`jfl-instructions` runs `crates/jfl-composition/benches/instructions.rs` under callgrind, which counts
inside one function, and in the walk's thread (`tools/jfl-bench/src/instructions.rs`). Another CPU model
gives the same counts, since valgrind presents its own CPU: measured on the runner's four, above. A
compiler bump moves the counts, as it moves the product. It takes about three minutes and needs the pinned valgrind 3.22.0
(`just bench-valgrind` on a runner).

**Each operation counts from zero** (BENCH-09, 2026-12-24). Until then `name_tables` could read 71 to 92 M in place of 34 for the same
program. The walk's thread was counted between the operations too, and the requests made before `name_tables` list the checkout again when
the watch tells of a change or has overflowed. Under callgrind another process that only read the checkout overflowed it, since every open was an
event until IDX-60. Eight `rg` at once, three times during `open`, `name_tables` by `jfl-bench`: 80.2 M before, 34.0 M after. The other seven
operations never moved, so the stored history stays comparable.

### Reading the history

The `gh-pages` branch holds `dev/bench/data.js` and a page of charts, `dev/bench/index.html`, written
by github-action-benchmark: one series named as the runner class, a chart per metric, a point per
commit; a point's tooltip has the statistic, the CPU model, the corpus commit and, for a metric that
gates, `gates`. Without GitHub Pages
(the owner's switch), check the branch out and open the page. Each run's log prints every metric, and
its `bench-gate` artifact holds the full reports for 90 days.

- **A step in a metric that gates** is the commit's. For the function behind it, run callgrind on both commits
  (`just _instructions` prints the program) and compare with `callgrind_annotate`.
- **A step in any other** counts once it stays for several commits; look at the CPU model first.
- **Creep:** the baseline moves: on consecutive runs its median is the value three runs back, so about 3 %
  a commit passes for ever, and 9 % does when three stored runs lie between the steps. So each run is also
  held to the best five-run median of the last fifty stored runs, and a metric more than 10 % worse than
  that is a `bench-gate (creep)` warning, in either mode; it fails nothing. An accepted regression warns
  too, until the better runs are fifty runs old. Creep slower than 10 % in fifty runs shows only in the
  chart. It is to fail against values recorded at each ⛳ (decided 2026-12-22, LSP-06's card; BENCH-07 builds it).

### When `bench-gate` is red

A candidate that is red does not land. For a commit that landed with `land.sh --local`, red on `main` is fixed at once,
like red CI: the failed run is not stored, so the baseline does not move and **every later candidate fails too**. One of
these ends it:

1. **Fix or revert** (the default, and what to do while waiting for an answer to 2). The next candidate is
   compared with the old baseline and passes.
2. **Accept a slower product: the owner decides**, whatever made it slower, a toolchain or dependency
   bump included. Write on the task's card the metric, its old and new value, the reason and the owner's date. Land it
   with `--local`, since no candidate can pass, then dispatch on `main` with `mode` `report` **three times**, one after another: the new level is then the
   median of the last five stored runs
   (`tools/jfl-bench/src/cli.rs::should_take_an_accepted_regression_as_the_baseline_when_it_was_stored_three_times`).
3. **Start a baseline again: the orchestrator decides**, when what is measured changed and not the product.
   The commit that changes it says so, and brings no product change, which the new baseline would hide.
   It lands with `--local` too, and then the same dispatch, as many times as it takes:

   | Changed | The gate says | Dispatches in `report` |
   |:--|:--|--:|
   | a corpus pin, or the runner class | no stored run to compare with | 1 |
   | the counted program or valgrind, so that a count is of other work | more than 10 % worse | 3 |
   | a gating metric renamed or removed | no value for it, which the history tracks | 5 |

4. **Nothing was measured** (a fetch, an install or the job itself died): re-run once, as any CI job.

`report` stores whatever it measures, a second regression included, so in 2 and 3 read each run's
warnings: they may name only what was accepted. A run with the default inputs then has to be green. Use
`report` on `main` for nothing else.

**Rights.** The job that builds and runs code has a read-only token. The job that stores
(`contents: write`) checks nothing out, runs nothing of this repository and gives one JSON file to one action
pinned by SHA; it makes the branch on its first run. It runs for `main` only, and no pull request
starts the workflow. On a push to `main` it is all that runs: it takes the report of the green run that measured the same
commit as a candidate, found by commit id, and fails when there is none. A candidate stores nothing.

**Time.** The gate's job took 5.5 to 7 minutes on the runner, once 17, and 7 and 9 with a rerun of the
instructions; it stops at 60 minutes.

### When `precision` is red

Three jobs of `bench.yml` run on every candidate, side by side, and each fails by itself: `precision` ("Precision against javac", `just precision small`), `precision-lombok`
("Precision with Lombok", `just precision lombok`) and `precision-complete` ("Complete lists on medium", `just bench-complete medium-without-aspectj`). Each figure is held to its pin in
`tools/jfl-bench/precision/`: `small.json`, `lombok.json` and `medium-without-aspectj.json`. A dispatch with `job` `precision` starts all three. They have no history and no second run: the same code gives the same figures. **Red means that the
answers got less useful, or that one is wrong**, and is fixed at once, like red CI. The failing lines name the figures.

1. **`wrong_proofs` or `false_complete` above 0**: an `exact` that javac binds elsewhere, or a `complete` list without a use that is there. The
   log lists each. It is a defect of the product (ADR 0014) or of the oracle; read the place, then fix or revert. Never raise these pins.
2. **Any other figure worse than its pin by more than the allowance**: fix or revert. **Only the owner accepts a less useful product**, a
   gain elsewhere included: write on the task's card the figure, its old and new value, the reason and the owner's date, and move the pin in that commit.
   **One fall needs no new decision** (the owner, 2026-12-24): `references_complete` or `definitions_complete`, where it prevents a wrong `complete` and **all**
   of this holds:
   - the commit has a test that fails without the rule and shows a `complete=true` that an independent compiler contradicts;
   - the whole fall comes from the rule that prevents the wrong answer: a commit that also lowers the figure in another way is not of this kind;
   - no other figure is worse than its pin by more than its allowance;
   - the card has the old and the new value and how many of the withdrawn answers were in fact right. If most were, a card that narrows the rule exists and is
     scheduled;
   - a reviewer other than the implementer has confirmed the counterexample;
   - the falls of this kind since the last ⛳ add up to at most **3.0 points** for each of the two figures. Beyond that the owner decides.

   Each is listed below, and the orchestrator shows the table at the checkpoint. **The sum is net only of the same rule:** a gain is set against it when
   it comes from narrowing a rule whose fall is listed **since the same ⛳**, by at most that fall, and is listed as a gain. Any other improvement moves the pin and
   not the sum, so it hides no fall. The sum starts again only at a ⛳ where the owner has seen the table.

   | Date | Card | Figure | Old | New | Sum since the last ⛳ |
   |:--|:--|:--|--:|--:|--:|
   | 2026-12-24 | IDX-53, before there was a pin | `references_complete` | 86.86 | 86.09 | 0.77 |
   | 2026-12-24 | IDX-55 | `references_complete` | 86.09 | 84.17 | 2.69 |
   | 2026-12-24 | IDX-54, a gain: it narrows IDX-55's rule | `references_complete` | 84.17 | 85.33 | 1.53 |
   | 2026-12-24 | PREC-04, a gain of another kind: it moves the pin and not the sum | `references_complete` | 85.33 | 86.35 | 1.53 |
   | 2026-12-25 | IDX-52 | `references_complete` | 86.35 | 85.64 | 2.24 |

   **This pin is measured on small alone,** and a rule that one file of another language can trip may cost a whole larger codebase: IDX-55 took 0.8 points net on small and every method on medium without its AspectJ files. So a card
   with a new rule for `complete`, **or for what is proved or known of a class, on which `complete` rests**, gives `just bench-complete` on the three tiers and runs `just bench-complete medium-without-aspectj` before it lands: `just precision` shows none of it. **Medium without its AspectJ files has pins of its own** (IDX-62): `precision-complete` runs `just bench-complete medium-without-aspectj`, which holds how many of 400 references answers for
   methods and for fields are `complete` to `tools/jfl-bench/precision/medium-without-aspectj.json`. They are red under the same rules, `missed` above 0 as `false_complete` is.
   **What `missed` holds:** that an answer said to be `complete` lists every file in which `rg` finds the target's name. It says nothing of a use that writes no name, as a coercion's (`x as Runnable`): a rule that frees too much of those shows in no figure
   here, and only its tests hold it. `just bench-complete medium-without-aspectj plant` must be red by it.

3. **`asked`, a figure of `uses_…` or `names_taken_away` changed**: what is measured changed (the corpus pin, the JDK, the oracle, the sample). The orchestrator moves
   all the pins in a commit that says so and brings no product change.
4. **On `lombok`, what javac judges by half or not at all.** These figures move with a rule about Lombok, so they are not of the measurement alone:
   `exact_judged_with_lombok_only`, `exact_at_unbound_uses` (on `small` too, where the number alone is held and no list of them), `generated_constructors_proved`, `generated_constructors_in_references` and `exact_not_known`. The last counts the proofs of the first two kinds whose hash is not in
   `tools/jfl-bench/precision/lombok.known`. **The author reads them before the pins move**, in the source, by the rules of the language and as if Lombok did not run:
   - each new proof that only the reading with Lombok judges: the log lists all;
   - 30 of those at uses that javac cannot bind, which the log draws, or all where they are fewer;
   - each use of a constructor that Lombok added that a definition or a list of references proves: both are listed.

   One that is wrong stops the change, like a `wrong_proofs` above 0. Otherwise the same commit moves the pins, takes the new `lombok.known` (the log says where it is) and says on the card how many were read and by what they are right. The reviewer reads
   ten of them again. Without a change of the product these pins do not move, and the file is never written to silence the figure.
5. **`likely_not_judged` or `likely_not_judged_in_static_imports` worse than its pin**: this is about the judge. It rises when more likely answers are given at uses that javac cannot bind, and also when more of the others are proved. The line of the log says how many
   there are. If their number did not grow, the pin moves in the same commit with both numbers in its message, and no decision is needed. If it did, read 30 of the new ones as under 4.
6. **Nothing was measured** (a fetch, an install or the job itself died; "lombok-fetch: the download failed"): re-run once, as any CI job. Lombok's JAR comes from the job's cache, and is downloaded only when there is none.

**Better than a pin by more than the allowance** passes with a warning that holds the line to write: move the pin in the same commit, else the next
drop back to it goes unseen. The allowance (0.3 points; 0.1 where the figure itself is small) is for a trade within a change, not for noise.
Run the recipe before landing a change to the resolver, the envelope or the translation: it takes about two minutes, and needs a JDK 21.

**Time.** The job's first run on `main` (af2602c, 2026-12-24) was green and took 3 min 17 s on the runner, its builds included.

### Dispatches

*Actions → Benchmarks → Run workflow*, one at a time, each after the last has ended:

| What | Branch and inputs | Expect |
|:--|:--|:--|
| Unchanged code (A/A) | `main`, defaults | green, no warning, and stored: so were all six runs after the first (2026-12-22, above) |
| Move the baseline | `main`, `mode` `report` | only as "When `bench-gate` is red" says; a new series warns that it has no baseline |
| A slowdown that reproduces | `main`, `plant` `always` | red: `definition` +19.5 % in both runs, nothing stored (run 51004009201) |
| A slow run that does not | `main`, `plant` `once` | green after the second run, nothing stored (run 51005562018) |
| The cold index (LSP-06) | `main`, `job` `cold-index` | the "view open, empty store, page cache dropped" lines of each size; the settle's "MiB read" says whether the cache was cold |
| The usefulness against javac (PREC-02) | any branch, `job` `precision` | three jobs green, "no figure worse than its pin by more than its allowance" |
| jdtls on medium (BENCH-03) | `main`, `job` `jdtls` | the `jdtls-medium` artifact |

`plant` makes the counted program ask `definition` for six rounds in place of five; no other run passes it.

`jfl-bench gate --base OLD.json[,OLD.json...] NEW.json [RERUN.json]` is the same comparison between report
files, by hand.

## Adding a suite

1. A `suites/<name>.toml` with `name`, `description`, `kind` and the knobs of its kind
   (`suite.rs` documents them; a built-in is listed in `suite::BUILTIN`).
2. A new `kind` is a variant of `suite::Kind` and a function in `runner.rs` returning metrics.
   Name them `<suite>/<size>/...`, say which way each improves (`Better`), and leave out, with a
   `notes` line, what the platform cannot measure.
3. A test that needs no corpus, no `hyperfine` and no `rg`: `just check` must not depend on them.
