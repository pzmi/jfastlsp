# The command surface (fnd §9, ADR 0035): `quick`, `check`, `check-only <stage>...`, one recipe
# per gate stage, and the tools around them; CI jobs call the same recipes (fnd §7.2). Since XT-01
# the gate's composition (the stage catalog, its order, each stage's command and the preflight) is
# tools/xtask, and the gate recipes are one-line delegations to it through scripts/xtask.sh, which
# builds xtask from outside the tree so the tree's cargo configuration cannot steer that build.
# `bash scripts/xtask.sh list --json` is the catalog. A recipe that has not landed does not exist:
# just exits non-zero naming it.
set shell := ["bash", "-euo", "pipefail", "-c"]

# xtask, built from this checkout and run with the caller's environment (scripts/xtask.sh).
xtask := quote(justfile_directory() / "scripts/xtask.sh")

# The pinned tools (cargo-nextest, cargo-deny, gitleaks, ...) by their install directories
# (`mise bin-paths`), so a stage runs the real binary and never a mise shim, which would apply a
# mise `[env]` after the preflight has looked (fnd §3.6, FND-08); then mise's shims, for a shell
# without mise's tools installed (`doctor` says what is missing). CI's mise-action installs the
# same tools. mise runs code from a trusted configuration as it loads it, so the tree's tool
# configuration passes xtask's `tool-config` (no mise) first; a refusal fails every recipe before
# mise has run (FND-09, XT-01).
mise_bins := shell('cd "$1" && bash scripts/xtask.sh tool-config "$1" && { mise bin-paths 2>/dev/null || true; } | paste -s -d : -', justfile_directory())
mise_shims := env("MISE_DATA_DIR", env("XDG_DATA_HOME", env("HOME") / ".local/share") / "mise") / "shims"
export PATH := if mise_bins == "" { mise_shims + ":" + env("PATH") } else { mise_bins + ":" + mise_shims + ":" + env("PATH") }

# The cargo of the recipes outside the gate (bench), with the compiler flags set here,
# not taken from the environment or a cargo config file: RUSTFLAGS and an empty RUSTC_WRAPPER beat
# `build.rustflags` and `build.rustc-wrapper` in any `.cargo/config.toml` (fnd §3.6). The gate's
# stages set the same in xtask (tools/xtask/src/catalog.rs, CARGO_ENV).
cargo := "env RUSTFLAGS='-D warnings' RUSTDOCFLAGS= RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER= cargo"

# The inner loop: fmt-check, architecture, clippy, unit tests and the scripts' self-tests. Not the
# gate.
quick:
    bash {{xtask}} quick

# The full blocking gate: every stage, in order; the first failure stops it with its exit code.
check:
    bash {{xtask}} check

# Run the named stages, in the order given (what each CI job runs). The names reach xtask as
# arguments, never as interpolated text, and are checked before use.
[positional-arguments]
check-only +stages:
    bash {{xtask}} check-only "$@"

# Refuse an environment that steers the build (fnd §3.6): xtask's preflight, which every xtask
# gate command runs first (tools/xtask/src/preflight.rs).
_preflight:
    bash {{xtask}} preflight

# One recipe per stage of the catalog, each the stage alone through xtask.
fmt-check:
    bash {{xtask}} check-only fmt-check

architecture:
    bash {{xtask}} check-only architecture

clippy:
    bash {{xtask}} check-only clippy

# Rewrite every crate's clippy.toml from the root list and architecture.toml's grants.
clippy-lists:
    bash scripts/clippy-lists.sh

# Builds the pure crates for a target without std, then checks every crate for a Mac with clippy. The second
# **checks and does not build**: scripts/mac-cc.sh stands in for the C compiler, and no test runs.
nostd:
    bash {{xtask}} check-only nostd

unit-tests:
    bash {{xtask}} check-only unit-tests

# The tests that can differ by platform, natively on each target of ADR 0006: what the
# `linux-arm` and `macos` jobs of ci.yml run (fnd §7.2 rule 4), the checker's own tests and
# `jfl lsp`'s transcripts included (LSP-02). Not a stage of `check`: on Linux x86-64 the `tests` job runs the same stages, so each
# stage of `check` stays in one job.
platform-tests: architecture unit-tests integration-tests doctests lsp-conformance

integration-tests:
    bash {{xtask}} check-only integration-tests

doctests:
    bash {{xtask}} check-only doctests

script-tests:
    bash {{xtask}} check-only script-tests

# The LSP conformance level (ver §2, LSP-01, LSP-02): the transcripts of fixtures/lsp/ against the
# built `jfl lsp` over stdio.
lsp-conformance:
    bash {{xtask}} check-only lsp-conformance

# Every Quint model of formal/models.toml typechecks, and an unregistered formal/**/*.qnt fails;
# then every model's Quint tests, on the TypeScript backend (FORMAL-01, ver §6).
formal-typecheck:
    bash {{xtask}} check-only formal-typecheck

formal-test:
    bash {{xtask}} check-only formal-test

# Every committed regression trace of formal/traces/regression regenerates byte for byte at its
# seed outside its `#meta`; then seeded traces of every model (at the gate's fixed seed) and the
# committed ones are replayed through the conformance drivers against the real code, with each
# driver's negative control (FORMAL-02, ver §6.2).
formal-freshness:
    bash {{xtask}} check-only formal-freshness

conformance-replay:
    bash {{xtask}} check-only conformance-replay

# A conformance-replay run of its own: one model (or `all`), a seed (a new one unless given, printed), a budget of
# traces and steps (`just conformance smoke 0x2a 10 25`); not a stage of `check`. properties.yml runs it every night at a new seed.
[positional-arguments]
conformance *args:
    bash {{xtask}} conformance "$@"

# Apalache's bounded verification of each registered model's `allInvariants` (or the one named),
# then a Quint simulation; not a stage of `check` (a JVM per model): `formal.yml` runs it weekly
# and by hand, one job per model and part (FORMAL-01, ver §6.3; IDX-09e). `just formal-verify
# smoke`, or one half: `just formal-verify views apalache`, `just formal-verify views simulation`.
# The JDK and Apalache come from `bash scripts/bootstrap-tools.sh --formal-verify`.
[positional-arguments]
formal-verify *model:
    bash {{xtask}} formal-verify "$@"

# Which conditions on the lines of a range of commits no test needs: each is made true, then false, in a
# checkout of its own, and the tests are run (tools/xtask/src/force.rs). For who reviews a product commit;
# not a stage of `check`, and survivors do not fail it. `just force-conditions HEAD`, or of one file
# or directory: `just force-conditions main..HEAD crates/jfl-domain/src`. It asks
# the tests of the crate, ends within about 15 minutes, and names the command that goes on and the one that
# asks the tests of the other crates of what is left (FND-06). One build at a time, of CARGO_BUILD_JOBS jobs (as many as the
# CPUs unless set), then as many tests at a time as the run may use CPUs, two of them with a daemon or a JVM: `taskset -c 0,1 just
# force-conditions …` halves both on four CPUs. Each process may take 8 GiB of addresses, which bounds a loop, not the sum.
[positional-arguments]
force-conditions range *asked:
    bash {{xtask}} force-conditions "$@"

