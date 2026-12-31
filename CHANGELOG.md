# Changelog

All notable changes to this project are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and this project
adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

### Added

- The product and architecture plan, the engineering foundation, the verification strategy, the
  development process, the ADRs (0001–0031) and the task breakdown.
- `scripts/bootstrap-tools.sh` (pinned, checksum-verified mise and just) and the archived E1 parse
  spike (`spikes/e1-parse/`).
- `tools/jfl-bench` (BENCH-02): the benchmark harness. `jfl-bench run <suite> [size]` runs the `rg-floor`
  suite (hyperfine, queries picked by seed) and the `e1` parse suite (the archived spike, in process)
  on a fetched corpus checkout and writes JSON with the machine's facts, in the format
  github-action-benchmark reads; `compare` states the noise between two runs. `doc/bench/README.md`.
- `cargo run --locked -p xtask -- install` (EVAL-13): builds and installs `jfl`, whose version then names the
  commit; `tools/field-test/`: a probe and scenarios to try jfl on a repository with many worktrees.
- `jfl status [--json]`: what the running daemon knows of each open worktree, of the cached JARs and of the Gradle models,
  and what keeps an answer from being `exact` or `complete`.
- Answers while a file has a syntax error (PROJ-12): it is read by its layout, so definitions, references and hover in and to its other
  parts are given as likely, with the reason `syntax_error`.
- Agent instructions (`CLAUDE.md`, `.claude/`), the MIT licence (ADR 0033) and repository hygiene files.
