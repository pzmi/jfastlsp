//! The stage catalog frozen by XT-01 (ADR 0035): `xtask list --json` must name exactly the stages
//! the justfile's `check` ran before XT-01 (its `check_stages`), in the same order, with
//! `quick`'s stages (its `quick_stages`) marked, and each stage's command the one its recipe ran.
//! A stage added later adds its row here in the commit that adds it; a stage is never dropped
//! (ADR 0035, the XT lane's rule "nothing stops running") except by the owner's order:
//! `private-names` was removed on 2026-11-17 (FND-11). XT-08 reruns this test after just goes.
//! Added since: `formal-typecheck` and `formal-test` (FORMAL-01), after `script-tests` (fnd §9's
//! order); `formal-freshness` and `conformance-replay` (FORMAL-02), after them;
//! `lsp-conformance` (LSP-01), between `script-tests` and `formal-typecheck` (fnd §9's order), whose
//! target `integration-tests` leaves out (LSP-01 review), as it does those of `architecture` since FND-24.

use std::error::Error;
use std::process::{Command, Output};

type TestResult = Result<(), Box<dyn Error>>;

/// The justfile's `check_stages` before XT-01 (commit 201a4cc), word for word, less the
/// `private-names` stage the owner had removed (FND-11), plus the stages added since (FORMAL-01,
/// FORMAL-02, LSP-01).
const CHECK_STAGES: &str = "fmt-check architecture clippy nostd docs unit-tests integration-tests doctests script-tests lsp-conformance formal-typecheck formal-test formal-freshness conformance-replay deny secrets workflows";

/// The justfile's `quick_stages` before XT-01, word for word.
const QUICK_STAGES: &str = "fmt-check architecture clippy unit-tests script-tests";

/// `xtask list --json` as XT-01 froze it: each `command` is the one its recipe ran (without the
/// recipe's `env RUSTFLAGS='-D warnings' RUSTDOCFLAGS= RUSTC_WRAPPER= RUSTC_WORKSPACE_WRAPPER=`
/// prefix on cargo, and the seed of the property tests (FND-25), which xtask sets on every cargo of the gate: `CARGO_ENV` in catalog.rs).
const FROZEN: &str = r#"[
  {"id": "fmt-check", "command": "cargo fmt --all --check", "quick": true, "check": true},
  {"id": "architecture", "command": "cargo nextest run --workspace --locked --retries 0 --no-tests fail --test architecture --test rules --test ci_lockstep --test gate_config --test workflow_yaml", "quick": true, "check": true},
  {"id": "clippy", "command": "bash scripts/clippy-lists.sh --check, then cargo clippy --workspace --all-targets --locked -- -D warnings (failing on a `does not refer to a` warning)", "quick": true, "check": true},
  {"id": "nostd", "command": "cargo build --locked -p <each pure crate of architecture.toml> --target x86_64-unknown-none, then, unless on a Mac, cargo clippy --workspace --all-targets --locked --target aarch64-apple-darwin -- -D warnings with scripts/mac-cc.sh for a C compiler", "quick": false, "check": true},
  {"id": "docs", "command": "bash scripts/adr-index.sh check doc/adr", "quick": false, "check": true},
  {"id": "unit-tests", "command": "cargo nextest run --workspace --locked --retries 0 --no-tests fail --lib --bins", "quick": true, "check": true},
  {"id": "integration-tests", "command": "cargo nextest run --workspace --locked --retries 0 --no-tests fail --test * -E not (binary_id(jfl-architecture::architecture) | binary_id(jfl-architecture::rules) | binary_id(jfl-architecture::ci_lockstep) | binary_id(jfl-architecture::gate_config) | binary_id(jfl-architecture::workflow_yaml) | binary_id(jfl-cli::lsp_transcripts) | binary_id(jfl-cli::lsp_daemon))", "quick": false, "check": true},
  {"id": "doctests", "command": "cargo test --workspace --locked --doc", "quick": false, "check": true},
  {"id": "script-tests", "command": "bash scripts/test-*.sh, each in name order", "quick": true, "check": true},
  {"id": "lsp-conformance", "command": "cargo nextest run --workspace --locked --retries 0 --no-tests fail --test lsp_transcripts --test lsp_daemon", "quick": false, "check": true},
  {"id": "formal-typecheck", "command": "quint typecheck <each model of formal/models.toml> (an unregistered formal/**/*.qnt fails)", "quick": false, "check": true},
  {"id": "formal-test", "command": "quint test --backend typescript --main <main> <each model of formal/models.toml> (a model without a test fails)", "quick": false, "check": true},
  {"id": "formal-freshness", "command": "quint run --backend typescript --mbt --seed <seed> <each trace of formal/traces/regression/manifest.toml>, equal byte for byte to the committed trace outside its #meta", "quick": false, "check": true},
  {"id": "conformance-replay", "command": "quint run --backend typescript --mbt --seed <the gate's seed> <each model of formal/models.toml> (10 traces of the model's sim_steps steps, generated twice and equal), then cargo run --locked -q -p jfl-conformance -- replay --seed <seed> --generated <dir> (and formal/traces/regression)", "quick": false, "check": true},
  {"id": "deny", "command": "cargo deny --locked check", "quick": false, "check": true},
  {"id": "secrets", "command": "bash scripts/secrets-check.sh", "quick": false, "check": true},
  {"id": "workflows", "command": "bash scripts/workflows-check.sh workflows, then bash scripts/workflows-check.sh shell", "quick": false, "check": true}
]
"#;

fn list(args: &[&str]) -> Result<Output, Box<dyn Error>> {
    Ok(Command::new(env!("CARGO_BIN_EXE_xtask"))
        .arg("list")
        .args(args)
        .output()?)
}

#[test]
fn should_name_exactly_the_stages_just_check_ran_when_the_catalog_is_listed() -> TestResult {
    // given
    let expected: Vec<&str> = CHECK_STAGES.split(' ').collect();

    // when
    let output = list(&[])?;

    // then
    assert!(output.status.success());
    let listed = String::from_utf8(output.stdout)?;
    assert_eq!(listed.lines().collect::<Vec<_>>(), expected);
    Ok(())
}

#[test]
fn should_match_the_frozen_catalog_when_it_is_listed_as_json() -> TestResult {
    // given
    let quick: Vec<&str> = QUICK_STAGES.split(' ').collect();

    // when
    let output = list(&["--json"])?;

    // then
    assert!(output.status.success());
    let json = String::from_utf8(output.stdout)?;
    assert_eq!(json, FROZEN);
    for line in FROZEN.lines().filter(|l| l.contains("\"id\"")) {
        let id = line.split('"').nth(3).unwrap_or_default();
        let marked = line.contains("\"quick\": true");
        assert_eq!(marked, quick.contains(&id), "{id}");
    }
    Ok(())
}