# The tests that mount a filesystem inside a watched view (IDX-22), Linux only: linted, then run
# in a new user and mount namespace, where the test is root (CAP_SYS_ADMIN) and its mounts are its
# own and die with it; so it needs root or a user namespace, nothing more. Outside `check`, as
# `platform-tests` is: ci.yml's `mounts` job runs it (doc/required-checks.md). Never skipped:
# where no namespace can be made, `unshare` fails and so does the recipe.
mount-tests: _preflight
    {{cargo}} clippy --locked -p jfl-composition --features mount-tests --test mounts -- -D warnings
    unshare --user --map-root-user --mount -- {{cargo}} nextest run --locked -p jfl-composition --features mount-tests --test mounts --no-fail-fast

# Our init script under both pinned versions of Gradle (PROJ-01, ADR 0048), Linux only: the fixture builds of
# fixtures/gradle, offline, one at a time, against their goldens. Outside `check`, which reads the goldens
# without a JVM: ci.yml's `gradle` job runs it (doc/required-checks.md). The JDK is the pinned one, never the
# machine's. `write` takes what the run made as the goldens, to be read as a diff. CI gives each version a runner
# of its own (`just gradle-tests check 9.9.1`). `just gradle-tests`.
gradle-tests mode="check" versions="8.14.3 9.9.1": _preflight
    #!/usr/bin/env bash
    set -euo pipefail
    mode={{quote(mode)}}
    versions={{quote(versions)}}
    case "$mode" in check|write) ;; *) echo "gradle-tests: mode must be check or write" >&2; exit 2 ;; esac
    tools="${CARGO_TARGET_DIR:-target}/tmp/jfl-gradle"
    rm -rf "$tools"
    mkdir -p "$tools"
    trap 'rm -rf "$tools"' EXIT
    jdk="$(mise where java)"
    ln -s "$jdk" "$tools/jdk"
    for version in $versions; do
      zip="$(bash scripts/gradle-fetch.sh "$version")"
      unzip -q "$zip" -d "$tools"
    done
    {{cargo}} clippy --locked -p jfl-adapter-gradle --features gradle-tests --test gradle -- -D warnings
    failed=0
    # Not nextest, whose profiles end a test after two minutes: two builds and a copy of the JDK may take longer.
    {{cargo}} test --locked -p jfl-adapter-gradle --features gradle-tests --test gradle -- --test-threads=1 || failed=$?
    if [ "$mode" = write ]; then cp "$tools"/made/* fixtures/gradle/golden/; fi
    exit "$failed"

# The change fuzzer's long run (IDX-32, ver §7.4): `seeds` seeds from `from`, each `bursts` bursts of
# changes asked about at once, `quiet` or with another thread at work meanwhile (`churn`). Prints each
# seed as it ends; a failing one with the disk and the fewest changes found that still fail. Not a
# stage of `check`, which runs fixed seeds. `just fuzz-changes`, `just fuzz-changes 1 50 150 churn`,
# or what a failure printed.
fuzz-changes from="1" seeds="50" bursts="150" mode="quiet": _preflight
    {{cargo}} clippy --locked -p jfl-composition --features long-fuzz --test change_fuzzer -- -D warnings
    JFL_FUZZ_FROM={{quote(from)}} JFL_FUZZ_SEEDS={{quote(seeds)}} JFL_FUZZ_BURSTS={{quote(bursts)}} JFL_FUZZ_MODE={{quote(mode)}} {{cargo}} test --locked -p jfl-composition --features long-fuzz --test change_fuzzer -- --nocapture --exact daemon_or_jvm::should_answer_as_the_disk_has_it_or_say_incomplete_when_a_recipe_names_the_seeds

# Seeded sessions of `jfl lsp` whose open documents a shell changes (ver §7.5): `seeds` seeds from
# `from`, each `steps` steps with a question after each. Not a stage of `check`, which runs fixed
# seeds. `just fuzz-documents`, or what a failure printed.
fuzz-documents from="1" seeds="50" steps="200": _preflight
    {{cargo}} clippy --locked -p jfl-composition --features long-fuzz --test open_documents -- -D warnings
    JFL_FUZZ_FROM={{quote(from)}} JFL_FUZZ_SEEDS={{quote(seeds)}} JFL_FUZZ_STEPS={{quote(steps)}} {{cargo}} test --locked -p jfl-composition --features long-fuzz --test open_documents -- --nocapture --exact daemon_or_jvm::should_answer_from_the_last_written_text_when_a_recipe_names_the_seeds

docs:
    bash {{xtask}} check-only docs

alias adr-index := docs

# Every commit of a range carries a Signed-off-by matching its author (FND-03, fnd §7.4; what
# ci.yml and scripts/land.sh run).
dco range="origin/main..HEAD":
    bash scripts/dco-check.sh {{quote(range)}}

# The DCO check over the commits a GitHub event brought (ci.yml's `dco` job): push before..head,
# pull_request base..head, anything else head~1..head (scripts/dco-check.sh --event).
dco-event event before base head:
    bash scripts/dco-check.sh --event {{quote(event)}} {{quote(before)}} {{quote(base)}} {{quote(head)}}

deny:
    bash {{xtask}} check-only deny

# A shallow clone fails the secrets stage: fetch the history in full.
secrets:
    bash {{xtask}} check-only secrets

workflows:
    bash {{xtask}} check-only workflows

# pinact's comment check: each `# vX.Y.Z` names the SHA it sits on. Needs the GitHub API (set
# GITHUB_TOKEN in CI), so it is outside `check`; ci.yml's security job runs it (FND-05).
workflows-verify:
    bash scripts/workflows-check.sh verify

# The cargo stages as CI runs them (fnd §7.2): the default target directory inside the checkout
# (so `cargo metadata` from a test's scratch directory finds this workspace) and ci.yml's
# workflow `env:` (CARGO_TERM_COLOR=always, NEXTEST_PROFILE=ci), which child processes inherit. A laptop or sandbox gate keeps its target outside the
# repository and no profile, so a test that depends on either passes here and fails in CI only;
# run this before landing a change to tests that start cargo, nextest or a scratch workspace. It
# builds a second copy into ./target. Not a stage of `check` (it doubles the build).
ci-parity:
    env -u CARGO_TARGET_DIR CARGO_TERM_COLOR=always NEXTEST_PROFILE=ci {{quote(just_executable())}} --justfile {{quote(justfile())}} --working-directory {{quote(justfile_directory())}} check-only architecture unit-tests integration-tests doctests

# zizmor's online audits (impostor commits, known-vulnerable actions, ref confusion) over the
# workflows, the local actions and dependabot.yml. Needs the GitHub API (GH_TOKEN), so it is
# outside `check`; security.yml runs it weekly (fnd §7.1).
workflows-online:
    bash scripts/workflows-check.sh online

# Fetch the pinned benchmark corpus of doc/bench-corpus.md into its cache (BENCH-01).
bench-corpus size="small" cache="":
    bash scripts/bench-corpus.sh fetch {{quote(size)}} {{ if cache != "" { "--cache " + quote(cache) } else { "" } }}

# The benchmark suites over the pinned corpus (BENCH-02, BENCH-03, ADR 0031): JSON results with the
# machine's facts in `out`. Reports, never gates: `check` and `land.sh` do not run it (fnd §9).
# `just bench rg-floor small`, `just bench e1 medium`, `just bench incremental lombok`,
# `just bench kmp-lsp medium`, `just bench jdtls fixture`, `just bench jfl-lsp medium`,
# `just bench jfl-memory large`, `just bench jfl-instructions small`, `just bench path/to/suite.toml small`. Fetches what the suite needs first: the corpus (and its
# commit pairs for `incremental`), the pinned kmp-lsp build or the pinned jdtls, or builds `jfl`
# (release) for `jfl-lsp`, `jfl-memory` and `jfl-worktrees`, or the program `jfl-instructions` counts (needs the
# pinned valgrind: `bench-valgrind`); `fixture` is the synthetic project in tools/jfl-bench.
bench suite="rg-floor" corpus="small" out="target/bench": _preflight (_require "hyperfine") (_require "rg")
    #!/usr/bin/env bash
    set -euo pipefail
    suite={{quote(suite)}}
    corpus={{quote(corpus)}}
    if [ "$corpus" != fixture ]; then
      bash scripts/bench-corpus.sh fetch "$corpus"
      if [ "$suite" = incremental ]; then bash scripts/bench-corpus.sh fetch-pairs "$corpus"; fi
    fi
    packages=(-p jfl-bench)
    extra=()
    case "$suite" in
      kmp-lsp) bash scripts/kmp-lsp-fetch.sh ;;
      jdtls) bash scripts/jdtls-fetch.sh ;;
      jfl-lsp|jfl-worktrees|jfl-memory)
        {{cargo}} build --locked --release --bin jfl
        extra=(--jfl "${CARGO_TARGET_DIR:-target}/release/jfl") ;;
      jfl-instructions)
        extra=(--instructions "$({{quote(just_executable())}} --justfile {{quote(justfile())}} _instructions)") ;;
    esac
    {{cargo}} build --locked --profile bench-tool "${packages[@]}"
    # The real binaries first on PATH: a mise shim in front of rg or hyperfine adds its own launcher's
    # start-up time and memory to every timed run.
    PATH="$(dirname "$(mise which hyperfine)"):$(dirname "$(mise which rg)"):$PATH" \
      "${CARGO_TARGET_DIR:-target}/bench-tool/jfl-bench" run "$suite" "$corpus" --out {{quote(out)}} \
      ${extra[@]+"${extra[@]}"}

# Build the program the `jfl-instructions` suite counts, and print its path.
_instructions:
    @{{cargo}} bench --locked -p jfl-composition --bench instructions --no-run --message-format=json \
      | sed -n 's/.*"name":"instructions".*"executable":"\([^"]*\)".*/\1/p'

