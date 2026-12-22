//! The comparison `bench-gate` fails on (ADR 0031, plan §1.7, ver §10): a run against the history
//! of its own runner class, a regression counted only when a second run shows it again.
//!
//! - The baseline is the median, per metric, of the history's last reports, so one slow or fast
//!   run in it moves nothing.
//! - Only a metric marked `gates` is judged ([`Metric::gates`]): the others' spread from run to run
//!   is too wide for the threshold, and a gate that fails unchanged code is worse than none.
//! - A metric regresses when it is worse than its baseline, in its own direction ([`Better`]), by
//!   more than the threshold. With no second run every regression stands, which tells the caller to
//!   run the suite again; with one, only a metric that regresses in both.
//! - What cannot be compared is refused, never passed: another machine class (the class both
//!   reports name, else the CPU model; and the CPU count), another suite, corpus or commit, a debug
//!   build, or runs in which nothing gates. A metric any report of the history tracks and the new
//!   run lacks fails the comparison beside whatever regressed ([`Comparison`]).
//!
//! [`judge`] is the whole of it for one suite: compare, and measure again only on an alert. It
//! decides nothing about where it runs: `just bench` never calls it, and `bench.yml` does, on one
//! fixed runner class.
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
    let class = |r: &Report| {
        let named = r.machine.runner_class.as_ref();
        format!(
            "{} x{}",
            named.unwrap_or(&r.machine.cpu_model),
            r.machine.logical_cpus
        )
    };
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

/// What a comparison found.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Comparison {
    /// The metrics that regressed.
    pub regressions: Vec<Regression>,
    /// The metrics the history tracks and a run lacks, or holds as no number. Beside the
    /// regressions, never in their place: a renamed metric must not hide a slow one.
    pub missing: Vec<String>,
}

impl Comparison {
    /// Whether nothing regressed and nothing is missing.
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.regressions.is_empty() && self.missing.is_empty()
    }
}

/// `run`, and `rerun` when given, against `history` (module documentation). A metric that is new
/// in `run` has no baseline and is not judged.
pub fn compare(
    history: &[Report],
    run: &Report,
    rerun: Option<&Report>,
    threshold_pct: f64,
) -> Result<Comparison> {
    let Some(newest) = history.last() else {
        return Err(BenchError::new("gate: no baseline to compare with"));
    };
    let runs: Vec<&Report> = core::iter::once(run).chain(rerun).collect();
    for other in history.iter().chain(runs.iter().copied()) {
        if let Some(why) = mismatch(newest, other) {
            return Err(BenchError::new(format!("gate: {why}")));
        }
    }
    let tracked = tracked(history);
    if tracked.is_empty() {
        return Err(BenchError::new("gate: no metric of the history gates"));
    }
    let mut found = Comparison::default();
    for tracked in tracked {
        let base = baseline(history, &tracked.name);
        let values: Vec<f64> = runs
            .iter()
            .filter_map(|r| metric(r, &tracked.name).map(|m| m.value))
            .filter(|v| v.is_finite())
            .collect();
        if values.len() != runs.len() || !base.is_finite() {
            found.missing.push(tracked.name.clone());
            continue;
        }
        found
            .regressions
            .extend(regression(tracked, base, values, threshold_pct));
    }
    Ok(found)
}

/// Every gating metric any report of `history` tracks, once: one the newest lost is still owed.
fn tracked(history: &[Report]) -> Vec<&Metric> {
    let mut out: Vec<&Metric> = Vec::new();
    for m in history.iter().rev().flat_map(|r| &r.metrics) {
        if m.gates && m.better != Better::Info && !out.iter().any(|t| t.name == m.name) {
            out.push(m);
        }
    }
    out
}

/// The median of `name` over the reports of `history` that have it.
fn baseline(history: &[Report], name: &str) -> f64 {
    let past: Vec<f64> = history
        .iter()
        .filter_map(|r| metric(r, name))
        .map(|m| m.value)
        .collect();
    stats::median(&past)
}

/// `runs` of `tracked` against `base`: a regression when even the mildest is past the threshold.
fn regression(
    tracked: &Metric,
    base: f64,
    runs: Vec<f64>,
    threshold_pct: f64,
) -> Option<Regression> {
    let mildest = runs
        .iter()
        .map(|v| worse_pct(tracked.better, base, *v))
        .fold(f64::INFINITY, f64::min);
    (mildest > threshold_pct).then(|| Regression {
        name: tracked.name.clone(),
        unit: tracked.unit.clone(),
        base,
        runs,
        worse_pct: mildest,
    })
}

