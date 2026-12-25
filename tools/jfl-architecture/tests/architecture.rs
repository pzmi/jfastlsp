//! The `architecture` stage (fnd §3.2, `just check-only architecture`): every check of
//! `jfl-architecture` over the repository itself, through `cargo metadata --filter-platform` for
//! each target of ADR 0006, `ARCH-ci-lockstep` over `ci.yml`, the justfile, xtask's stage catalog
//! (`bash scripts/xtask.sh list --json`) and `doc/required-checks.md` (fnd §7.2), and
//! `ARCH-gate-config` over the gate's own configuration (fnd §3.6), `ARCH-workflow-yaml` over the decoded YAML under `.github/` (fnd §7.3), and `ARCH-fixtures-lock` over the golden fixtures (ver §4). A
//! finding prints as `ARCH-<id>: message (at path[:line])`.

use std::error::Error;
use std::path::Path;
use std::process::Command;

use jfl_architecture::checkout::manifest_dir;
use jfl_architecture::tree::DiskTree;
use jfl_architecture::{Scope, check_repository, ci, fixtures_lock, gate, workflow_yaml};

type TestResult = Result<(), Box<dyn Error>>;

#[test]
fn should_find_nothing_when_the_repository_keeps_the_dependency_law() {
    // given
    let root = manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../..");

    // when
    let findings = check_repository(&root, Scope::ALL);

    // then
    let report: Vec<String> = findings.iter().map(ToString::to_string).collect();
    assert!(
        report.is_empty(),
        "{} finding(s):\n{}",
        report.len(),
        report.join("\n")
    );
}

#[test]
fn should_find_nothing_when_ci_yml_the_justfile_and_required_checks_agree() {
    // given
    let root = manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../..");
    let catalog = ci::xtask_catalog(&root);

    // when
    let findings = match &catalog {
        Ok(catalog) => ci::check(&DiskTree::new(&root), catalog),
        Err(finding) => vec![finding.clone()],
    };

    // then
    let report: Vec<String> = findings.iter().map(ToString::to_string).collect();
    assert!(
        report.is_empty(),
        "{} finding(s):\n{}",
        report.len(),
        report.join("\n")
    );
}

#[test]
fn should_find_nothing_when_the_gate_configuration_matches_its_pins() {
    // given
    let root = manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../..");

    let catalog = ci::xtask_catalog(&root);

    // when
    let findings = match &catalog {
        Ok(catalog) => gate::check(&DiskTree::new(&root), catalog),
        Err(finding) => vec![finding.clone()],
    };

    // then
    let report: Vec<String> = findings.iter().map(ToString::to_string).collect();
    assert!(
        report.is_empty(),
        "{} finding(s):\n{}",
        report.len(),
        report.join("\n")
    );
}

#[test]
fn should_find_nothing_when_the_github_yaml_decodes_within_its_allowlist() {
    // given
    let root = manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../..");

    // when
    let findings = workflow_yaml::check(&DiskTree::new(&root));

    // then
    let report: Vec<String> = findings.iter().map(ToString::to_string).collect();
    assert!(
        report.is_empty(),
        "{} finding(s):\n{}",
        report.len(),
        report.join("\n")
    );
}

#[test]
fn should_find_nothing_when_every_golden_fixture_matches_fixtures_lock() {
    // given
    let root = manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../..");

    // when
    let findings = fixtures_lock::check(&DiskTree::new(&root));

    // then
    let report: Vec<String> = findings.iter().map(ToString::to_string).collect();
    assert!(
        report.is_empty(),
        "{} finding(s):\n{}",
        report.len(),
        report.join("\n")
    );
}

#[test]
fn should_fail_and_name_both_trees_when_the_program_is_run_for_another_worktree() -> TestResult {
    // given: this very program, and another checkout, as a worktree that shares the target
    // directory has it
    let root = manifest_dir(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()?;
    let other = std::env::temp_dir()
        .canonicalize()?
        .join(format!("jfl-architecture-other-{}", std::process::id()));
    std::fs::create_dir_all(other.join(".config"))?;
    std::fs::write(other.join(".config/gate.sha256"), "")?;

    // when: a case of it that passes here
    let run = |dir: &Path| {
        Command::new(std::env::current_exe()?)
            .args([
                "--exact",
                "should_find_nothing_when_every_golden_fixture_matches_fixtures_lock",
            ])
            .current_dir(dir)
            .output()
    };
    let (here, there) = (run(&root), run(&other));
    std::fs::remove_dir_all(&other)?;

    // then
    let (here, there) = (here?, there?);
    assert!(here.status.success(), "{here:?}");
    assert!(
        String::from_utf8_lossy(&here.stdout).contains("1 passed"),
        "{here:?}"
    );
    assert!(!there.status.success(), "{there:?}");
    let printed = [there.stdout, there.stderr].concat();
    let printed = String::from_utf8_lossy(&printed);
    let named = format!("and is run for {}:", other.display());
    assert!(printed.contains(&named), "{printed}");
    assert!(
        printed.contains(&format!(
            "built from {}",
            env!("CARGO_MANIFEST_DIR").trim_end_matches("/tools/jfl-architecture")
        )),
        "{printed}"
    );
    Ok(())
}

/// The three copies of the check exist because their crates may not depend on each other; the unit
/// tests of two of them hold for the third only while they are the same.
#[test]
fn should_hold_one_text_when_the_copies_of_the_checkout_check_are_compared() -> TestResult {
    // given
    let root = manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../..");
    let copies = [
        "tools/jfl-architecture/src/checkout.rs",
        "crates/jfl-testkit/src/checkout.rs",
        "tools/xtask/tests/support/mod.rs",
    ];

    // when: the marker's name and the function that compares
    let mut texts = Vec::new();
    for path in copies {
        let text = std::fs::read_to_string(root.join(path))?;
        let marker = text
            .lines()
            .find(|line| line.starts_with("const ROOT_FILE"))
            .ok_or(path)?;
        let check = text
            .split_once("\nfn same_checkout(")
            .and_then(|(_, rest)| rest.split_once("\n}\n"))
            .map(|(body, _)| body)
            .ok_or(path)?;
        texts.push((marker.to_owned(), check.to_owned()));
    }

    // then
    assert!(texts.windows(2).all(|pair| pair.first() == pair.last()));
    Ok(())
}