# The pinned valgrind (Ubuntu 24.04's; `VALGRIND` in tools/jfl-bench/src/instructions.rs) on a CI
# runner, with sudo. mise has no valgrind and the project ships no binaries, so apt's exact version
# is the pin: once the archive replaces it, the install fails and the pin moves in a commit.
bench-valgrind:
    sudo apt-get update
    sudo apt-get install --yes --no-install-recommends valgrind=1:3.22.0-0ubuntu3

# The regression gate (ADR 0031, fnd §9), `bench.yml` only: never a stage of `check`, never in
# `land.sh`. Runs the gating suites, holds each metric marked `gates` to the median of runner class
# `class`'s last stored runs, measures again on a metric more than 10 % worse, and only then says
# it regressed: a warning in mode `report`, a failure in mode `block`. Then the wall-time suite,
# reported only, and what the history stores, in `out`/store. `history` is a data.js to compare with
# (default: origin's gh-pages branch, none while it has none). `plant` slows one operation by 20 %
# in the first run (`once`) or in both (`always`), to see the gate pass or fail; such a run stores nothing.
bench-gate class mode="report" plant="none" history="" out="target/bench-gate": _preflight
    #!/usr/bin/env bash
    set -euo pipefail
    class={{quote(class)}} mode={{quote(mode)}} plant={{quote(plant)}} history={{quote(history)}} out={{quote(out)}}
    bash scripts/bench-corpus.sh fetch small
    bash scripts/bench-corpus.sh fetch medium
    mkdir -p "$out"
    if [ -z "$history" ] && [ -n "$(git ls-remote --heads origin gh-pages)" ]; then
      # `--depth` makes the whole clone shallow, with every worktree of it, and what reads the history then
      # refuses it (`secrets`). So only a clone that is shallow already, as CI's is, fetches so.
      shallow="$(git rev-parse --is-shallow-repository)"
      depth=()
      if [ "$shallow" = true ]; then depth=(--depth 1); fi
      git fetch --quiet ${depth[@]+"${depth[@]}"} origin gh-pages
      if git cat-file -e FETCH_HEAD:dev/bench/data.js; then
        history="$out/data.js"
        git show FETCH_HEAD:dev/bench/data.js >"$history"
      fi
    fi
    {{cargo}} build --locked --release --bin jfl
    {{cargo}} build --locked --profile bench-tool -p jfl-bench
    counted="$({{quote(just_executable())}} --justfile {{quote(justfile())}} _instructions)"
    target="${CARGO_TARGET_DIR:-target}"
    bench="$target/bench-tool/jfl-bench"
    run=(--runner-class "$class" --out "$out" --jfl "$target/release/jfl" --instructions "$counted")
    gate=(--mode "$mode" ${history:+--history "$history"})
    failed=0
    "$bench" gate-run jfl-instructions small "${run[@]}" "${gate[@]}" --plant "$plant" || failed=1
    "$bench" gate-run jfl-worktrees medium "${run[@]}" "${gate[@]}" --sessions 3 || failed=1
    "$bench" run jfl-lsp small "${run[@]}" --sessions 5
    if [ "$plant" = none ]; then
      "$bench" history --out "$out/store" \
        "$out/jfl-instructions-small.json" "$out/jfl-worktrees-medium.json" "$out/jfl-lsp-small.json"
    fi
    exit "$failed"

# The stock jdtls arm on a corpus checkout, whose Gradle build it imports and so runs: only a
# `bench.yml` dispatch (a runner with a read-only token and no secret) or the owner, never the sandbox
# (BENCH-03). It runs on the pinned JDK (jdtls needs 21), never the machine's `JAVA_HOME`.
# `just bench-jdtls medium`.
bench-jdtls corpus="medium" out="target/bench": _preflight
    #!/usr/bin/env bash
    set -euo pipefail
    bash scripts/bench-corpus.sh fetch {{quote(corpus)}}
    bash scripts/jdtls-fetch.sh
    JAVA_HOME="$(mise where java)"
    export JAVA_HOME
    {{cargo}} run --locked --profile bench-tool -p jfl-bench -- run jdtls {{quote(corpus)}} --trusted-build --out {{quote(out)}}

# jfl-domain's in-process position benchmark (IDX-01, divan): synthetic text, then every tracked
# `.java` file of the pinned corpus, streamed on stdin with a NUL after each (jfl-domain holds no
# filesystem grant), after checking that every char boundary of every file round-trips and agrees
# with line-index. Reports, never gates. `just bench-domain small`.
bench-domain corpus="small": _preflight
    #!/usr/bin/env bash
    set -euo pipefail
    bash scripts/bench-corpus.sh fetch {{quote(corpus)}}
    root="$(bash scripts/bench-corpus.sh path {{quote(corpus)}})"
    git -C "$root" ls-files -z -- '*.java' \
      | while IFS= read -r -d '' file; do cat -- "$root/$file"; printf '\0'; done \
      | {{cargo}} bench --locked -p jfl-domain --bench positions