/// The metrics of `run` past the threshold against the best median of any `window` consecutive
/// reports of `history`: what many small steps add up to, each within the threshold of the moving
/// baseline. It fails nothing ([`judge`] does not call it): a regression accepted on purpose shows
/// here until the better runs have left `history`.
///
/// Pinned by: `gate::tests::should_show_the_creep_when_each_step_is_within_the_threshold`.
#[must_use]
pub fn creep(
    history: &[Report],
    run: &Report,
    window: usize,
    threshold_pct: f64,
) -> Vec<Regression> {
    tracked(history)
        .into_iter()
        .filter_map(|tracked| {
            let value = metric(run, &tracked.name)?.value;
            let best = history
                .windows(window.max(1))
                .filter(|w| w.iter().all(|r| metric(r, &tracked.name).is_some()))
                .map(|w| baseline(w, &tracked.name))
                .reduce(match tracked.better {
                    Better::Larger => f64::max,
                    Better::Smaller | Better::Info => f64::min,
                })?;
            regression(tracked, best, vec![value], threshold_pct)
        })
        .collect()
}

/// What the gate says of one suite's run.
#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    /// The history holds nothing to compare with.
    NoBaseline,
    /// No metric regressed and none is missing.
    Pass,
    /// These regressed, and none did again when the suite was measured a second time.
    Cleared(Vec<Regression>),
    /// What regressed in both runs, and what is missing.
    Failed(Comparison),
}

