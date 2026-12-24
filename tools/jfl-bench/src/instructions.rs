//! The `jfl-instructions` suite (BENCH-04, ver §10): the product's in-process operations, counted in
//! instructions by callgrind instead of timed, so a noisy neighbour does not move them. That another
//! CPU model of the runner class does not either is expected (valgrind presents its own CPU to the
//! program) and not measured: the A/A runs on the runner show it (`doc/bench/README.md`).
//!
//! The work is `crates/jfl-composition/benches/instructions.rs` (this crate imports no production
//! crate). It runs each operation inside one function, [`MEASURED`]; callgrind collects only there
//! (`--toggle-collect`), from zero each time it is entered (`--zero-before`), and writes a profile
//! each time it returns (`--dump-after`), so the n-th profile's total is the n-th operation's count,
//! set-up excluded. The program prints the names in the same order. Collection is switched per
//! thread, so the one other thread that does an operation's work, the walk's, has a switch of its
//! own ([`WALKER`]); what is not counted is listed in the program's documentation.
//!
//! **Reused, not built:** callgrind counts. `gungraun` drives the same callgrind; it would add its
//! crates to a product crate's dev-graph and a runner to install at the same version, for a baseline
//! store and a comparison this harness already has (`gate`).
//!
//! The counts depend on the valgrind that translates the code, so its version is pinned
//! ([`VALGRIND`]) and any other is refused.
//!
//! Pinned by: this module's tests.

use std::path::Path;
use std::process::{Command, Stdio};

use crate::error::{BenchError, Context, Result};
use crate::report::{Better, Metric};

/// The pinned valgrind, as `valgrind --version` prints it: Ubuntu 24.04's. The `bench-valgrind`
/// recipe installs the same one (`instructions::tests::should_pin_the_same_valgrind_when_the_recipe_installs_it`).
pub const VALGRIND: &str = "valgrind-3.22.0";

/// The function of the bench program whose instructions count.
pub const MEASURED: &str = "instructions::measured";

/// Where the walk's thread does its work (`ignore`'s): counted as well.
pub const WALKER: &str = "<ignore::walk::Worker>::run";

/// The callgrind command line over `program`, its profiles at `out`, `out.1`, `out.2`, ...
#[must_use]
pub fn argv(program: &Path, out: &Path, plant: bool) -> Vec<String> {
    let mut argv = vec![
        "valgrind".to_string(),
        "--quiet".to_string(),
        "--tool=callgrind".to_string(),
        // The same pattern in both: callgrind gives a function the options of one pattern only.
        format!("--toggle-collect={MEASURED}"),
        // The walk's switch counts between operations too. A request made there lists the checkout
        // again when the watch overflowed (BENCH-09), and the next operation's profile held that.
        format!("--zero-before={MEASURED}"),
        format!("--dump-after={MEASURED}"),
        format!("--toggle-collect={WALKER}"),
        format!("--callgrind-out-file={}", out.display()),
        program.display().to_string(),
    ];
    if plant {
        argv.push("--plant".to_string());
    }
    argv
}

/// The instructions a callgrind profile collected (its `totals:` line).
pub fn total(profile: &str) -> Result<f64> {
    let totals = profile
        .lines()
        .find_map(|l| l.strip_prefix("totals:"))
        .context("a callgrind profile without a totals line")?;
    let count: u64 = totals
        .trim()
        .parse()
        .context(format!("callgrind totals {totals:?}"))?;
    if count == 0 {
        return Err(BenchError::new(format!(
            "callgrind collected nothing in {MEASURED}"
        )));
    }
    Ok(count as f64)
}