# jfl-process's spawn overhead against std's Command on the same child (IDX-04): median and p95
# per arm, printed; with a corpus size, also the git adapter's two reconcile calls in that
# corpus's checkout. `just bench-process`, `just bench-process small`. Reports, never gates.
bench-process corpus="": _preflight
    #!/usr/bin/env bash
    set -euo pipefail
    repo=()
    if [ -n {{quote(corpus)}} ]; then
      bash scripts/bench-corpus.sh fetch {{quote(corpus)}}
      repo=("$(bash scripts/bench-corpus.sh path {{quote(corpus)}})")
    fi
    # ${repo[@]+...}: an empty array under `set -u` is an error in bash 3.2 (macOS).
    {{cargo}} bench --locked -p jfl-process --bench spawn -- ${repo[@]+"${repo[@]}"}

# jfl-domain's in-process envelope, completeness and summary benchmark (IDX-02, divan): synthetic,
# deterministic inputs sized from the corpus (doc/bench/README.md); prints a typical summary's bytes
# first. Reports, never gates. `just bench-domain-envelope`.
bench-domain-envelope: _preflight
    {{cargo}} bench --locked -p jfl-domain --bench envelope

# jfl-protocol's in-process benchmark (IDX-03, divan): a `jfl/references` response of 1,000 and
# 10,000 locations encoded from the domain envelope, its frame decoded from 64 KiB reads and its
# body decoded; synthetic, deterministic inputs (doc/bench/README.md); prints each response's
# bytes first. Reports, never gates. `just bench-protocol`.
bench-protocol: _preflight
    {{cargo}} bench --locked -p jfl-protocol --bench protocol

# jfl-adapter-lsp's in-process benchmark (LSP-01, divan): one request's round trip through a session
# over in-memory pipes (framing, dispatch and the writer, on the main loop and on the pool), and a
# 1,000- and 10,000-location `jfl/references` answer turned into the LSP result, on the typed path and
# through a `serde_json::Value`; synthetic, deterministic inputs (doc/bench/README.md). Reports, never
# gates. `just bench-lsp`.
bench-lsp: _preflight
    {{cargo}} bench --locked -p jfl-adapter-lsp --bench lsp

# jfl-adapter-fs's walk in process (IDX-06, divan): `list` with paths and with a stat per file on 1
# and 4 walker threads, warm, and a watch's start, on the pinned corpus's checkout (its path and
# `git ls-files` on stdin, so the benchmark first checks that the listing is Git's file set). With
# `cold`, also cold runs, which drop the whole machine's page cache before each sample (Linux,
# root): off by default, since they disturb everything else running. Reports, never gates.
# `just bench-fs small`, `just bench-fs medium cold`.
bench-fs corpus="small" cold="warm": _preflight
    #!/usr/bin/env bash
    set -euo pipefail
    case {{quote(cold)}} in cold|warm) ;; *) echo "bench-fs: cold must be cold or warm" >&2; exit 2;; esac
    bash scripts/bench-corpus.sh fetch {{quote(corpus)}}
    root="$(bash scripts/bench-corpus.sh path {{quote(corpus)}})"
    { printf '%s\n%s\n' {{quote(cold)}} "$root"; git -C "$root" ls-files -z -- '*.java'; } \
      | {{cargo}} bench --locked -p jfl-adapter-fs --bench walk

# What a watch and a stat say of a file that a program still holds open, and the time to stat every file that Git lists in
# `checkout`, by 1, 4 and 8 threads: what a Mac's FSEvents leaves open. Writes in a scratch directory of its own
# alone, and prints counts and times, no path and no name. Under two minutes. `just bench-open-files ~/src/some-checkout`.
bench-open-files checkout:
    #!/usr/bin/env bash
    set -euo pipefail
    root="$(git -C {{quote(checkout)}} rev-parse --show-toplevel)"
    { printf '%s\n' "$root"; git -C "$root" ls-files -z -co --exclude-standard; } \
      | {{cargo}} bench --quiet --locked -p jfl-composition --bench open_files

# jfl-adapter-git's cost per call in process (IDX-05, divan): `resolve` cold and cached, the stat
# set alone, and each `git` command of the reconcile path (`rev-parse`, `diff --name-only` between
# two pinned trees 100 files apart, `status -z`, `ls-files -z`) on the pinned corpus's checkout
# (its path and `git ls-files` on stdin, so the benchmark first checks the adapter's tracked files
# against Git's). The corpus is only read: the second tree is made in a shared clone under cargo's
# scratch directory. Reports, never gates. `just bench-git small`, `just bench-git medium`.
bench-git corpus="small": _preflight
    #!/usr/bin/env bash
    set -euo pipefail
    bash scripts/bench-corpus.sh fetch {{quote(corpus)}}
    root="$(bash scripts/bench-corpus.sh path {{quote(corpus)}})"
    { printf '%s\n' "$root"; git -C "$root" ls-files -z -- '*.java'; } \
      | {{cargo}} bench --locked -p jfl-adapter-git --bench probe

# The syntax index in process (IDX-07): every tracked `.java` file of the pinned corpus read into
# memory, then indexed by jfl-adapter-java on 1 and 4 threads (files/s, MB/s, per-file p50, p95 and
# max, wall time, summary bytes per file). In jfl-composition, which holds the clock and spawn
# grants the adapter does not. Reports, never gates. `just bench-syntax medium`.
bench-syntax corpus="small": _preflight
    #!/usr/bin/env bash
    set -euo pipefail
    bash scripts/bench-corpus.sh fetch {{quote(corpus)}}
    root="$(bash scripts/bench-corpus.sh path {{quote(corpus)}})"
    { printf '%s\n' "$root"; git -C "$root" ls-files -z -- '*.java'; } \
      | {{cargo}} bench --locked -p jfl-composition --bench syntax

# Syntax diagnostics through the coordinator in process (LSP-04): every tracked `.java` file of the
# pinned corpus opened, then broken by an edit timed from the coordinator's didChange to the
# publication it decides (the syntax pass between); p50, p95, max, the coordinator's own share and
# the largest file. No transport: the publication path is not built yet. Reports, never gates.
# `just bench-diagnostics medium`.
bench-diagnostics corpus="small": _preflight
    #!/usr/bin/env bash
    set -euo pipefail
    bash scripts/bench-corpus.sh fetch {{quote(corpus)}}
    root="$(bash scripts/bench-corpus.sh path {{quote(corpus)}})"
    { printf '%s\n' "$root"; git -C "$root" ls-files -z -- '*.java'; } \
      | {{cargo}} bench --locked -p jfl-composition --bench diagnostics

# The summary store in process (IDX-08): every tracked `.java` file of the pinned corpus summarised
# by jfl-adapter-java, then jfl-adapter-store measured in a scratch directory: encoded bytes per
# file, a full write on 1 and 4 threads, the open and the warm load of the whole view (whole
# summaries, and declarations plus the name postings), the postings' size and lookup time, a
# refs-shaped read, and both tiers' memory projected to elasticsearch. With `cold`, also cold
# loads, which drop the whole machine's page cache before each (Linux, root): off by default, since
# they disturb everything else running. Reports, never gates. `just bench-store medium [cold]`.
bench-store corpus="small" cold="warm": _preflight
    #!/usr/bin/env bash
    set -euo pipefail
    case {{quote(cold)}} in cold|warm) ;; *) echo "bench-store: cold must be cold or warm" >&2; exit 2;; esac
    bash scripts/bench-corpus.sh fetch {{quote(corpus)}}
    root="$(bash scripts/bench-corpus.sh path {{quote(corpus)}})"
    { printf '%s\n%s\n' {{quote(cold)}} "$root"; git -C "$root" ls-files -z -- '*.java'; } \
      | {{cargo}} bench --locked -p jfl-composition --bench store

