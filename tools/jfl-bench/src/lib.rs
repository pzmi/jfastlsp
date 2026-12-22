//! The benchmark harness over the pinned corpus and the comparison arms; imports no production
//! crate. Role: tool only, independent (ADR 0031, BENCH-02).
//!
//! `jfl-bench run <suite>` measures a suite on a corpus checkout and writes JSON results with
//! the machine's facts; `doc/bench/README.md` is the guide. A suite is a TOML file (the built-in
//! ones live in `suites/`): the `rg-floor` suite times `rg` answering name queries end to end
//! through hyperfine, the `e1` suite runs the E1 parse pipeline in process and reports its
//! stages, throughput and RSS. BENCH-03 adds the comparison arms (`arms`: kmp-lsp through
//! hyperfine, stock jdtls over LSP, started by `jdtls`) and the `incremental` suite of proxies for an
//! index kept fresh; LSP-02 the `jfl-lsp` suite (`jfl`), the built `jfl lsp` over LSP; LSP-06
//! the `jfl-worktrees` suite (`worktrees`): freshness lag and the cost of 1, 3 and 10 worktrees.
//! Every suite reports and never gates; `gate` is the comparison `bench-gate` (BENCH-04) runs.

pub mod arms;
pub mod cli;
pub mod corpus;
pub mod e1;
pub mod error;
pub mod gate;
pub mod hyperfine;
pub mod incremental;
pub mod jdtls;
pub mod jfl;
pub mod lsp;
pub mod machine;
pub mod procfs;
pub mod queries;
pub mod report;
pub mod rng;
pub mod runner;
pub mod sampler;
pub mod stats;
pub mod suite;
pub mod worktrees;