/// The suite's metrics on `root`, a corpus checkout named `size`, by `program`; `planted` asks it
/// for its 20 % slower `definition`.
pub fn suite(
    program: &Path,
    root: &Path,
    size: &str,
    scratch: &Path,
    planted: bool,
) -> Result<Vec<Metric>> {
    let version = Command::new("valgrind")
        .arg("--version")
        .output()
        .context("run valgrind (the runner: `just bench-valgrind`)")?;
    let version = String::from_utf8_lossy(&version.stdout).trim().to_string();
    if version != VALGRIND {
        return Err(BenchError::new(format!(
            "{version:?} is not the pinned {VALGRIND}: its counts are another series"
        )));
    }
    let listed = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(["ls-files", "-z", "--", "*.java"])
        .output()
        .context("run git ls-files")?;
    if !listed.status.success() {
        return Err(BenchError::new("git ls-files failed"));
    }
    let mut input = format!("{}\n", root.display()).into_bytes();
    input.extend_from_slice(&listed.stdout);
    let dir = scratch.join("callgrind");
    crate::jdtls::fresh_dir(&dir)?;
    let stdin = dir.join("stdin");
    std::fs::write(&stdin, input).context("write the file list")?;
    let out = dir.join("out");
    let argv = argv(program, &out, planted);
    let (valgrind, rest) = argv.split_first().context("empty command")?;
    let ran = Command::new(valgrind)
        .args(rest)
        .stdin(std::fs::File::open(&stdin).context("open the file list")?)
        .stderr(Stdio::inherit())
        .output()
        .context("run callgrind")?;
    if !ran.status.success() {
        return Err(BenchError::new(format!(
            "{} under callgrind: {}",
            program.display(),
            ran.status
        )));
    }
    let mut walked = false;
    let metrics = String::from_utf8_lossy(&ran.stdout)
        .lines()
        .enumerate()
        .map(|(i, operation)| {
            let part = dir.join(format!("out.{}", i.saturating_add(1)));
            let profile =
                std::fs::read_to_string(&part).context(format!("read {}", part.display()))?;
            walked |= profile.contains(WALKER);
            Ok(Metric::single(
                format!("jfl-instructions/{size}/{operation}"),
                "instructions",
                Better::Smaller,
                total(&profile)?,
            )
            .gating())
        })
        .collect::<Result<Vec<Metric>>>()?;
    if !walked {
        return Err(BenchError::new(format!(
            "no profile names {WALKER}: the walk's thread went uncounted"
        )));
    }
    Ok(metrics)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_collect_and_dump_at_the_measured_function_when_the_program_is_run() {
        // given
        let (program, out) = (Path::new("/b/instructions-1"), Path::new("/s/out"));
        // when
        let plain = argv(program, out, false);
        let planted = argv(program, out, true);
        // then
        assert_eq!(
            plain,
            [
                "valgrind",
                "--quiet",
                "--tool=callgrind",
                "--toggle-collect=instructions::measured",
                "--zero-before=instructions::measured",
                "--dump-after=instructions::measured",
                "--toggle-collect=<ignore::walk::Worker>::run",
                "--callgrind-out-file=/s/out",
                "/b/instructions-1"
            ]
        );
        assert_eq!(planted.strip_prefix(plain.as_slice()).unwrap(), ["--plant"]);
    }

    #[test]
    fn should_read_the_total_when_a_profile_has_one() {
        // given: the ends of two real profiles, and one cut short
        let texts = [
            "events: Ir\nsummary: 33682703\n\n\ntotals: 33682703\n",
            "summary: 0\n\ntotals: 0\n",
            "events: Ir\n",
        ];
        // when
        let totals = texts.map(total);
        // then: a count of nothing is a broken measurement, not a fast one
        assert_eq!(totals[0], Ok(33_682_703.0));
        assert!(
            totals[1]
                .as_ref()
                .is_err_and(|e| e.to_string().contains("collected nothing"))
        );
        assert!(totals[2].is_err());
    }

    #[test]
    fn should_pin_the_same_valgrind_when_the_recipe_installs_it() {
        // given
        let justfile = include_str!("../../../justfile");
        let version = VALGRIND.strip_prefix("valgrind-").unwrap();
        // when
        let installs = justfile.contains(&format!("valgrind=1:{version}-"));
        // then
        assert!(installs, "bench-valgrind does not install {VALGRIND}");
    }
}