# The view registry in process (IDX-09): every tracked `.java` file of the pinned corpus `lstat`ed,
# then jfl-application's registry over those stats: the open of a view, one request's freshness path
# (its file's `lstat`, start, cookie back, pin with the re-stat and completeness, finish) at p50 and
# p95, one changed file reconciled and published, and a full rescan; then the view service over the
# real adapters (each stage of an open alone; the view opened with an empty store and with a filled
# one, first answer and whole view; the cookie's round trip through inotify; a rescan with the
# listing). With `cold`, only the view service: three opens with an empty store, each after a
# page-cache drop (Linux, root or passwordless sudo; macOS, `sudo -v` first; it disturbs everything
# else on the machine), after the CPU's name and count. Reports, never gates.
# `just bench-views medium`, `just bench-views medium cold`.
bench-views corpus="small" cold="warm": _preflight
    #!/usr/bin/env bash
    set -euo pipefail
    case {{quote(cold)}} in cold|warm) ;; *) echo "bench-views: cold must be cold or warm" >&2; exit 2;; esac
    bash scripts/bench-corpus.sh fetch {{quote(corpus)}}
    root="$(bash scripts/bench-corpus.sh path {{quote(corpus)}})"
    if [ {{quote(cold)}} = warm ]; then
      { printf '%s\n' "$root"; git -C "$root" ls-files -z -- '*.java'; } \
        | {{cargo}} bench --locked -p jfl-composition --bench views
    else
      if [ -r /proc/cpuinfo ]; then grep -m 1 'model name' /proc/cpuinfo; else sysctl -n machdep.cpu.brand_string; fi
      getconf _NPROCESSORS_ONLN
    fi
    { printf '%s\n' "$root"; git -C "$root" ls-files -z -- '*.java'; } \
      | {{cargo}} bench --locked -p jfl-composition --bench view_service -- {{quote(cold)}}

# Plan §1.7's rows on this machine, macOS or Linux (BENCH-08; doc/bench/README.md, "The rows on one
# machine"): the suites that have a row, the machine's idleness before each, and `rows.md`, each row
# against its budget or "not measured: why". That file names nobody and no path; the raw results
# beside it may. `just bench-rows` changes nothing outside the corpus cache, target/ and its scratch
# directories in $TMPDIR, removed at the end. `just bench-rows purge` measures the cold rows too: it
# empties the whole machine's file cache through sudo, six times. sudo asks once, after the builds.
# Reports, never gates.
bench-rows cold="no" out="target/bench-rows": _preflight
    bash scripts/bench-rows.sh {{quote(cold)}} {{quote(out)}} {{cargo}}

# The queries in process (IDX-10): the view service over the real adapters opens and settles the
# pinned corpus's view, then definition and hover at reference sites picked by a fixed seed (the
# query alone, and the request plus the query) and workspace symbols by prefix, exact name, hump
# initials and one letter; p50 and p95, and what the definitions answered. Reports, never gates.
# `just bench-queries medium`.
bench-queries corpus="small": _preflight
    #!/usr/bin/env bash
    set -euo pipefail
    bash scripts/bench-corpus.sh fetch {{quote(corpus)}}
    root="$(bash scripts/bench-corpus.sh path {{quote(corpus)}})"
    { printf '%s\n' "$root"; git -C "$root" ls-files -z -- '*.java'; } \
      | {{cargo}} bench --locked -p jfl-composition --bench queries

# How many answers are `complete`, by kind of question and with the reasons of the rest, and whether
# ripgrep contradicts a complete one (IDX-34, crates/jfl-composition/benches/completeness.rs): every token
# of every tracked file of another JVM language and of every Gradle build script, as `rg` finds them, against
# the references answers. The extensions are written here again on purpose: the check takes nothing from
# the registry it checks. `plant` takes every answer for complete and its places there for not found, so the check must report misses. Reports,
# never gates, but for one: `medium-without-aspectj` is a copy of medium with no AspectJ at all, neither its files, which withhold
# every answer, nor its compiler, which may change the classes of a project that turns it on (PREC-22). Its references of
# methods and fields are held to the pins of tools/jfl-bench/precision/ (IDX-62; bench.yml's `precision-complete`). `just bench-complete small`, `just bench-complete medium`, `just bench-complete small plant`.
bench-complete corpus="small" plant="none": _preflight (_require "rg")
    #!/usr/bin/env bash
    set -euo pipefail
    case {{quote(plant)}} in none) extra=() ;; plant) extra=(--plant) ;; *) echo "bench-complete: plant must be none or plant" >&2; exit 2 ;; esac
    corpus={{quote(corpus)}}
    size="${corpus%-without-aspectj}"
    case "$corpus" in medium-without-aspectj | "$size") ;; *) echo "bench-complete: only medium has a copy without AspectJ" >&2; exit 2 ;; esac
    bash scripts/bench-corpus.sh fetch "$size"
    root="$(bash scripts/bench-corpus.sh path "$size")"
    scratch="$(mktemp -d)"
    trap 'rm -rf "$scratch"' EXIT
    tokens="$scratch/tokens"
    if [ "$corpus" != "$size" ]; then
      git clone --quiet --shared "$root" "$scratch/tree"
      root="$scratch/tree"
      git -C "$root" rm --quiet -- ':(icase)*.aj'
      git -C "$root" ls-files -z -- '*.gradle' '*.gradle.kts' \
        | (cd "$root" && xargs -0 -r sed -i -E '/io\.freefair\.aspectj/d; s/compile(Test)?Aspectj/compile\1Java/')
      extra+=(--out "$scratch/figures.json")
    fi
    others=()
    for extension in kt kts groovy gvy gy gsh gradle scala sc clj cljc xtend jsp jspf jspx tag tagx aj bsh gsp jte kte; do
      others+=(":(icase)*.$extension")
    done
    (cd "$root" && git ls-files -z -- "${others[@]}" \
      | xargs -0 -r rg --no-config --text --no-heading --with-filename --no-line-number --null \
          --only-matching --regexp '[0-9A-Za-z_]+' --) >"$tokens"
    { printf '%s\n' "$root"; git -C "$root" ls-files -z -- '*.java'; } \
      | {{cargo}} bench --locked -p jfl-composition --bench queries -- --complete "$tokens" ${extra[@]+"${extra[@]}"}
    if [ "$corpus" != "$size" ]; then
      {{cargo}} run --locked --quiet -p jfl-bench -- precision --pins tools/jfl-bench/precision/medium-without-aspectj.json "$scratch/figures.json"
    fi

