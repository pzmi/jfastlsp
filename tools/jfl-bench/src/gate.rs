//! The comparison `bench-gate` fails on (ADR 0031, plan §1.7, ver §10): a run against the history
//! of its own runner class, a regression counted only when a second run shows it again.
//!
//! - The baseline is the median, per metric, of the history's last reports, so one slow or fast
//!   run in it moves nothing.
//! - A metric regresses when it is worse than its baseline, in its own direction ([`Better`]), by
//!   more than the threshold. With no second run every regression stands, which tells the caller to
//!   run the suite again; with one, only a metric that regresses in both.
//! - What cannot be compared is refused, never passed: another machine class (CPU model or count),
//!   another suite, corpus or commit, a debug build, or a metric any report of the history tracks
//!   that the new run lacks.
//!
//! It decides nothing about where it runs: `just bench` never calls it, and `bench.yml` (BENCH-04)
//! will, on one fixed runner class.
//!
//! Pinned by: this module's tests and `tests/cli.rs`.

use crate::error::{BenchError, Result};
use crate::report::{Better, Metric, Report};
use crate::stats;

/// The threshold of plan §1.7, in percent.
pub const THRESHOLD_PCT: f64 = 10.0;

/// A metric worse than its baseline by more than the threshold, in every run given.
#[derive(Debug, Clone, PartialEq)]
pub struct Regression {
    /// The series.
    pub name: String,
    /// Its unit.
    pub unit: String,
    /// The baseline: the history's median.
    pub base: f64,
    /// Each run's value: the run, then the rerun when there is one.
    pub runs: Vec<f64>,
    /// How much worse the mildest of `runs` is, in percent of the baseline.
    pub worse_pct: f64,
}

/// How much worse `value` is than `base` in the direction `better`, in percent; negative when it
/// improved. A baseline of zero has no percentage: any worsening is infinite.
fn worse_pct(better: Better, base: f64, value: f64) -> f64 {
    let worse = match better {
        Better::Smaller => value - base,
        Better::Larger => base - value,
        Better::Info => return 0.0,
    };
    if base == 0.0 {
        return if worse > 0.0 { f64::INFINITY } else { 0.0 };
    }
    worse / base.abs() * 100.0
}

/// Why `run` is not comparable with `base`, if it is not.
fn mismatch(base: &Report, run: &Report) -> Option<String> {
    let class = |r: &Report| format!("{} x{}", r.machine.cpu_model, r.machine.logical_cpus);
    let subject = |r: &Report| format!("{} on {} at {}", r.suite, r.corpus.size, r.corpus.commit);
    if class(base) != class(run) {
        return Some(format!(
            "another runner class: {} against {}",
            class(run),
            class(base)
        ));
    }
    if subject(base) != subject(run) {
        return Some(format!(
            "another subject: {} against {}",
            subject(run),
            subject(base)
        ));
    }
    (base.build.debug_assertions || run.build.debug_assertions)
        .then(|| "a debug build measures nothing".to_string())
}

fn metric<'a>(report: &'a Report, name: &str) -> Option<&'a Metric> {
    report.metrics.iter().find(|m| m.name == name)
}

