//! The command line: `run`, `compare`, and the building blocks `parse`, `queries`, `machine`
//! and `sample` that `run` drives and a person can call alone. See `doc/bench/README.md`.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::corpus;
use crate::e1::{self, Stage};
use crate::error::{BenchError, Context, Result};
use crate::gate;
use crate::history;
use crate::incremental;
use crate::load;
use crate::machine;
use crate::precision;
use crate::queries;
use crate::report::{self, Report};
use crate::rows;
use crate::runner;
use crate::sampler;
use crate::suite::Suite;

/// The noise band of `doc/bench/README.md`: the spread two runs of one suite show on the
/// reference VM class.
const DEFAULT_BAND_PCT: f64 = 20.0;

const USAGE: &str = "\
usage: jfl-bench <command>

  run <suite> [SIZE]     measure a suite on a corpus checkout (default SIZE: small)
      --corpus-path DIR    use this checkout instead of asking scripts/bench-corpus.sh
      --repo-root DIR      this repository (default: the current directory)
      --out DIR            where the JSON goes (default: target/bench)
      --runs N | --seed N  override the suite's repetitions or query seed
      --allow-debug        run a debug build anyway (refused otherwise; the report says so)
      --kmp-lsp PATH       the kmp-lsp arm's binary (default: scripts/kmp-lsp-fetch.sh's)
      --jdtls-home DIR     the jdtls arm's verified install (default: scripts/jdtls-fetch.sh's)
      --trusted-build      let the jdtls arm import a corpus checkout's Gradle build (never in the
                           sandbox: a bench.yml dispatch job or the owner)
      --jfl PATH           the jfl-lsp, jfl-worktrees and jfl-memory suites' `jfl` (a release build)
      --instructions PATH  the program jfl-instructions counts (jfl-composition's bench, built)
      --sessions N         run the suite N times; each metric is the median of the sessions
      --runner-class NAME  the runner class the report belongs to (bench.yml's)
  gate-run <suite> [SIZE] --runner-class NAME [run's options]
                         run the suite and hold its gating metrics to the class's history, with a
                         second run on an alert (`just bench-gate`, bench.yml only)
      --history DATA_JS    github-action-benchmark's data.js (none: there is no history yet)
      --mode report|block  report: a regression is a warning (default); block: it fails
      --plant none|once|always  plant a 20 % slowdown in no run, the first, or both
  history --out DIR REPORT.json...
                         the array the action stores: history.json
  compare A.json B.json  per-metric change between two reports [--band PCT, default 20] [--strict]
  gate --base OLD.json[,OLD.json...] NEW.json [RERUN.json]
                         fail on a metric more than 10 % worse than the median of the old reports of
                         its runner class, in both runs when a rerun is given; only
                         metrics marked `gates`
  precision --pins PINS.json FIGURES.json
                         fail on a figure worse than its pin by more than its allowance (`just
                         precision small`)
  parse ROOT             the E1 pipeline once, one JSON line [--threads N] [--upto read|hash|parse|extract]
  queries ROOT           queries picked by seed [--count N] [--seed N]
  fanout ROOT            the most-imported project types and their dependants [--count N]
  load STEP              how idle the machine is before STEP, and its power, one JSON line
  rows DIR --date YYYY-MM-DD [--cold purge|refused] [--repo-root DIR]
                         the runs in DIR against plan §1.7, as DIR/rows.md (`just bench-rows`)
  machine                the machine facts as JSON [--corpus-path DIR] [--repo-root DIR]
  sample -- CMD ARGS...  run a command once and report its peak and steady RSS

SIZE is a corpus size of scripts/bench-corpus.sh, or `fixture` (the synthetic multi-module
project of tools/jfl-bench/fixtures, the jdtls arm's sandbox input).
Suites built in: rg-floor, e1, incremental, kmp-lsp, jdtls, jfl-lsp,
jfl-worktrees, jfl-memory, rows-files, jfl-instructions; or a path to a .toml suite.
`run` reports, never gates.";

/// Parsed `--flag value` pairs and positionals.
#[derive(Default)]
struct Parsed {
    positional: Vec<String>,
    flags: Vec<(String, String)>,
    switches: Vec<String>,
    after_dashes: Vec<OsString>,
}

fn parse_args(args: Vec<OsString>, switches: &[&str]) -> Result<Parsed> {
    let mut out = Parsed::default();
    let mut it = args.into_iter();
    while let Some(arg) = it.next() {
        let s = arg.to_string_lossy().into_owned();
        if s == "--" {
            out.after_dashes = it.by_ref().collect();
            break;
        }
        if let Some(flag) = s.strip_prefix("--") {
            if switches.contains(&flag) {
                out.switches.push(flag.to_string());
            } else {
                let value = it
                    .next()
                    .ok_or_else(|| BenchError::new(format!("--{flag} needs a value")))?;
                out.flags
                    .push((flag.to_string(), value.to_string_lossy().into_owned()));
            }
        } else {
            out.positional.push(s);
        }
    }
    Ok(out)
}

impl Parsed {
    fn flag(&self, name: &str) -> Option<&str> {
        self.flags
            .iter()
            .rev()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }

    fn number<T: std::str::FromStr>(&self, name: &str) -> Result<Option<T>> {
        self.flag(name)
            .map(|v| {
                v.parse::<T>()
                    .map_err(|_| BenchError::new(format!("--{name}: {v:?} is not a number")))
            })
            .transpose()
    }

    fn only(&self, allowed: &[&str]) -> Result<()> {
        match self
            .flags
            .iter()
            .find(|(n, _)| !allowed.contains(&n.as_str()))
        {
            Some((n, _)) => Err(BenchError::new(format!("unknown option --{n}\n\n{USAGE}"))),
            None => Ok(()),
        }
    }

    fn switch(&self, name: &str) -> bool {
        self.switches.iter().any(|s| s == name)
    }
}

/// Run the command line (without the program name).
pub fn run(args: Vec<OsString>) -> Result<()> {
    let mut it = args.into_iter();
    let Some(command) = it.next() else {
        println!("{USAGE}");
        return Ok(());
    };
    let rest: Vec<OsString> = it.collect();
    match command.to_string_lossy().as_ref() {
        "run" => cmd_run(parse_args(rest, &["allow-debug", "trusted-build"])?),
        "compare" => cmd_compare(parse_args(rest, &["strict"])?),
        "gate" => cmd_gate(parse_args(rest, &[])?),
        "gate-run" => cmd_gate_run(parse_args(rest, &["allow-debug"])?),
        "history" => cmd_history(parse_args(rest, &[])?),
        "precision" => cmd_precision(parse_args(rest, &[])?),
        "parse" => cmd_parse(parse_args(rest, &[])?),
        "queries" => cmd_queries(parse_args(rest, &[])?),
        "fanout" => cmd_fanout(parse_args(rest, &[])?),
        "load" => cmd_load(parse_args(rest, &[])?),
        "rows" => cmd_rows(parse_args(rest, &[])?),
        "machine" => cmd_machine(parse_args(rest, &[])?),
        "sample" => cmd_sample(parse_args(rest, &[])?),
        "-h" | "--help" | "help" => {
            println!("{USAGE}");
            Ok(())
        }
        other => Err(BenchError::new(format!(
            "unknown command {other:?}\n\n{USAGE}"
        ))),
    }
}

/// The options of `run`, which `gate-run` takes too.
const RUN_OPTIONS: [&str; 11] = [
    "corpus-path",
    "repo-root",
    "out",
    "runs",
    "seed",
    "kmp-lsp",
    "jdtls-home",
    "jfl",
    "instructions",
    "sessions",
    "runner-class",
];

fn cmd_run(p: Parsed) -> Result<()> {
    p.only(&RUN_OPTIONS)?;
    measure(&p, &out_dir(&p), false).map(drop)
}

/// Where the JSON goes.
fn out_dir(p: &Parsed) -> PathBuf {
    PathBuf::from(p.flag("out").unwrap_or("target/bench"))
}

/// Run the suite `p` names, for its sessions, and write and print the report.
fn measure(p: &Parsed, out_dir: &Path, plant: bool) -> Result<Report> {
    if cfg!(debug_assertions) && !p.switch("allow-debug") {
        return Err(BenchError::new(
            "this is a debug build: its numbers are not measurements. Build with \
             `cargo build --profile bench-tool -p jfl-bench` (`just bench` does), or pass \
             --allow-debug to run anyway (the report is marked)",
        ));
    }
    let spec = p.positional.first().context("run needs a suite")?;
    let size = p.positional.get(1).map_or("small", String::as_str);
    let repo_root = PathBuf::from(p.flag("repo-root").unwrap_or("."));
    let mut suite = Suite::load(spec)?;
    if let Some(runs) = p.number::<u32>("runs")? {
        suite.run.runs = runs.max(1);
    }
    if let Some(seed) = p.number::<u64>("seed")? {
        suite.run.seed = seed;
    }
    let explicit = p.flag("corpus-path").map(PathBuf::from).or_else(|| {
        (size == runner::FIXTURE_SIZE)
            .then(|| repo_root.join("tools/jfl-bench/fixtures/multi-module"))
    });
    let corpus_root = corpus::locate(&repo_root, size, explicit.as_deref())?;
    let scratch = std::env::temp_dir().join(format!("jfl-bench-{}", std::process::id()));
    let args = runner::Args {
        suite,
        size: size.to_string(),
        corpus_root,
        repo_root,
        exe: std::env::current_exe().context("locate this executable")?,
        scratch: scratch.clone(),
        kmp_lsp: p.flag("kmp-lsp").map(PathBuf::from),
        jdtls_home: p.flag("jdtls-home").map(PathBuf::from),
        trusted_build: p.switch("trusted-build"),
        jfl: p.flag("jfl").map(PathBuf::from),
        instructions: p.flag("instructions").map(PathBuf::from),
        plant,
    };
    let sessions: Result<Vec<Report>> = (0..p.number::<u32>("sessions")?.unwrap_or(1).max(1))
        .map(|_| {
            let result = runner::run(&args, &runner::SystemCacheDrop);
            let _ = std::fs::remove_dir_all(&scratch);
            result
        })
        .collect();
    let mut report = report::merge_sessions(sessions?)?;
    report.machine.runner_class = p.flag("runner-class").map(str::to_string);
    let written = report::write(&report, out_dir)?;
    print_summary(&report);
    println!("wrote {}", written.full.display());
    Ok(report)
}

/// How many stored runs the baseline is the median of.
const BASELINE_RUNS: usize = 5;

/// How many stored runs the creep is looked for in ([`gate::creep`]).
const CREEP_RUNS: usize = 50;

fn cmd_gate_run(p: Parsed) -> Result<()> {
    p.only(&[RUN_OPTIONS.as_slice(), &["history", "mode", "plant"]].concat())?;
    let class = p
        .flag("runner-class")
        .context("gate-run needs --runner-class: a history belongs to one")?;
    let block = match p.flag("mode").unwrap_or("report") {
        "report" => false,
        "block" => true,
        other => {
            return Err(BenchError::new(format!(
                "--mode {other:?}: report or block"
            )));
        }
    };
    let (plant_first, plant_again) = match p.flag("plant").unwrap_or("none") {
        "none" => (false, false),
        "once" => (true, false),
        "always" => (true, true),
        other => {
            return Err(BenchError::new(format!(
                "--plant {other:?}: none, once or always"
            )));
        }
    };
    let data_js = p
        .flag("history")
        .map(|path| std::fs::read_to_string(path).context(format!("read {path}")))
        .transpose()?;
    let out = out_dir(&p);
    let run = measure(&p, &out, plant_first)?;
    let stored = data_js.map_or(Ok(Vec::new()), |text| {
        history::baseline(&text, class, &run, CREEP_RUNS)
    })?;
    let recent = stored.len().saturating_sub(BASELINE_RUNS);
    let history = stored.get(recent..).unwrap_or_default();
    let judged = gate::judge(history, &run, gate::THRESHOLD_PCT, || {
        println!(
            "a metric is more than {}% worse: running {} again",
            gate::THRESHOLD_PCT,
            run.suite
        );
        measure(&p, &out.join("rerun"), plant_again)
    });
    let regressed = match &judged {
        Ok(gate::Verdict::Cleared(found)) => found.as_slice(),
        Ok(gate::Verdict::Failed(found)) => found.regressions.as_slice(),
        _ => &[],
    };
    print_regressions(regressed);
    for crept in gate::creep(&stored, &run, BASELINE_RUNS, gate::THRESHOLD_PCT) {
        if !regressed.iter().any(|r| r.name == crept.name) {
            println!(
                "::warning title=bench-gate (creep)::{}: {:.1}% worse than its best {BASELINE_RUNS}-run median of the last {} stored runs",
                crept.name,
                crept.worse_pct,
                stored.len()
            );
        }
    }
    println!("{}", conclusion(&run.suite, judged, history.len(), block)?);
    Ok(())
}

/// What `gate-run` says of `suite`, compared with `stored` runs, and in mode `block` an error unless
/// it passed. Reporting, every other end is a warning on the run: also a metric the history tracks
/// and the run lost, so that a removed one leaves the baseline after [`BASELINE_RUNS`] stored runs.
fn conclusion(
    suite: &str,
    judged: Result<gate::Verdict>,
    stored: usize,
    block: bool,
) -> Result<String> {
    let limit = gate::THRESHOLD_PCT;
    let failure = match judged {
        Ok(gate::Verdict::Pass) => {
            return Ok(format!(
                "bench-gate: {suite}: no gating metric more than {limit}% worse than the median of {stored} stored run(s)"
            ));
        }
        Ok(gate::Verdict::Cleared(_)) => {
            return Ok(format!(
                "bench-gate: {suite}: not in the second run: passed"
            ));
        }
        Ok(gate::Verdict::Failed(found)) => {
            let slow = found.regressions.len();
            let missing = &found.missing;
            let mut said = Vec::new();
            if slow > 0 {
                said.push(format!(
                    "{slow} metric(s) more than {limit}% worse in both runs"
                ));
            }
            if !missing.is_empty() {
                said.push(format!(
                    "no value for {}, which the history tracks",
                    missing.join(", ")
                ));
            }
            format!("{suite}: {}", said.join("; "))
        }
        Ok(gate::Verdict::NoBaseline) => {
            format!("{suite}: no stored run of this class and corpus to compare with")
        }
        Err(why) => format!("{suite}: {why}"),
    };
    if block {
        return Err(BenchError::new(format!("bench-gate: {failure}")));
    }
    Ok(format!("::warning title=bench-gate (reporting)::{failure}"))
}

fn print_regressions(found: &[gate::Regression]) {
    for r in found {
        println!(
            "{:<58} {:>12.3} -> {:?} {} {:+.1}%",
            r.name, r.base, r.runs, r.unit, r.worse_pct
        );
    }
}

fn cmd_history(p: Parsed) -> Result<()> {
    p.only(&["out"])?;
    let out = p.flag("out").context("history needs --out DIR")?;
    let reports = p
        .positional
        .iter()
        .map(|path| read_report(path))
        .collect::<Result<Vec<Report>>>()?;
    history::collect(&reports, &PathBuf::from(out))
}

fn print_summary(report: &Report) {
    println!(
        "{} on {} ({} {}, {} .java files); {} ({} CPUs, {} MiB); {}",
        report.suite,
        report.corpus.size,
        report.corpus.repo,
        report
            .corpus
            .commit
            .get(..12)
            .unwrap_or(&report.corpus.commit),
        report.corpus.java_files,
        report.machine.cpu_model,
        report.machine.logical_cpus,
        report
            .machine
            .ram_mib
            .map_or("?".to_string(), |m| m.to_string()),
        report.machine.os,
    );
    for m in &report.metrics {
        if m.better != report::Better::Info {
            let spread = m
                .spread_pct
                .map_or(String::new(), |s| format!(", spread {s:.1}%"));
            println!(
                "  {:<58} {:>12.3} {} ({}{spread})",
                m.name, m.value, m.unit, m.stat
            );
        }
    }
    for note in &report.notes {
        println!("  note: {note}");
    }
}

fn read_report(path: &str) -> Result<Report> {
    let text = std::fs::read_to_string(path).context(format!("read {path}"))?;
    serde_json::from_str(&text).context(format!("parse {path}"))
}

fn cmd_compare(p: Parsed) -> Result<()> {
    p.only(&["band"])?;
    let (Some(a), Some(b)) = (p.positional.first(), p.positional.get(1)) else {
        return Err(BenchError::new("compare needs two report files"));
    };
    let band = p.number::<f64>("band")?.unwrap_or(DEFAULT_BAND_PCT);
    let (ra, rb) = (read_report(a)?, read_report(b)?);
    let deltas = report::compare(&ra, &rb, band);
    let outside = deltas.iter().filter(|d| !d.within_band).count();
    for d in &deltas {
        println!(
            "{:<58} {:>12.3} -> {:>12.3} {} {:+.1}% {}",
            d.name,
            d.a,
            d.b,
            d.unit,
            d.change_pct,
            if d.within_band { "ok" } else { "OUTSIDE" }
        );
    }
    println!(
        "{} metric(s) compared, {outside} outside the {band}% band",
        deltas.len()
    );
    if outside > 0 && p.switch("strict") {
        return Err(BenchError::new(format!(
            "{outside} metric(s) outside the band"
        )));
    }
    Ok(())
}

fn cmd_gate(p: Parsed) -> Result<()> {
    p.only(&["base"])?;
    let history: Vec<Report> = p
        .flag("base")
        .context("gate needs --base with the runner class's last reports")?
        .split(',')
        .map(read_report)
        .collect::<Result<_>>()?;
    let (new, rerun) = match p.positional.as_slice() {
        [new] => (read_report(new)?, None),
        [new, rerun] => (read_report(new)?, Some(read_report(rerun)?)),
        _ => {
            return Err(BenchError::new(
                "gate needs a report, and at most one rerun",
            ));
        }
    };
    let found = gate::compare(&history, &new, rerun.as_ref(), gate::THRESHOLD_PCT)?;
    print_regressions(&found.regressions);
    if found.is_clean() {
        println!("no metric more than {}% worse", gate::THRESHOLD_PCT);
        return Ok(());
    }
    for name in &found.missing {
        println!("{name}: no value, and the history tracks it");
    }
    Err(BenchError::new(format!(
        "{} metric(s) more than {}% worse{}, {} missing",
        found.regressions.len(),
        gate::THRESHOLD_PCT,
        if rerun.is_some() {
            " in both runs"
        } else {
            " (run the suite again and pass both)"
        },
        found.missing.len()
    )))
}

fn cmd_precision(p: Parsed) -> Result<()> {
    p.only(&["pins"])?;
    let pins = p.flag("pins").context("precision needs --pins FILE")?;
    let figures = p
        .positional
        .first()
        .context("precision needs the figures' file")?;
    let read = |path: &str| std::fs::read_to_string(path).context(format!("read {path}"));
    let judged = precision::judge(
        &serde_json::from_str(&read(pins)?).context(format!("parse {pins}"))?,
        &serde_json::from_str(&read(figures)?).context(format!("parse {figures}"))?,
    )?;
    for line in &judged.failures {
        println!("::error title=precision::{line}");
    }
    for line in &judged.rises {
        println!(
            "::warning title=precision (better)::move the pin in {pins} in the same commit: {line}"
        );
    }
    for line in &judged.within {
        println!("precision: worse, within its allowance: {line}");
    }
    if judged.failures.is_empty() {
        println!("precision: no figure worse than its pin by more than its allowance");
        return Ok(());
    }
    Err(BenchError::new(format!(
        "precision: {} figure(s) worse than pinned (doc/bench/README.md, \"When `precision` is red\")",
        judged.failures.len()
    )))
}

fn cmd_parse(p: Parsed) -> Result<()> {
    p.only(&["threads", "upto"])?;
    let root = p
        .positional
        .first()
        .context("parse needs a root directory")?;
    let upto = p
        .flag("upto")
        .map_or(Ok(Stage::Extract), Stage::from_name)?;
    let threads = p.number::<usize>("threads")?.unwrap_or(1).max(1);
    let result = e1::run(&e1::Options {
        root: PathBuf::from(root),
        threads,
        upto,
    })?;
    println!(
        "{}",
        serde_json::to_string(&result).context("encode the result")?
    );
    Ok(())
}

fn cmd_queries(p: Parsed) -> Result<()> {
    p.only(&["count", "seed"])?;
    let root = p
        .positional
        .first()
        .context("queries needs a root directory")?;
    let picked = queries::pick(
        &PathBuf::from(root),
        p.number::<usize>("count")?.unwrap_or(20),
        p.number::<u64>("seed")?.unwrap_or(1),
    )?;
    println!(
        "{}",
        serde_json::to_string_pretty(&picked).context("encode the queries")?
    );
    Ok(())
}

fn cmd_fanout(p: Parsed) -> Result<()> {
    p.only(&["count"])?;
    let root = PathBuf::from(
        p.positional
            .first()
            .context("fanout needs a root directory")?,
    );
    let picked = incremental::widely_used(&root, p.number::<usize>("count")?.unwrap_or(3))?;
    let rows: Vec<serde_json::Value> = picked
        .iter()
        .enumerate()
        .map(|(i, w)| {
            serde_json::json!({
                "slot": format!("k{i:02}"),
                "type": w.fqn,
                "importers": w.importers,
                "dependants": w.dependants.len(),
                "mentions": w.mentions,
            })
        })
        .collect();
    println!(
        "{}",
        serde_json::to_string_pretty(&rows).context("encode the types")?
    );
    Ok(())
}

fn cmd_load(p: Parsed) -> Result<()> {
    p.only(&[])?;
    let step = p.positional.first().context("load needs a step's name")?;
    if !rows::is_step(step) {
        return Err(BenchError::new(format!("step {step:?} is not [a-z0-9-]+")));
    }
    let now = load::read(step);
    if now.is_idle() != Some(true) {
        let busy = now
            .busy_cpus()
            .map_or("not known".to_string(), |n| format!("{n:.1}"));
        eprintln!("jfl-bench: this machine is not idle before {step} (CPUs busy: {busy})");
    }
    println!(
        "{}",
        serde_json::to_string(&now).context("encode the load")?
    );
    Ok(())
}

fn cmd_rows(p: Parsed) -> Result<()> {
    p.only(&["date", "cold", "repo-root"])?;
    let dir = PathBuf::from(p.positional.first().context("rows needs a directory")?);
    let date = p.flag("date").context("rows needs --date YYYY-MM-DD")?;
    if date.len() != 10 || !date.chars().all(|c| c.is_ascii_digit() || c == '-') {
        return Err(BenchError::new(format!(
            "--date {date:?} is not YYYY-MM-DD"
        )));
    }
    let cold = match p.flag("cold").unwrap_or("no") {
        "no" => rows::Cold::NotAsked,
        "purge" => rows::Cold::Purge,
        "refused" => rows::Cold::Refused,
        other => {
            return Err(BenchError::new(format!(
                "--cold {other:?}: no, purge or refused"
            )));
        }
    };
    let repo_root = PathBuf::from(p.flag("repo-root").unwrap_or("."));
    let facts = machine::collect(&repo_root, &repo_root, &[]);
    let text = rows::render(
        &rows::Runs::read(&dir, cold)?,
        &rows::Host {
            facts: &facts,
            date,
        },
    );
    let path = dir.join("rows.md");
    std::fs::write(&path, &text).context(format!("write {}", path.display()))?;
    print!("{text}");
    println!("wrote {}", path.display());
    Ok(())
}

fn cmd_machine(p: Parsed) -> Result<()> {
    p.only(&["corpus-path", "repo-root"])?;
    let repo_root = PathBuf::from(p.flag("repo-root").unwrap_or("."));
    let corpus = PathBuf::from(p.flag("corpus-path").unwrap_or("."));
    let facts = machine::collect(&repo_root, &corpus, &["hyperfine", "rg", "git"]);
    println!(
        "{}",
        serde_json::to_string_pretty(&facts).context("encode the machine")?
    );
    Ok(())
}

fn cmd_sample(p: Parsed) -> Result<()> {
    p.only(&[])?;
    let out = std::env::temp_dir().join(format!("jfl-bench-sample-{}.out", std::process::id()));
    let sampled = sampler::run(&p.after_dashes, &out);
    let _ = std::fs::remove_file(&out);
    let s = sampled?;
    println!(
        "{}",
        serde_json::json!({
            "wall_ms": s.wall_ms,
            "exit_code": s.exit_code,
            "peak_kib": s.peak_kib,
            "steady_kib": s.steady_kib,
            "samples": s.samples,
            "stdout_bytes": s.stdout.len(),
        })
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::tests::report as report_of;

    /// The verdict on a run of `value` after `stored`, as `gate-run` takes it.
    fn verdict_after(stored: &[f64], value: f64) -> gate::Verdict {
        let run = |v: f64| {
            report_of(vec![
                report::Metric::single(
                    "s/small/i".into(),
                    "instructions",
                    report::Better::Smaller,
                    v,
                )
                .gating(),
            ])
        };
        let history: Vec<Report> = stored.iter().map(|v| run(*v)).collect();
        let recent = history.len().saturating_sub(BASELINE_RUNS);
        gate::judge(&history[recent..], &run(value), gate::THRESHOLD_PCT, || {
            Ok(run(value))
        })
        .unwrap()
    }

    #[test]
    fn should_take_an_accepted_regression_as_the_baseline_when_it_was_stored_three_times() {
        // given: seven stored runs, then the accepted level's (doc/bench/README.md, "When
        // `bench-gate` is red")
        let stored = |accepted: usize| [vec![100.0; 7], vec![120.0; accepted]].concat();
        // when
        let after_two = verdict_after(&stored(2), 120.0);
        let after_three = verdict_after(&stored(3), 120.0);
        let slower_again = verdict_after(&stored(3), 133.0);
        // then: and the gate still holds the new level
        assert!(matches!(after_two, gate::Verdict::Failed(_)));
        assert_eq!(after_three, gate::Verdict::Pass);
        assert!(matches!(slower_again, gate::Verdict::Failed(_)));
    }

    #[test]
    fn should_fail_only_in_mode_block_when_a_run_did_not_pass() {
        // given
        let slow = || gate::Regression {
            name: "s/small/i".to_string(),
            unit: "instructions".to_string(),
            base: 1.0,
            runs: vec![1.2, 1.2],
            worse_pct: 20.0,
        };
        let failing = [
            Ok(gate::Verdict::Failed(gate::Comparison {
                regressions: vec![slow()],
                missing: vec!["s/small/gone".to_string()],
            })),
            Ok(gate::Verdict::NoBaseline),
            Err(BenchError::new("gate: a debug build measures nothing")),
        ];
        let passing = [
            Ok(gate::Verdict::Pass),
            Ok(gate::Verdict::Cleared(vec![slow()])),
        ];
        let both = conclusion("s", failing[0].clone(), 5, false).unwrap();
        assert!(
            both.contains("1 metric(s)") && both.contains("s/small/gone"),
            "{both}"
        );
        for judged in failing {
            // when
            let reported = conclusion("s", judged.clone(), 5, false).unwrap();
            let blocked = conclusion("s", judged, 5, true);
            // then
            assert!(reported.starts_with("::warning "), "{reported}");
            assert!(blocked.is_err(), "{blocked:?}");
        }
        for judged in passing {
            // when
            let ended = [false, true].map(|block| conclusion("s", judged.clone(), 5, block));
            // then
            assert!(
                ended
                    .iter()
                    .all(|e| e.as_ref().is_ok_and(|t| !t.starts_with("::"))),
                "{ended:?}"
            );
        }
    }
}