# How useful the answers are, held against javac (PREC-02, crates/jfl-composition/benches/precision.rs):
# definitions proved, answered and wrong, references proved, another class's places among a list's first 50, and the
# share of `complete`, with every wrong proof and every false `complete` listed. javac 21 attributes the corpus's sources
# as they are (tools/javac-bindings/CorpusBindings.java): nothing of it is built, and no library is fetched, so names
# that need one are left out and counted, and so are the likely answers there, which count neither right nor wrong. No deadline can pass: a busy machine gives the same figures. `lombok` runs
# Lombok's processor in javac, so that what it adds is known (scripts/lombok-fetch.sh; the JAR is a tool of this recipe alone).
# `small` and `lombok` are held to tools/jfl-bench/precision/<corpus>.json (bench.yml's jobs `precision` and `precision-lombok`; doc/bench/README.md,
# "When `precision` is red"); the others report. `plant` spoils one answer of each kind that must never be, and fails.
# `just precision medium`, `just precision small plant`.
precision corpus="small" plant="none": _preflight
    #!/usr/bin/env bash
    set -euo pipefail
    corpus={{quote(corpus)}}
    case {{quote(plant)}} in none) extra=() ;; plant) extra=(--plant) ;; *) echo "precision: plant must be none or plant" >&2; exit 2 ;; esac
    # What javac reads: production and test sources that compile together, without the build's own and the
    # samples, which declare one type many times.
    case "$corpus" in
      small) heap=3g; sources=(':(glob)**/src/*/java/**/*.java' ':(exclude)documentation') ;;
      medium) heap=4g; sources=(':(glob)**/src/*/java/**/*.java') ;;
      large) heap=8g; sources=(':(glob)server/src/*/java/**/*.java' ':(glob)libs/**/src/*/java/**/*.java' ':(glob)test/framework/src/*/java/**/*.java') ;;
      # The modules that share one kind of code, without the largest, the generated clients and the tests of the whole.
      lombok) heap=4g; sources=(':(glob)fineract-*/src/*/java/**/*.java' ':(exclude)fineract-provider' ':(exclude)fineract-working-capital*' ':(exclude)fineract-e2e*' ':(exclude)fineract-client*' ':(exclude)fineract-avro*' ':(exclude)fineract-querydsl*') ;;
      *) echo "precision: small, medium, large or lombok" >&2; exit 2 ;;
    esac
    bash scripts/bench-corpus.sh fetch "$corpus"
    root="$(bash scripts/bench-corpus.sh path "$corpus")"
    # The pinned JDK, never the machine's: the figures are of its javac.
    jdk="$(mise where java)"
    exports=()
    for package in api code tree util; do
      exports+=(--add-exports "jdk.compiler/com.sun.tools.javac.$package=ALL-UNNAMED")
    done
    scratch="$(mktemp -d)"
    trap 'rm -rf "$scratch"' EXIT
    processor=()
    if [ "$corpus" = lombok ]; then
      jar="$(bash scripts/lombok-fetch.sh)"
      mkdir "$scratch/classes"
      processor=("$jar" "$scratch/classes")
      # First what the reading without Lombok says of each kind of difference: the corpus may have none of one.
      cases=tools/javac-bindings/lombok
      printf 'p/Cases.java\0' \
        | "$jdk/bin/java" "${exports[@]}" tools/javac-bindings/CorpusBindings.java \
            "$cases" "$scratch/cases.tsv" "${processor[@]}"
      grep -E '^(use|without|alone|generated|moved)' "$scratch/cases.tsv" | LC_ALL=C sort | diff "$cases/expected.tsv" - \
        || { echo "precision: the oracle's rows for $cases are not expected.tsv's" >&2; exit 1; }
      extra+=(--known "$PWD/tools/jfl-bench/precision/lombok.known")
    fi
    if [ "$corpus" = small ]; then
      # First that the count of what javac cannot judge sees a missing library: none is left with it, and some without.
      cases=tools/javac-bindings/library
      mkdir "$scratch/library"
      "$jdk/bin/javac" -d "$scratch/library" "$cases/lib/Task.java"
      cp -R "$cases/view" "$scratch/view"
      git init --quiet "$scratch/view"
      files=(app/src/main/java/p/Checks.java app/src/main/java/p/Uses.java)
      for libraries in "$scratch/library" ""; do
        printf '%s\0' "${files[@]}" \
          | "$jdk/bin/java" "${exports[@]}" tools/javac-bindings/CorpusBindings.java \
              "$scratch/view" "$scratch/cases.tsv" "$libraries"
        { printf '%s\n' "$scratch/view"; printf '%s\0' "${files[@]}"; } \
          | {{cargo}} bench --locked -p jfl-composition --bench queries -- \
              --precision "$scratch/cases.tsv" --out "$scratch/cases.json" >"$scratch/cases.log" \
          || { cat "$scratch/cases.log" >&2; exit 1; }
        if [ -n "$libraries" ]; then want=0.0; else want=100.0; fi
        grep -qF "\"likely_not_judged\": $want," "$scratch/cases.json" \
          || { echo "precision: likely_not_judged of $cases is not $want with the libraries '$libraries'" >&2; exit 1; }
      done
      # And that each static import's name, and each call that javac only guesses, is bound as the cases say.
      cases=tools/javac-bindings/imports
      printf '%s\0' p/Above.java p/Named.java p/Overloads.java p/Unknown.java q/Uses.java p/Below.java p/Own.java \
        | "$jdk/bin/java" "${exports[@]}" tools/javac-bindings/CorpusBindings.java "$cases" "$scratch/cases.tsv"
      grep -E '^(use|outside|unbound|imports)' "$scratch/cases.tsv" | LC_ALL=C sort | diff "$cases/expected.tsv" - \
        || { echo "precision: the oracle's rows for $cases are not expected.tsv's" >&2; exit 1; }
    fi
    git -C "$root" ls-files -z -- "${sources[@]}" ':(exclude,glob)**/module-info.java' \
      | "$jdk/bin/java" "-Xmx$heap" "${exports[@]}" tools/javac-bindings/CorpusBindings.java \
          "$root" "$scratch/bindings.tsv" ${processor[@]+"${processor[@]}"}
    { printf '%s\n' "$root"; git -C "$root" ls-files -z -- '*.java'; } \
      | {{cargo}} bench --locked -p jfl-composition --bench queries -- \
          --precision "$scratch/bindings.tsv" --out "$scratch/figures.json" ${extra[@]+"${extra[@]}"}
    if [ "$corpus" = small ]; then
      # And what a syntax error leaves (PROJ-12): files are broken in a clone, whose figures join the others.
      git -c advice.detachedHead=false clone --quiet "$root" "$scratch/broken"
      touch "$scratch/broken/.git/jfl-may-break"
      { printf '%s\n' "$scratch/broken"; git -C "$scratch/broken" ls-files -z -- '*.java'; } \
        | {{cargo}} bench --locked -p jfl-composition --bench queries -- \
            --broken "$scratch/bindings.tsv" --out "$scratch/figures.json" ${extra[@]+"${extra[@]}"}
    fi
    cat "$scratch/figures.json"
    if [ -e "$scratch/figures.known" ]; then
      kept="${CARGO_TARGET_DIR:-target}/precision-lombok.known"
      cp "$scratch/figures.known" "$kept"
      echo "precision: the hashes of this run's proofs, for a commit that moves the pins: $kept"
    fi
    case "$corpus" in
      small|lombok) {{cargo}} run --locked --quiet -p jfl-bench -- precision --pins "tools/jfl-bench/precision/$corpus.json" "$scratch/figures.json" ;;
    esac

# javac's binding of every name of the queries' differential projects (IDX-10, ver §7): compiles
# fixtures/java/projects/shop, and the generated corpus and the proofs' cases of
# crates/jfl-composition/tests/fixtures/javac with the pinned JDK (tools/javac-bindings/JavacBindings.java, attribution only)
# and writes (`write`) or compares (`check`) tests/fixtures/javac/<project>.tsv, which
# jfl-composition's tests/definitions/main.rs reads without a JDK. Not a stage of `check`: the JDK is
# installed with `bash scripts/bootstrap-tools.sh --formal-verify`; the java-fixtures stage
# (EVAL-07) runs `just javac-bindings check`. `just javac-bindings write` after a fixture changes.
javac-bindings mode="check": _preflight
    #!/usr/bin/env bash
    set -euo pipefail
    case {{quote(mode)}} in write|check) ;; *) echo "javac-bindings: mode must be write or check" >&2; exit 2;; esac
    out=crates/jfl-composition/tests/fixtures/javac
    java tools/javac-bindings/JavacBindings.java {{quote(mode)}} "$out/shop.tsv" fixtures/java/projects/shop
    for project in generated proofs; do
      java tools/javac-bindings/JavacBindings.java {{quote(mode)}} "$out/$project.tsv" "$out/$project"
    done

