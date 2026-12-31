# jfastlsp

Agent-centric Java code intelligence in Rust. One binary, `jfl`: `jfl lsp` is a stdio language
server, and every other subcommand (`jfl def`, `jfl refs`, `jfl hover`, `jfl sym`, ...) is a JSON
CLI. Both talk to one shared daemon that indexes the Java sources of many Git worktrees of a large
Gradle repository at once, so many coding agents, each in its own worktree, share one index.

Every navigation answer says how complete it is: `exact` (proved), `possible` (a sound superset
of the rest, each with the reason it could not be proved) and `complete`. When `complete` is
`true`, `exact ∪ possible` holds every reference; when it is `false`, the answer says why. An
agent can then decide between trusting the answer and searching further, instead of guessing from
an empty list.

**Speed is the point.** An answer an agent has to wait for is an answer it replaces with grep, and
a server that imports a Gradle build for minutes per worktree is one it never gets to use. The
targets, in [plan §1.7](doc/plan.md), include a cold syntax index of a 34k-file repository in at
most 13 s on 4 cores (measured 8.7 s on a 4 vCPU Xeon 2.3 GHz VM, 2026-11-16), definition and
hover answered end to end in under 50 ms at p95, and an extra worktree costing under 50 MB.
Every change is benchmarked against a pinned corpus of real open-source Gradle repositories
([doc/bench-corpus.md](doc/bench-corpus.md)) and against jdtls behind a shared proxy; from the
first milestone, a regression of more than 10 % blocks the change.

> **Status: pre-alpha, no release.** `jfl lsp` and its daemon work from a source build: definition,
> references, hover, implementations, document and workspace symbols and syntax diagnostics over many
> worktrees at once, from the source text alone, and `jfl status`. The rest of the JSON CLI above, type resolution, library and
> Gradle knowledge and compiler diagnostics are not built yet (the milestones are in the plan, §10).

## Try it

On macOS (arm64) or Linux, with [rustup](https://rustup.rs) and a C compiler (macOS:
`xcode-select --install`), and Claude Code 2.1.288 or later:

```bash
git clone https://github.com/pzmi/jfastlsp && cd jfastlsp
cargo run --locked -p xtask -- install     # or `just install`; `--to DIR` for another directory
```

It builds the release `jfl`, puts it in `~/.cargo/bin` (rustup has it on your `PATH` already), and
prints the line that starts Claude Code with the plugin. It also says when another `jfl` comes first on
the `PATH`, or when an older daemon still runs and how to stop it. Run the printed line in your
Java repository:

```bash
claude --plugin-dir /path/to/jfastlsp/plugin/lsp
```

To see what it knows, and what keeps an answer from being `exact` or `complete`, ask while a session is open (after an
update too: it names the daemon that answers):

```bash
jfl status          # `--json` for the whole of it, `--state-dir DIR` for a daemon with another one
```

It prints the open worktrees with how much of each is read, the cached JARs that make imports likely, and how the Gradle
model of each build stands: the command that makes one, and what stands in its way. It only asks. It starts no daemon and changes nothing,
and exits with 3 when no daemon runs and with 4 when one does not answer in time.

To test it on a repository with many worktrees, tell the agent: "Follow
/path/to/jfastlsp/tools/field-test/SCENARIOS.md". It works only in worktrees it creates, and its report
holds counts and times, no names from your code.

What is known not to work yet:

- There are no release binaries.
- Kotlin, Groovy and other JVM languages are read as text, not parsed: each place that holds a name is
  listed as a possible use, comments and strings too. Where such a file may use a target without its
  name in sight, the counts stay `incomplete`.
- Java files reachable only through a symbolic link inside the worktree are not in jfl's answers, even
  when the answer says `complete`.
- On macOS an answer can say `complete` without what a program has written into a Java file that it still holds open.
- After the Gradle command was run, a test's answer can be `exact` and wrong when the build adds sources or classes of the same full name
  from a place that was empty at that run.
- `goToDefinition` often has no answer until type resolution exists.

## Design

- [doc/plan.md](doc/plan.md): what jfastlsp is and how it is structured: the agent contract and
  result envelope (§2), worktrees and freshness (§4), runtime (§5), crates (§6), formal models
  (§7), phase 0 (§9) and milestones (§10).
- [doc/foundation.md](doc/foundation.md): engineering rules; [doc/verification.md](doc/verification.md):
  how it is tested; [doc/sdlc.md](doc/sdlc.md): how a change reaches `main`.
- [doc/adr/](doc/adr/README.md): the decisions; [doc/tasks.md](doc/tasks.md): the task order.
- Reuse first: what is built and what is reused (a Gradle model, a javac worker, LSP and storage
  crates, the tooling) is in plan §16.

## Platforms

Linux (x86-64, arm64) and macOS 11 or later (arm64). Windows is out of scope for now
([ADR 0006](doc/adr/0006-platforms-linux-x86-64-and-arm64-macos-arm64.md)).

## Development

The work is planned as small tasks in [doc/tasks.md](doc/tasks.md) and carried out by coding
agents under the process in [doc/sdlc.md](doc/sdlc.md). The Rust toolchain is pinned in
`rust-toolchain.toml` and every other tool in `mise.toml` (`bash scripts/bootstrap-tools.sh`
installs mise and just, then `mise install --locked` the rest); `just check` is the gate, `just
quick` the faster loop, and CI runs the same stages. See [CONTRIBUTING.md](CONTRIBUTING.md).

## Licence

Licensed under the [MIT licence](LICENSE-MIT) ([ADR 0033](doc/adr/0033-licence-mit-only.md)).