/// The regressions of `run`, and of `rerun` when given, against `history` (module documentation).
/// A metric that is new in `run` has no baseline and is not judged.
pub fn regressions(
    history: &[Report],
    run: &Report,
    rerun: Option<&Report>,
    threshold_pct: f64,
) -> Result<Vec<Regression>> {
    let Some(newest) = history.last() else {
        return Err(BenchError::new("gate: no baseline to compare with"));
    };
    let runs: Vec<&Report> = core::iter::once(run).chain(rerun).collect();
    for other in history.iter().chain(runs.iter().copied()) {
        if let Some(why) = mismatch(newest, other) {
            return Err(BenchError::new(format!("gate: {why}")));
        }
    }
    let mut out = Vec::new();
    // Every metric any report of the history tracks, once: one the newest lost is still owed.
    let mut tracked_metrics: Vec<&Metric> = Vec::new();
    for m in history.iter().rev().flat_map(|r| &r.metrics) {
        if m.better != Better::Info && !tracked_metrics.iter().any(|t| t.name == m.name) {
            tracked_metrics.push(m);
        }
    }
    for tracked in tracked_metrics {
        let past: Vec<f64> = history
            .iter()
            .filter_map(|r| metric(r, &tracked.name))
            .map(|m| m.value)
            .collect();
        let base = stats::median(&past);
        let values: Option<Vec<f64>> = runs
            .iter()
            .map(|r| metric(r, &tracked.name).map(|m| m.value))
            .collect();
        let Some(values) = values else {
            return Err(BenchError::new(format!(
                "gate: the run has no {}, which the history tracks",
                tracked.name
            )));
        };
        if values.iter().any(|v| !v.is_finite()) || !base.is_finite() {
            return Err(BenchError::new(format!(
                "gate: {} is not a number",
                tracked.name
            )));
        }
        let mildest = values
            .iter()
            .map(|v| worse_pct(tracked.better, base, *v))
            .fold(f64::INFINITY, f64::min);
        if mildest > threshold_pct {
            out.push(Regression {
                name: tracked.name.clone(),
                unit: tracked.unit.clone(),
                base,
                runs: values,
                worse_pct: mildest,
            });
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::tests::report;

    /// A run whose time and throughput are `factor` times slower than 100 ms and 100 files/s.
    fn run(factor: f64) -> Report {
        report(vec![
            Metric::single("t".into(), "ms", Better::Smaller, 100.0 * factor),
            Metric::single("rate".into(), "files/s", Better::Larger, 100.0 / factor),
            Metric::single("files".into(), "count", Better::Info, 100.0 * factor),
        ])
    }

    fn names(found: &[Regression]) -> Vec<&str> {
        found.iter().map(|r| r.name.as_str()).collect()
    }

    #[test]
    fn should_fail_a_planted_20_percent_regression_when_it_reproduces() {
        // given: a history within 5 % of itself
        let history = [run(1.0), run(0.95), run(1.05)];
        // when
        let alert = regressions(&history, &run(1.2), None, THRESHOLD_PCT).unwrap();
        let again = regressions(&history, &run(1.2), Some(&run(1.18)), THRESHOLD_PCT).unwrap();
        // then: the time and the throughput, never the count
        assert_eq!(names(&alert), ["t", "rate"]);
        assert_eq!(names(&again), ["t", "rate"]);
        assert!((again[0].worse_pct - 18.0).abs() < 1e-9, "{again:?}");
    }

    #[test]
    fn should_pass_a_slow_run_when_the_rerun_is_within_the_threshold() {
        // given
        let history = [run(1.0)];
        // when
        let alert = regressions(&history, &run(1.5), None, THRESHOLD_PCT).unwrap();
        let again = regressions(&history, &run(1.5), Some(&run(1.04)), THRESHOLD_PCT).unwrap();
        // then
        assert_eq!(alert.len(), 2);
        assert_eq!(again, []);
    }

    #[test]
    fn should_pass_every_run_when_its_noise_is_within_10_percent_of_the_history() {
        // given: runs spread over ±9 % around 100
        let history: Vec<Report> = [0.92, 1.0, 1.07].map(run).into();
        // when
        let found: Vec<Regression> = [0.5, 0.91, 0.96, 1.0, 1.05, 1.09]
            .iter()
            .flat_map(|f| regressions(&history, &run(*f), None, THRESHOLD_PCT).unwrap())
            .collect();
        // then: an improvement of any size passes too
        assert_eq!(found, []);
    }

    #[test]
    fn should_keep_its_baseline_when_one_run_of_the_history_was_slow() {
        // given
        let history = [run(1.0), run(1.01), run(3.0)];
        // when
        let found = regressions(&history, &run(1.2), Some(&run(1.2)), THRESHOLD_PCT).unwrap();
        // then
        assert_eq!(found.len(), 2);
    }

    #[test]
    fn should_refuse_to_compare_when_the_runs_are_not_of_one_series() {
        // given
        let base = run(1.0);
        let mut other_class = run(1.0);
        other_class.machine.cpu_model = "Another CPU".into();
        let mut other_corpus = run(1.0);
        other_corpus.corpus.commit = "0".repeat(40);
        let mut debug = run(1.0);
        debug.build.debug_assertions = true;
        let mut dropped = run(1.0);
        dropped.metrics.remove(0);
        let mut nan = run(1.0);
        nan.metrics[0].value = f64::NAN;
        // when
        let refused = [other_class, other_corpus, debug, dropped, nan]
            .map(|r| regressions(core::slice::from_ref(&base), &r, None, THRESHOLD_PCT).is_err());
        let empty = regressions(&[], &base, None, THRESHOLD_PCT).is_err();
        // then
        assert_eq!(refused, [true; 5]);
        assert!(empty);
    }

    #[test]
    fn should_name_the_lost_metric_when_only_older_reports_track_it() {
        // given: the newest report of the history lost `t`, and so did the run
        let mut lost = run(1.0);
        lost.metrics.remove(0);
        let history = [run(1.0), lost.clone()];
        // when
        let refused = regressions(&history, &lost, None, THRESHOLD_PCT);
        // then
        let why = refused.unwrap_err().to_string();
        assert!(why.contains("the run has no t,"), "{why}");
    }
}