# Every property test once for each of `seeds` seeds, new ones, or `from` and those after it (FND-25, ver §3): the gate
# asks them at one fixed seed. It says each seed and the command that repeats it, and ends at the first with a failure. A
# case that is found becomes a named test in the commit that mends it. properties.yml runs it every night; not a stage of `check`.
# `just properties 20`, or what a failure printed: `just properties 1 <seed>`.
[positional-arguments]
properties *seeds:
    bash {{xtask}} properties "$@"

# The property tests of one crate, over many more cases than the gate's (REL-03, ver §8), at a new seed each time; a
# test that sets its number of cases itself keeps it. A case that fails is written to the crate's `proptest-regressions/`, which
# is committed with the fix, and every later run begins with it. `just fuzz-properties jfl-adapter-gradle`, `just
# fuzz-properties jfl-protocol 200000`.
fuzz-properties crate cases="20000": _preflight
    PROPTEST_CASES={{quote(cases)}} {{cargo}} test --locked -p {{quote(crate)}} --tests

# What the reader of class files says, against the JDK (REL-03, ver §8): the golden Java corpus and
# tests/fixtures/classes/Shapes.java of jfl-adapter-classfile, compiled with the pinned JDK, and what its
# reflection says of each class (tools/javac-bindings/ClassMembers.java). `check` compares the two; `fuzz` changes
# `seeds` class files from `from` and asks the JDK of each that it still loads; `fuzz-jars` does so with small
# archives, and asks what javac's and the JVM's readers find in each. Not a stage of `check`, whose jobs have no
# JDK: .github/workflows/jdk-names.yml runs all three every week. `just class-files`, `just class-files fuzz 100000 50000`.
class-files mode="check" from="1" seeds="20000": _preflight
    #!/usr/bin/env bash
    set -euo pipefail
    case {{quote(mode)}} in check|fuzz|fuzz-jars) ;; *) echo "class-files: mode must be check, fuzz or fuzz-jars" >&2; exit 2;; esac
    work="$(mktemp -d)"
    trap 'rm -rf "$work"' EXIT
    # Where the tests of the run look: cargo's own directory for what tests write.
    asked="$(realpath -m "${CARGO_TARGET_DIR:-target}")/tmp/class-files"
    rm -rf "$asked"
    mkdir -p "$asked"
    jdk="$(mise where java)/bin"
    printf '%s %s\n' {{quote(from)}} {{quote(seeds)}} > "$asked/seeds"
    "$jdk/javac" -d "$work/tool" tools/javac-bindings/ClassMembers.java tools/javac-bindings/JarClasses.java
    # Two files of the corpus need Java 25 (fixtures/java/README.md).
    find fixtures/java/projects/shop fixtures/java/syntax fixtures/java/grammar \
      crates/jfl-adapter-classfile/tests/fixtures/classes -name '*.java' \
      ! -name ImportModule.java ! -name FlexibleConstructorBodies.java | LC_ALL=C sort > "$work/sources"
    "$jdk/javac" -g -parameters -encoding UTF-8 -proc:none -nowarn -d "$work/classes" "@$work/sources"
    (cd "$work/classes" && find . -name '*.class' | sed 's|^\./||' | LC_ALL=C sort > "$work/entries"
      "$jdk/jar" --create --no-compress --no-manifest --date=2026-01-01T00:00:00Z --file "$asked/classes.jar" "@$work/entries")
    # Exactly one test has run: a name that no test has would pass with none.
    run() {
      {{cargo}} test --locked -p jfl-adapter-classfile --features long-fuzz --test compiled -- --nocapture --exact "fuzz::$1" | tee "$work/run"
      grep -q '^test result: ok\. 1 passed' "$work/run"
    }
    case {{quote(mode)}} in
      check)
        "$jdk/java" -cp "$work/tool" ClassMembers "$asked/classes.jar" "$asked/said.tsv"
        run should_say_what_the_jdk_says_when_javac_wrote_the_class_file ;;
      fuzz)
        run should_write_the_changed_class_files_when_a_recipe_names_the_seeds
        "$jdk/java" -Xmx1g -cp "$work/tool" ClassMembers "$asked/classes.jar" "$asked/cases" "$asked/said.tsv"
        run should_say_what_the_jdk_says_when_it_loads_a_changed_class_file ;;
      fuzz-jars)
        run should_write_the_changed_archives_when_a_recipe_names_the_seeds
        "$jdk/java" -Xmx1g -cp "$work/tool" JarClasses "$asked/cases" "$asked/said.tsv"
        run should_find_the_classes_that_the_jdk_finds_when_an_archive_is_changed ;;
    esac

# The table of the JDK's names, crates/jfl-lang-java/jdk/names.tsv (PROJ-04, plan §5.8), against a JDK: the tool's hand
# cases, then all that the JDK knows of the releases. `pinned`, mise's JDK 21, can say so of 8 to 21; `table`, the JDK 27
# that scripts/jdk-names-fetch.sh pins, compares the whole table byte for byte, and `just jdk-names write table` makes it.
# Not a stage of `check`, whose jobs have no JDK: .github/workflows/jdk-names.yml runs both.
jdk-names mode="check" jdk="pinned": _preflight
    #!/usr/bin/env bash
    set -euo pipefail
    case {{quote(mode)}} in write|check) ;; *) echo "jdk-names: mode must be write or check" >&2; exit 2;; esac
    case {{quote(jdk)}} in
      pinned) home="$(mise where java)" ;;
      table) home="$(bash scripts/jdk-names-fetch.sh)" ;;
      *) echo "jdk-names: the JDK must be pinned or table" >&2; exit 2 ;;
    esac
    "$home/bin/java" tools/jdk-names/JdkNames.java test
    "$home/bin/java" tools/jdk-names/JdkNames.java {{quote(mode)}} tools/jdk-names/rules.txt crates/jfl-lang-java/jdk/names.tsv

# What is proved of a name, against javac (PREC-03, ver §7): random programs of jfl-composition's
# tests/definitions/proof_generator.rs, attributed by the pinned JDK
# (tools/javac-bindings/ProofSites.java), each name asked for its definition. `fuzz` asks `seeds`
# programs from `from`; `write` records the gate's seeds in tests/fixtures/javac/programs.tsv, `check`
# compares with it. Not a stage of `check`, which reads the recording. `just proof-programs`,
# `just proof-programs fuzz 50000 9000`.
proof-programs mode="fuzz" from="10000" seeds="3000": _preflight
    #!/usr/bin/env bash
    set -euo pipefail
    case {{quote(mode)}} in fuzz|write|check) ;; *) echo "proof-programs: mode must be fuzz, write or check" >&2; exit 2;; esac
    recording=crates/jfl-composition/tests/fixtures/javac/programs.tsv
    work="$(mktemp -d)"
    trap 'rm -rf "$work"' EXIT
    run() { {{cargo}} test --locked -p jfl-composition --features long-fuzz --test definitions -- --nocapture --exact "proof_programs::daemon_or_jvm::$1"; }
    JFL_FUZZ_MODE={{quote(mode)}} JFL_FUZZ_FROM={{quote(from)}} JFL_FUZZ_SEEDS={{quote(seeds)}} JFL_FUZZ_PROGRAMS="$work/programs" run should_write_the_programs_when_a_recipe_names_the_seeds
    javac -d "$work/tool" tools/javac-bindings/ProofSites.java
    java -Xmx512m -cp "$work/tool" ProofSites "$work/programs" "$work/programs.tsv"
    case {{quote(mode)}} in
      write) cp "$work/programs.tsv" "$recording" ;;
      check) diff "$recording" "$work/programs.tsv" ;;
      fuzz) JFL_FUZZ_TRUTH="$work/programs.tsv" run should_prove_what_javac_binds_when_a_recipe_names_the_programs ;;
    esac

