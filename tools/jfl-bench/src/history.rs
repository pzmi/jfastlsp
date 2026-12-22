//! The stored history of one runner class (ADR 0031): what github-action-benchmark keeps in the
//! `gh-pages` branch, `dev/bench/data.js`.
//!
//! One series per class, named as the class: the action adds one array to one series a run, so
//! what gates and what is only reported are stored together, a gating metric marked in its `extra`
//! (`report::GATES`). [`collect`] turns a run's reports into that array; [`baseline`] reads the
//! marked metrics of the last runs back for `gate`.
//!
//! An entry counts for a run only when it was measured on the same corpus commit (its `extra` names
//! it, `report::subject`), so a moved pin starts a new baseline and the chart goes on.
//!
//! Pinned by: this module's tests.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;

use crate::error::{BenchError, Context, Result};
use crate::report::{Better, GATES, HistoryEntry, Metric, Report, history_entries, subject};

/// What the action puts before the JSON (`SCRIPT_PREFIX` of its `write.ts`).
const PREFIX: &str = "window.BENCHMARK_DATA =";

#[derive(Deserialize)]
struct Data {
    entries: BTreeMap<String, Vec<Stored>>,
}

/// One stored run: the action's other fields (commit, date, tool) are not read.
#[derive(Deserialize)]
struct Stored {
    benches: Vec<HistoryEntry>,
}

/// The last `last` stored runs that measured `run`'s suite on `run`'s corpus commit, oldest first,
/// as reports of `run`'s class whose metrics are the stored gating ones.
pub fn baseline(data_js: &str, class: &str, run: &Report, last: usize) -> Result<Vec<Report>> {
    let json = data_js
        .trim_start()
        .strip_prefix(PREFIX)
        .context("the history is not github-action-benchmark's data.js")?;
    let mut data: Data = serde_json::from_str(json).context("parse the history")?;
    let ours = format!("{}/{}/", run.suite, run.corpus.size);
    let corpus = subject(&run.corpus);
    let mut found: Vec<Report> = data
        .entries
        .remove(class)
        .unwrap_or_default()
        .into_iter()
        .map(|stored| {
            stored
                .benches
                .into_iter()
                .filter(|b| {
                    let says = |what: &str| {
                        let extra = b.extra.as_deref().unwrap_or_default();
                        extra.split("; ").any(|part| part == what)
                    };
                    b.name.starts_with(&ours) && says(&corpus) && says(GATES)
                })
                .map(|b| Metric::single(b.name, &b.unit, Better::Smaller, b.value).gating())
                .collect::<Vec<Metric>>()
        })
        .filter(|metrics| !metrics.is_empty())
        .map(|metrics| Report {
            metrics,
            ..run.clone()
        })
        .collect();
    Ok(found.split_off(found.len().saturating_sub(last)))
}

/// Writes `history.json` in `dir`, the action's `customSmallerIsBetter` array of every metric of
/// `reports`. A planted or debug report is refused, and so is a metric that improves upward: the
/// action keeps one direction per series.
pub fn collect(reports: &[Report], dir: &Path) -> Result<()> {
    let mut array = Vec::new();
    for r in reports {
        if r.planted || r.build.debug_assertions {
            return Err(BenchError::new(format!(
                "{}: a planted or debug run is never stored",
                r.suite
            )));
        }
        if let Some(m) = r.metrics.iter().find(|m| m.better == Better::Larger) {
            return Err(BenchError::new(format!(
                "{}: the history holds metrics that improve downward",
                m.name
            )));
        }
        array.extend(history_entries(r, Better::Smaller));
    }
    if array.is_empty() {
        return Err(BenchError::new("nothing to store"));
    }
    std::fs::create_dir_all(dir).context(format!("create {}", dir.display()))?;
    let text = serde_json::to_string_pretty(&array).context("encode the history array")?;
    std::fs::write(dir.join("history.json"), text + "\n").context("write history.json")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::tests::report;

    const CLASS: &str = "hosted x64";

    fn run(value: f64) -> Report {
        report(vec![
            Metric::single(
                "rg-floor/small/i".into(),
                "instructions",
                Better::Smaller,
                value,
            )
            .gating(),
            Metric::single("rg-floor/small/t".into(), "ms", Better::Smaller, value),
            Metric::single("rg-floor/small/n".into(), "count", Better::Info, value),
        ])
    }

    /// `data.js` as the action writes it, with `runs` in the class's gate series.
    fn data_js(runs: &[Report]) -> String {
        let stored: Vec<serde_json::Value> = runs
            .iter()
            .map(|r| {
                serde_json::json!({"commit": {"id": "c"}, "date": 1, "tool": "customSmallerIsBetter",
                    "benches": history_entries(r, Better::Smaller)})
            })
            .collect();
        let data = serde_json::json!({"lastUpdate": 1, "repoUrl": "u",
            "entries": {CLASS: stored, "another": [{"benches": []}]}});
        format!("window.BENCHMARK_DATA = {data}")
    }

    fn values(found: &[Report]) -> Vec<f64> {
        found.iter().map(|r| r.metrics[0].value).collect()
    }

    #[test]
    fn should_read_the_last_runs_of_the_class_when_the_history_holds_more() {
        // given
        let text = data_js(&[run(1.0), run(2.0), run(3.0)]);
        // when
        let last = baseline(&text, CLASS, &run(9.0), 2).unwrap();
        let other = baseline(&text, "no such class", &run(9.0), 2).unwrap();
        // then: the gating metric only
        assert_eq!(values(&last), [2.0, 3.0]);
        assert_eq!(last[0].metrics.len(), 1);
        assert_eq!(other, []);
    }

    #[test]
    fn should_leave_out_a_stored_run_when_it_measured_another_corpus_or_suite() {
        // given: a run at another pin, and one of another suite
        let mut moved = run(1.0);
        moved.corpus.commit = "f".repeat(40);
        let mut other = run(2.0);
        other.metrics[0].name = "e1/small/i".into();
        let text = data_js(&[moved, other, run(3.0)]);
        // when
        let found = baseline(&text, CLASS, &run(9.0), 5).unwrap();
        // then
        assert_eq!(values(&found), [3.0]);
    }

    #[test]
    fn should_refuse_a_history_when_it_is_not_the_actions_file() {
        // given
        // when
        let found =
            ["", "{}", "window.BENCHMARK_DATA = {"].map(|t| baseline(t, CLASS, &run(1.0), 5));
        // then
        assert!(found.iter().all(Result::is_err));
    }

    #[test]
    fn should_store_every_metric_and_mark_the_gating_when_a_run_is_collected() {
        // given
        let dir = std::env::temp_dir().join(format!("jfl-bench-collect-{}", std::process::id()));
        // when
        collect(&[run(4.0)], &dir).unwrap();
        let text = std::fs::read_to_string(dir.join("history.json")).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        let stored: Vec<HistoryEntry> = serde_json::from_str(&text).unwrap();
        // then: the count is no measurement
        let marks: Vec<(&str, bool)> = stored
            .iter()
            .map(|e| {
                (
                    e.name.as_str(),
                    e.extra.as_deref().unwrap().ends_with("; gates"),
                )
            })
            .collect();
        assert_eq!(
            marks,
            [("rg-floor/small/i", true), ("rg-floor/small/t", false)]
        );
    }

    #[test]
    fn should_refuse_to_collect_when_the_run_was_planted() {
        // given
        let mut planted = run(4.0);
        planted.planted = true;
        // when
        let refused = collect(&[planted], Path::new("/nonexistent"));
        // then
        assert!(refused.unwrap_err().to_string().contains("never stored"));
    }
}