/// Compares `run` with `history`, and measures again with `rerun` only when a metric regressed.
///
/// Pinned by: `gate::tests::should_measure_again_only_on_an_alert_when_a_run_is_judged`.
pub fn judge(
    history: &[Report],
    run: &Report,
    threshold_pct: f64,
    rerun: impl FnOnce() -> Result<Report>,
) -> Result<Verdict> {
    if history.is_empty() {
        return Ok(Verdict::NoBaseline);
    }
    let first = compare(history, run, None, threshold_pct)?;
    if first.is_clean() {
        return Ok(Verdict::Pass);
    }
    if first.regressions.is_empty() {
        return Ok(Verdict::Failed(first));
    }
    let both = compare(history, run, Some(&rerun()?), threshold_pct)?;
    Ok(if both.is_clean() {
        Verdict::Cleared(first.regressions)
    } else {
        Verdict::Failed(both)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::tests::report;

    /// A run whose time and throughput are `factor` times slower than 100 ms and 100 files/s.
    fn run(factor: f64) -> Report {
        report(vec![
            Metric::single("t".into(), "ms", Better::Smaller, 100.0 * factor).gating(),
            Metric::single("rate".into(), "files/s", Better::Larger, 100.0 / factor).gating(),
            // Reported only: three times slower whenever the others are slower at all.
            Metric::single(
                "wall".into(),
                "ms",
                Better::Smaller,
                if factor > 1.0 { 300.0 } else { 100.0 },
            ),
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
        let alert = compare(&history, &run(1.2), None, THRESHOLD_PCT)
            .unwrap()
            .regressions;
        let again = compare(&history, &run(1.2), Some(&run(1.18)), THRESHOLD_PCT)
            .unwrap()
            .regressions;
        // then: the time and the throughput, never the count nor what does not gate
        assert_eq!(names(&alert), ["t", "rate"]);
        assert_eq!(names(&again), ["t", "rate"]);
        assert!((again[0].worse_pct - 18.0).abs() < 1e-9, "{again:?}");
    }

    #[test]
    fn should_pass_a_slow_run_when_the_rerun_is_within_the_threshold() {
        // given
        let history = [run(1.0)];
        // when
        let alert = compare(&history, &run(1.5), None, THRESHOLD_PCT)
            .unwrap()
            .regressions;
        let again = compare(&history, &run(1.5), Some(&run(1.04)), THRESHOLD_PCT).unwrap();
        // then
        assert_eq!(alert.len(), 2);
        assert!(again.is_clean(), "{again:?}");
    }

    #[test]
    fn should_pass_every_run_when_its_noise_is_within_10_percent_of_the_history() {
        // given: runs spread over ±9 % around 100
        let history: Vec<Report> = [0.92, 1.0, 1.07].map(run).into();
        // when
        let found: Vec<Regression> = [0.5, 0.91, 0.96, 1.0, 1.05, 1.09]
            .iter()
            .flat_map(|f| {
                compare(&history, &run(*f), None, THRESHOLD_PCT)
                    .unwrap()
                    .regressions
            })
            .collect();
        // then: an improvement of any size passes too
        assert_eq!(found, []);
    }

    #[test]
    fn should_keep_its_baseline_when_one_run_of_the_history_was_slow() {
        // given
        let history = [run(1.0), run(1.01), run(3.0)];
        // when
        let found = compare(&history, &run(1.2), Some(&run(1.2)), THRESHOLD_PCT)
            .unwrap()
            .regressions;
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
        // when
        let refused = [other_class, other_corpus, debug]
            .map(|r| compare(core::slice::from_ref(&base), &r, None, THRESHOLD_PCT).is_err());
        let empty = compare(&[], &base, None, THRESHOLD_PCT).is_err();
        // then
        assert_eq!(refused, [true; 3]);
        assert!(empty);
    }

    #[test]
    fn should_report_every_missing_metric_and_every_regression_when_a_run_has_both() {
        // given: a history that tracks two metrics more, which its newest report lost; and a run
        // without them, with a third that is no number, slow in what is left
        let mut old = run(1.0);
        for name in ["gone", "gone too", "nan"] {
            old.metrics
                .push(Metric::single(name.into(), "ms", Better::Smaller, 1.0).gating());
        }
        let history = [old, run(1.0)];
        let mut slow = run(1.2);
        slow.metrics
            .push(Metric::single("nan".into(), "ms", Better::Smaller, f64::NAN).gating());
        // when
        let first = compare(&history, &slow, None, THRESHOLD_PCT).unwrap();
        let judged = judge(&history, &slow, THRESHOLD_PCT, || Ok(slow.clone())).unwrap();
        // then
        assert_eq!(names(&first.regressions), ["t", "rate"]);
        assert_eq!(first.missing, ["gone", "gone too", "nan"]);
        assert!(
            matches!(judged, Verdict::Failed(c) if c.regressions.len() == 2 && c.missing.len() == 3)
        );
    }

    #[test]
    fn should_fail_without_a_second_run_when_a_metric_is_only_missing() {
        // given
        let mut lost = run(1.0);
        lost.metrics.remove(0);
        // when
        let judged = judge(&[run(1.0)], &lost, THRESHOLD_PCT, || {
            Err(BenchError::new("measured again"))
        });
        // then
        assert!(matches!(judged, Ok(Verdict::Failed(c)) if c.missing == ["t"]));
    }

    #[test]
    fn should_show_the_creep_when_each_step_is_within_the_threshold() {
        // given: nine runs, each 3 % slower than the last, after one lucky fast run
        let mut factors = vec![0.5];
        factors.extend((0..9).map(|i| 1.03_f64.powi(i)));
        let history: Vec<Report> = factors.iter().map(|f| run(*f)).collect();
        let next = run(1.03_f64.powi(9));
        // when
        let gate = compare(&history[5..], &next, None, THRESHOLD_PCT).unwrap();
        let crept = creep(&history, &next, 5, THRESHOLD_PCT);
        let short = creep(&history[7..], &next, 5, THRESHOLD_PCT);
        // then: 1.03^9 against the first window's median, 1.03, not against the lucky run
        assert!(gate.is_clean(), "{gate:?}");
        assert_eq!(names(&crept), ["t", "rate"]);
        assert!((crept[0].base - 103.0).abs() < 1e-9, "{crept:?}");
        assert_eq!(short, []);
    }

    #[test]
    fn should_measure_again_only_on_an_alert_when_a_run_is_judged() {
        // given
        let history = [run(1.0), run(1.01)];
        let reruns = core::cell::Cell::new(0_u32);
        let judged = |first: f64, second: f64| {
            judge(&history, &run(first), THRESHOLD_PCT, || {
                reruns.set(reruns.get().saturating_add(1));
                Ok(run(second))
            })
            .unwrap()
        };
        // when
        let calm = judged(1.02, 9.0);
        let after_calm = reruns.get();
        let once = judged(1.2, 1.0);
        let both = judged(1.2, 1.2);
        // then
        assert_eq!((calm, after_calm), (Verdict::Pass, 0));
        assert!(matches!(once, Verdict::Cleared(m) if names(&m) == ["t", "rate"]));
        assert!(matches!(both, Verdict::Failed(c) if names(&c.regressions) == ["t", "rate"]));
        assert_eq!(reruns.get(), 2);
    }

    #[test]
    fn should_say_there_is_no_baseline_when_the_history_is_empty() {
        // given
        // when
        let verdict = judge(&[], &run(9.0), THRESHOLD_PCT, || Ok(run(9.0)));
        // then
        assert_eq!(verdict, Ok(Verdict::NoBaseline));
    }

    #[test]
    fn should_compare_two_cpu_models_when_the_runs_name_one_runner_class() {
        // given: a hosted class hands out more than one CPU model, never another CPU count
        let on = |cpu: &str, cpus: u64, class: Option<&str>| {
            let mut r = run(1.0);
            r.machine.cpu_model = cpu.into();
            r.machine.logical_cpus = cpus;
            r.machine.runner_class = class.map(Into::into);
            r
        };
        let base = on("CPU A", 4, Some("hosted"));
        // when
        let compared = [
            on("CPU B", 4, Some("hosted")),
            on("CPU A", 4, Some("another")),
            on("CPU A", 2, Some("hosted")),
            on("CPU A", 4, None),
        ]
        .map(|r| compare(core::slice::from_ref(&base), &r, None, THRESHOLD_PCT).is_ok());
        // then
        assert_eq!(compared, [true, false, false, false]);
    }

    #[test]
    fn should_refuse_to_compare_when_nothing_gates() {
        // given: reports whose metrics are all reported only
        let mut silent = run(1.0);
        for m in &mut silent.metrics {
            m.gates = false;
        }
        // when
        let found = compare(core::slice::from_ref(&silent), &silent, None, THRESHOLD_PCT);
        // then
        assert!(found.is_err());
    }
}