# What a subtype lends, against javac (IDX-53, ver §7): random programs of
# jfl-composition's tests/definitions/lent_generator.rs, compiled and loaded with the pinned JDK
# (tools/javac-bindings/LentMethods.java), each method asked for its references and implementations.
# `fuzz` asks `seeds` programs from `from`; `write` records the gate's seeds in
# tests/fixtures/javac/lent.tsv, `check` compares with it. Not a stage of `check`, which reads the
# recording. `just lent-programs`, `just lent-programs fuzz 50000 9000`.
lent-programs mode="fuzz" from="10000" seeds="3000": _preflight
    #!/usr/bin/env bash
    set -euo pipefail
    case {{quote(mode)}} in fuzz|write|check) ;; *) echo "lent-programs: mode must be fuzz, write or check" >&2; exit 2;; esac
    recording=crates/jfl-composition/tests/fixtures/javac/lent.tsv
    work="$(mktemp -d)"
    trap 'rm -rf "$work"' EXIT
    run() { {{cargo}} test --locked -p jfl-composition --features long-fuzz --test definitions -- --nocapture --exact "lent_programs::daemon_or_jvm::$1"; }
    JFL_FUZZ_MODE={{quote(mode)}} JFL_FUZZ_FROM={{quote(from)}} JFL_FUZZ_SEEDS={{quote(seeds)}} JFL_FUZZ_PROGRAMS="$work/programs" run should_write_the_programs_when_a_recipe_names_the_seeds
    javac -d "$work/tool" tools/javac-bindings/LentMethods.java
    java -Xmx512m -cp "$work/tool" LentMethods "$work/programs" "$work/lent.tsv" "$work/classes"
    case {{quote(mode)}} in
      write) cp "$work/lent.tsv" "$recording" ;;
      check) diff "$recording" "$work/lent.tsv" ;;
      fuzz) JFL_FUZZ_TRUTH="$work/lent.tsv" run should_never_say_complete_when_a_recipe_names_the_programs ;;
    esac

# What a syntax error takes from the answers, against javac (PREC-20, ver §7): breaks of one file by
# jfl-composition's tests/definitions/broken.rs, and by its compact.rs of one that they leave a
# compact source file, and which of them the pinned JDK's parser refuses
# (tools/javac-bindings/SyntaxErrors.java). `fuzz` asks `seeds` breaks of each from `from`; `write`
# records the gate's seeds in tests/fixtures/javac/{broken,compact}.tsv, `check` compares with them.
# Not a stage of `check`, which reads the recordings. `just broken-programs`,
# `just broken-programs fuzz 50000 9000`.
broken-programs mode="fuzz" from="10000" seeds="3000": _preflight
    #!/usr/bin/env bash
    set -euo pipefail
    case {{quote(mode)}} in fuzz|write|check) ;; *) echo "broken-programs: mode must be fuzz, write or check" >&2; exit 2;; esac
    work="$(mktemp -d)"
    trap 'rm -rf "$work"' EXIT
    run() { {{cargo}} test --locked -p jfl-composition --features long-fuzz --test definitions -- --nocapture --exact "$1::daemon_or_jvm::$2"; }
    for breaks in broken compact; do
      recording="crates/jfl-composition/tests/fixtures/javac/$breaks.tsv"
      programs="$work/$breaks"
      JFL_FUZZ_MODE={{quote(mode)}} JFL_FUZZ_FROM={{quote(from)}} JFL_FUZZ_SEEDS={{quote(seeds)}} JFL_FUZZ_PROGRAMS="$programs" run "$breaks" should_write_the_breaks_when_a_recipe_names_the_seeds
      java -Xmx512m tools/javac-bindings/SyntaxErrors.java "$programs" "$programs.all"
      # Of the second kind only those that no other error is found in are asked.
      if [ "$breaks" = compact ]; then grep preview.feature "$programs.all" > "$programs.tsv"; else cp "$programs.all" "$programs.tsv"; fi
      case {{quote(mode)}} in
        write) cp "$programs.tsv" "$recording" ;;
        check) diff "$recording" "$programs.tsv" ;;
        fuzz) JFL_FUZZ_TRUTH="$programs.tsv" run "$breaks" should_never_prove_more_when_a_recipe_names_the_breaks ;;
      esac
    done

# The daemon's IPC as a client meets it (IDX-12): the test daemon spawned on demand by a real proxy
# (spawn to ready), then connect and the version handshake, and a trivial request's round trip, at
# p50 and p95. No corpus: none of it reads a Java file. Reports, never gates. `just bench-daemon`.
bench-daemon: _preflight
    {{cargo}} bench --locked -p jfl-composition --bench daemon

# Rewrite fixtures.lock from the tree after reviewing the changed goldens (ver §4,
# ARCH-fixtures-lock): the SHA-256 of every file under fixtures/ and each crate's tests/fixtures/.
fixtures-lock:
    bash scripts/fixtures-lock.sh

# Every tool of tools/versions.toml on the stages' PATH at its pinned version (xtask's cache first,
# then mise's install directories), and versions.toml agreeing with mise.toml and mise.lock;
# fails naming each missing or wrong tool and the fix (XT-02, fnd §8).
doctor:
    bash {{xtask}} doctor

# The pinned tools of tools/versions.toml (all, or the ones named), each release asset checked
# against its SHA-256, into the tool cache outside the repository that the stages' PATH puts
# first (XT-02, fnd §8). mise.lock's `mise install --locked` installs the same assets until XT-08.
[positional-arguments]
install-tools *tools:
    bash {{xtask}} install-tools "$@"

# The release `jfl` built with --locked and installed, by default into ~/.cargo/bin (EVAL-13);
# `just install --to DIR`. Without just: `cargo run --locked -p xtask -- install`.
[positional-arguments]
install *args:
    bash {{xtask}} install "$@"

# The self-test of the field-test kit's probe (tools/field-test, EVAL-13) over a generated repository,
# with the `jfl` on PATH or the one named. It needs python3 (3.9 or later). The `integration-tests`
# stage runs it too, against the `jfl` it built (crates/jfl-cli/tests/field_test.rs).
field-test-check jfl="jfl":
    python3 tools/field-test/test_jfl_probe.py {{quote(jfl)}}

# Fail closed with mise's install hint when a pinned tool is not on PATH (fnd §8 rule 4).
_require tool:
    @command -v {{tool}} >/dev/null 2>&1 || { echo "{{tool}} is missing: run 'mise install --locked' (or bash scripts/bootstrap-tools.sh); just doctor says what else is" >&2; exit 1; }
