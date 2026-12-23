//! Plan §1.7's rows on one machine (BENCH-08): what `just bench-rows` measured in a directory, each row
//! against its budget or "not measured" with the reason.
//!
//! It measures nothing itself: it reads the suites' reports, the view service's `row:` lines
//! (`crates/jfl-composition/benches/view_service.rs`) and the load before each step. Four rules:
//!
//! - **Only a step that ran to its end counts**, and only an answer that holds something: a step that failed, a
//!   run of fewer opens, a view that was not complete or a request that never found anything measures nothing.
//! - **A figure is held only to the row it is a figure of.** Where a suite asks for less than the row
//!   says, the verdict says "in part" and what was asked. The physical footprint is never held to the RSS
//!   budget.
//! - **A cold figure needs a sign that the cache was empty:** the process read at least the sources'
//!   bytes from the disk (Linux), or emptying the cache freed at least as many (macOS). Else the row is
//!   not measured.
//! - **The text can be published.** It holds figures, the machine's model and system, and this module's
//!   own words: no note, path, disk or name from a report reaches it.
//!
//! Pinned by: this module's tests.

use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

use serde::Deserialize;

use crate::darwin;
use crate::error::{Context, Result};
use crate::load::Load;
use crate::machine::Machine;
use crate::report::Report;
use crate::stats;

/// Bytes in the MB of plan §1.7's budgets, over a MiB's.
const MB_PER_MIB: f64 = 1.048_576;

/// The view service opened once: a `row:` line of its bench.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Open {
    /// `cold` (empty store, file cache emptied), `warm` (empty store) or `reopen` (filled store).
    pub open: String,
    /// Whether the view was whole and fresh at the end.
    pub complete: bool,
    /// To the first answer.
    pub first_ms: f64,
    /// To the whole view published: the full index.
    pub whole_ms: f64,
    /// The size of the checkout's `.java` files.
    pub java_bytes: u64,
    /// What the process read from the disk until then, where the system says.
    pub disk_read_bytes: Option<u64>,
    /// `vm_stat` before the file cache was emptied and after (macOS).
    pub vm_stat: Option<[String; 2]>,
}

impl Open {
    /// Whether something shows that the sources were not in memory when it began.
    fn was_cold(&self) -> bool {
        let gone = match (&self.vm_stat, self.disk_read_bytes) {
            (Some([before, after]), _) => {
                let held = darwin::parse_vm_stat_file_backed;
                held(before)
                    .zip(held(after))
                    .map(|(b, a)| b.saturating_sub(a))
            }
            (None, read) => read,
        };
        gone.is_some_and(|bytes| bytes >= self.java_bytes)
    }
}

/// How many opens of each kind but `warm` the view service's bench makes.
const OPENS: usize = 3;

/// The `row:` lines of a view service log.
pub fn parse_opens(log: &str) -> Result<Vec<Open>> {
    log.lines()
        .filter_map(|l| l.trim_start().strip_prefix("row: "))
        .map(|json| serde_json::from_str(json).context("a `row:` line"))
        .collect()
}

/// Whether `name` can name a step: it is printed in the text.
pub fn is_step(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// What was measured.
#[derive(Debug, Clone, Default)]
pub struct Runs {
    /// Each suite's report by its file's stem, `jfl-lsp-medium`.
    pub reports: BTreeMap<String, Report>,
    /// Each corpus size's opens.
    pub opens: BTreeMap<String, Vec<Open>>,
    /// The machine before each step.
    pub loads: Vec<Load>,
    /// The steps that failed: what they left is not read.
    pub failed: Vec<String>,
    /// Whether the cold rows were measured.
    pub cold: Cold,
}

/// What became of the wish for a cold file cache.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Cold {
    /// Nobody asked for it.
    #[default]
    NotAsked,
    /// Asked for, and `sudo` was refused.
    Refused,
    /// Asked for and allowed.
    Purge,
}

/// The reports a run of `just bench-rows` leaves, by the step that writes each.
const REPORTS: [&str; 6] = [
    "jfl-lsp-medium",
    "jfl-lsp-large",
    "jfl-worktrees-medium",
    "jfl-memory-large",
    "rows-files-medium",
    "rows-files-large",
];

impl Runs {
    /// What the steps that ended well left in `dir`.
    pub fn read(dir: &Path, cold: Cold) -> Result<Self> {
        let text = |name: &str| std::fs::read_to_string(dir.join(name)).ok();
        let mut runs = Self {
            cold,
            failed: text("failed")
                .unwrap_or_default()
                .lines()
                .filter(|l| is_step(l))
                .map(str::to_string)
                .collect(),
            ..Self::default()
        };
        for stem in REPORTS {
            if let Some(json) = text(&format!("{stem}.json"))
                && !runs.has_failed(stem)
            {
                let report = serde_json::from_str(&json).context(format!("parse {stem}.json"))?;
                runs.reports.insert(stem.to_string(), report);
            }
        }
        for size in ["medium", "large"] {
            let mut opens = Vec::new();
            for step in ["views", "views-cold"].map(|s| format!("{s}-{size}")) {
                if let Some(log) = text(&format!("{step}.log"))
                    && !runs.has_failed(&step)
                {
                    opens.extend(parse_opens(&log)?);
                }
            }
            runs.opens.insert(size.to_string(), opens);
        }
        for line in text("load.jsonl").unwrap_or_default().lines() {
            runs.loads
                .push(serde_json::from_str(line).context("parse load.jsonl")?);
        }
        Ok(runs)
    }

    fn has_failed(&self, step: &str) -> bool {
        self.failed.iter().any(|f| f == step)
    }

    /// Why `step` left nothing.
    fn nothing_from(&self, step: &str) -> String {
        if self.has_failed(step) {
            format!("the step {step} failed")
        } else {
            format!("the step {step} did not run")
        }
    }

    /// The figure `name` of the report of step `stem` (without its suite and size), or why there is none.
    fn metric(&self, stem: &str, tail: &str) -> Taken {
        let report = self
            .reports
            .get(stem)
            .ok_or_else(|| self.nothing_from(stem))?;
        let m = report
            .metrics
            .iter()
            .find(|m| m.name.splitn(3, '/').nth(2) == Some(tail))
            .ok_or_else(|| format!("the report of {stem} has no such figure"))?;
        let scale = if m.unit == "MiB" { MB_PER_MIB } else { 1.0 };
        // Without a spread the runs are not repetitions of one measurement.
        let repeated: &[f64] = m.spread_pct.map_or(&[], |_| m.runs.as_slice());
        Ok(Figure::scaled(m.value, repeated, scale))
    }

    /// The opens `kind` of `size`, or why they do not count.
    fn opens(&self, size: &str, kind: &str) -> std::result::Result<Vec<&Open>, String> {
        let step = if kind == "cold" {
            match self.cold {
                Cold::NotAsked => {
                    return Err(
                        "the file cache was not emptied; `just bench-rows purge` asks for that"
                            .into(),
                    );
                }
                Cold::Refused => {
                    return Err("sudo was refused, so the file cache was not emptied".into());
                }
                Cold::Purge => format!("views-cold-{size}"),
            }
        } else {
            format!("views-{size}")
        };
        let opens: Vec<&Open> = self
            .opens
            .get(size)
            .into_iter()
            .flatten()
            .filter(|o| o.open == kind)
            .collect();
        let wanted = if kind == "warm" { 1 } else { OPENS };
        if opens.is_empty() {
            Err(self.nothing_from(&step))
        } else if opens.len() != wanted {
            Err(format!("{} of {wanted} opens ended", opens.len()))
        } else if !opens.iter().all(|o| o.complete) {
            Err("a view was not complete at the end".into())
        } else if kind == "cold" && !opens.iter().all(|o| o.was_cold()) {
            Err("nothing shows that the file cache was empty when it began".into())
        } else {
            Ok(opens)
        }
    }
}

/// A figure, or why there is none.
type Taken = std::result::Result<Figure, String>;

/// A value and, where it was repeated, the range of its repetitions.
#[derive(Debug, Clone, PartialEq)]
struct Figure {
    value: f64,
    low: f64,
    high: f64,
    runs: usize,
}

impl Figure {
    fn scaled(value: f64, runs: &[f64], scale: f64) -> Self {
        let value = value * scale;
        Self {
            value,
            low: runs.iter().fold(value, |a, r| a.min(r * scale)),
            high: runs.iter().fold(value, |a, r| a.max(r * scale)),
            runs: runs.len().max(1),
        }
    }

    /// The median of `of` over `opens`.
    fn over(opens: &[&Open], of: fn(&Open) -> f64) -> Self {
        let runs: Vec<f64> = opens.iter().map(|o| of(o)).collect();
        Self::scaled(stats::median(&runs), &runs, 1.0)
    }

    fn text(&self, unit: &str) -> String {
        let number = |v: f64| {
            if v >= 100.0 {
                format!("{v:.0}")
            } else {
                format!("{v:.1}")
            }
        };
        let value = number(self.value);
        if self.runs > 1 {
            let (low, high) = (number(self.low), number(self.high));
            format!("{value} {unit} (median of {}, {low} to {high})", self.runs)
        } else {
            format!("{value} {unit} (1 run)")
        }
    }
}

/// What a budget is written in. A figure is in milliseconds or MB.
#[derive(Debug, Clone, Copy)]
enum Unit {
    Ms,
    S,
    Mb,
}

/// One budget of plan §1.7: its text and its limit are the same value.
#[derive(Debug, Clone, Copy)]
struct Bound {
    /// `p50`, `p95`, `max` or nothing.
    stat: &'static str,
    /// `<` rather than `≤`.
    below: bool,
    value: f64,
    unit: Unit,
}

impl Bound {
    /// As the plan writes it: `p95 ≤ 5 ms`.
    fn text(self) -> String {
        let sign = if self.below { "<" } else { "≤" };
        let unit = match self.unit {
            Unit::Ms => "ms",
            Unit::S => "s",
            Unit::Mb => "MB",
        };
        let text = format!("{} {sign} {} {unit}", self.stat, self.value);
        text.trim_start().to_string()
    }

    /// The unit of the figures held to it.
    fn figure_unit(self) -> &'static str {
        match self.unit {
            Unit::Ms | Unit::S => "ms",
            Unit::Mb => "MB",
        }
    }

    fn exceeded_by(self, figure: f64) -> bool {
        let limit = match self.unit {
            Unit::Ms | Unit::Mb => self.value,
            Unit::S => self.value * 1e3,
        };
        if self.below {
            figure >= limit
        } else {
            figure > limit
        }
    }
}

const fn at_most(stat: &'static str, value: f64, unit: Unit) -> Bound {
    Bound {
        stat,
        below: false,
        value,
        unit,
    }
}

const fn below(stat: &'static str, value: f64, unit: Unit) -> Bound {
    Bound {
        stat,
        below: true,
        value,
        unit,
    }
}

/// Where a figure comes from.
#[derive(Debug)]
enum Source {
    /// A figure of a step's report, by its name after the suite and size.
    Metric(&'static str, &'static str),
    /// The same, of an operation whose answers must not all be empty (`<operation>/found`).
    Answer(&'static str, &'static str, &'static str),
    /// The whole index in the opens of this size and kind.
    Opens(&'static str, &'static str),
    /// The syntax tier's peak RSS: read while the daemon runs, or at its exit.
    PeakRss,
}

impl Source {
    fn take(&self, runs: &Runs) -> Taken {
        match self {
            Self::Opens(size, kind) => Ok(Figure::over(&runs.opens(size, kind)?, |o| o.whole_ms)),
            Self::PeakRss => {
                let step = "jfl-memory-large";
                runs.metric(step, "rss_peak")
                    .or_else(|_| runs.metric(step, "rss_peak_at_exit"))
            }
            Self::Metric(step, name) => runs.metric(step, name),
            Self::Answer(step, name, operation) => {
                if runs.metric(step, &format!("{operation}/found"))?.low < 1.0 {
                    return Err("the requests found nothing".into());
                }
                runs.metric(step, name)
            }
        }
    }
}

/// A row of plan §1.7's table.
struct Row {
    name: &'static str,
    /// Its budgets, each with the figures held to it and what each is.
    bounds: &'static [(Bound, &'static [(&'static str, Source)])],
    /// What was asked, where that is less than the row says; or, with no figure, why.
    note: Option<&'static str>,
}

use Source::{Answer, Metric, Opens, PeakRss};
use Unit::{Mb, Ms, S};

/// Plan §1.7's table, in its order.
///
/// Pinned by: `tests::should_hold_every_row_of_the_plan_to_its_own_budgets_when_listed`.
const ROWS: &[Row] = &[
    Row {
        name: "Full syntax index, cold (large)",
        bounds: &[(
            at_most("", 13.0, S),
            &[("whole index", Opens("large", "cold"))],
        )],
        note: None,
    },
    Row {
        name: "Full syntax index, cold (medium)",
        bounds: &[(
            at_most("", 2.5, S),
            &[("whole index", Opens("medium", "cold"))],
        )],
        note: None,
    },
    Row {
        name: "Parse and declaration extract per file",
        bounds: &[
            (
                at_most("p95", 5.0, Ms),
                &[
                    (
                        "medium p95",
                        Metric("rows-files-medium", "t4/extract/file_p95_ms"),
                    ),
                    (
                        "large p95",
                        Metric("rows-files-large", "t4/extract/file_p95_ms"),
                    ),
                ],
            ),
            (
                at_most("max", 200.0, Ms),
                &[
                    (
                        "medium max",
                        Metric("rows-files-medium", "t4/extract/file_max_ms"),
                    ),
                    (
                        "large max",
                        Metric("rows-files-large", "t4/extract/file_max_ms"),
                    ),
                ],
            ),
        ],
        note: Some("medium and large, not the corpus with the 1.6 MB file"),
    },
    Row {
        name: "Unchanged-file check: warm re-hash (large)",
        bounds: &[(
            at_most("", 0.2, S),
            &[(
                "walk and hash",
                Metric("rows-files-large", "t4/hash/total_ms"),
            )],
        )],
        note: None,
    },
    Row {
        name: "Peak RSS of the syntax tier (large)",
        bounds: &[(at_most("", 250.0, Mb), &[("the whole daemon", PeakRss)])],
        note: None,
    },
    Row {
        name: "Marginal extra worktree at a nearby commit (medium)",
        bounds: &[
            (
                below("", 50.0, Mb),
                &[(
                    "RSS each, of 10",
                    Metric("jfl-worktrees-medium", "rss_per_worktree/10"),
                )],
            ),
            (
                below("", 2.0, S),
                &[("whole index", Metric("jfl-worktrees-medium", "whole"))],
            ),
        ],
        note: Some("at the same commit, where no file differs: the least it can cost"),
    },
    Row {
        name: "`initialize` against a warm daemon",
        bounds: &[(
            below("", 200.0, Ms),
            &[("medium", Metric("jfl-lsp-medium", "initialize_warm_ms"))],
        )],
        note: None,
    },
    Row {
        name: "Definition and hover, warm (medium)",
        bounds: &[
            (
                below("p50", 20.0, Ms),
                &[
                    (
                        "definition p50",
                        Answer("jfl-lsp-medium", "definition/p50", "definition"),
                    ),
                    ("hover p50", Answer("jfl-lsp-medium", "hover/p50", "hover")),
                ],
            ),
            (
                below("p95", 50.0, Ms),
                &[
                    (
                        "definition p95",
                        Answer("jfl-lsp-medium", "definition/p95", "definition"),
                    ),
                    ("hover p95", Answer("jfl-lsp-medium", "hover/p95", "hover")),
                ],
            ),
        ],
        note: None,
    },
    Row {
        name: "References, warm, a widely used method (medium)",
        bounds: &[
            (
                below("p50", 100.0, Ms),
                &[(
                    "p50",
                    Answer("jfl-lsp-medium", "references/p50", "references"),
                )],
            ),
            (
                below("p95", 300.0, Ms),
                &[(
                    "p95",
                    Answer("jfl-lsp-medium", "references/p95", "references"),
                )],
            ),
        ],
        note: Some("at uses of types picked by seed, not of a widely used method"),
    },
    Row {
        name: "Symbol prefix query, warm (large)",
        bounds: &[(
            below("p95", 50.0, Ms),
            &[("p95", Answer("jfl-lsp-large", "symbol/p95", "symbol"))],
        )],
        note: Some("whole type names, not shorter prefixes"),
    },
    Row {
        name: "First useful answer on a fresh worktree (medium)",
        bounds: &[(
            below("", 2.0, S),
            &[(
                "from the process's start, files in memory",
                Answer("jfl-lsp-medium", "first_definition_ms", "first_definition"),
            )],
        )],
        note: None,
    },
    Row {
        name: "Warm reopen of an indexed worktree (large)",
        bounds: &[(
            below("", 1.0, S),
            &[("whole view", Opens("large", "reopen"))],
        )],
        note: None,
    },
    Row {
        name: "Freshness lag of a disk edit (medium)",
        bounds: &[(
            below("p95", 100.0, Ms),
            &[
                (
                    "in the edited file, p95",
                    Metric("jfl-worktrees-medium", "freshness/edited_file/p95"),
                ),
                (
                    "from another file, p95",
                    Metric("jfl-worktrees-medium", "freshness/other_file/p95"),
                ),
            ],
        )],
        note: None,
    },
    Row {
        name: "Branch switch or rebase (medium, lombok)",
        bounds: &[(below("", 2.0, S), &[])],
        note: Some("only its syntax-tier proxies have a suite (`incremental`)"),
    },
    Row {
        name: "Change to a widely used type (medium, lombok)",
        bounds: &[(below("p95", 1.0, S), &[])],
        note: Some("dependants are not re-resolved yet (lane SEM)"),
    },
    Row {
        name: "References postings update after an edit (medium), per file",
        bounds: &[(below("p95", 50.0, Ms), &[])],
        note: Some("no suite times it alone"),
    },
    Row {
        name: "Single-file semantic diagnostics",
        bounds: &[(below("p95", 3.0, S), &[])],
        note: Some("not built yet (lane SEM)"),
    },
];

/// What `purge` leaves open: no call without `unsafe` says what one process read.
const MACHINE_WIDE: &str =
    "the file cache shrank by the sources' size, which does not show that the sources left it";

/// The row as a line of the table.
fn line(row: &Row, runs: &Runs) -> String {
    let (mut figures, mut missing) = (Vec::new(), None);
    let (mut over, mut crossed, mut machine_wide) = (false, false, false);
    for (bound, sources) in row.bounds {
        for (label, source) in *sources {
            match source.take(runs) {
                Ok(f) => {
                    over |= bound.exceeded_by(f.value);
                    crossed |= bound.exceeded_by(f.high);
                    figures.push(format!("{label}: {}", f.text(bound.figure_unit())));
                }
                Err(why) => missing = missing.or(Some(why)),
            }
            if let Opens(size, "cold") = source {
                let opens = runs.opens.get(*size).into_iter().flatten();
                machine_wide |= opens.into_iter().any(|o| o.vm_stat.is_some());
            }
        }
    }
    // Over beats a missing figure: none could take it back.
    let mut verdict = match (over, missing) {
        (true, _) => "**over**".to_string(),
        (false, Some(why)) => format!("not measured: {why}"),
        (false, None) if figures.is_empty() => "not measured".to_string(),
        (false, None) if crossed => "within, but not in every run".to_string(),
        (false, None) => "within".to_string(),
    };
    let note = row.note.or(machine_wide.then_some(MACHINE_WIDE));
    if let Some(note) = note.filter(|_| !verdict.contains(": ")) {
        let _ = write!(verdict, ": {note}");
        if row.note.is_some() && !figures.is_empty() {
            verdict = verdict.replacen(": ", ", in part: ", 1);
        }
    }
    let budget: Vec<String> = row.bounds.iter().map(|(b, _)| b.text()).collect();
    let figures = if figures.is_empty() {
        "–".to_string()
    } else {
        figures.join("; ")
    };
    format!(
        "| {} | {} | {figures} | {verdict} |",
        row.name,
        budget.join(", ")
    )
}

/// The machine a text is about.
pub struct Host<'a> {
    /// Its facts; only the model, memory, system and this repository's commit are printed.
    pub facts: &'a Machine,
    /// The day, `YYYY-MM-DD`.
    pub date: &'a str,
}

/// What a machine that was busy, on battery or saving power makes of its figures.
const VOID: &str = "these figures do not count";

fn idle_line(loads: &[Load]) -> String {
    let busy: Vec<String> = loads
        .iter()
        .filter(|l| l.is_idle() == Some(false))
        .map(|l| format!("{} ({:.1})", l.step, l.busy_cpus().unwrap_or_default()))
        .collect();
    let silent = loads.iter().filter(|l| l.is_idle().is_none()).count();
    if !busy.is_empty() {
        format!("**NO: {VOID}.** CPUs busy before {}", busy.join(", "))
    } else if silent > 0 || loads.is_empty() {
        format!(
            "**not known**: {silent} of {} checks gave no answer",
            loads.len()
        )
    } else {
        let most = loads.iter().filter_map(Load::busy_cpus).fold(0.0, f64::max);
        format!(
            "yes, at each of {} checks (at most {most:.1} CPUs busy)",
            loads.len()
        )
    }
}

fn power_line(loads: &[Load]) -> String {
    let any =
        |of: fn(&Load) -> Option<bool>, value: bool| loads.iter().any(|l| of(l) == Some(value));
    let source = if any(|l| l.mains, false) {
        format!("**battery, at least once: {VOID}**")
    } else if any(|l| l.mains, true) {
        "mains".to_string()
    } else {
        "source not known".to_string()
    };
    let saving = if any(|l| l.low_power, true) {
        format!("**Low Power Mode on, at least once: {VOID}**")
    } else if any(|l| l.low_power, false) {
        "Low Power Mode off".to_string()
    } else {
        "power saving not known".to_string()
    };
    format!("{source}; {saving}")
}

/// Figures of large that no row asks for, each under its own name.
fn beside(runs: &Runs) -> String {
    let memory = |name: &str| runs.metric("jfl-memory-large", name);
    let opens = |kind: &str, of: fn(&Open) -> f64| {
        runs.opens("large", kind)
            .map(|opens| Figure::over(&opens, of))
    };
    [
        (
            "Full index, files in memory",
            "ms",
            opens("warm", |o| o.whole_ms),
        ),
        (
            "First answer, file cache emptied",
            "ms",
            opens("cold", |o| o.first_ms),
        ),
        ("Resident set once indexed", "MB", memory("rss")),
        (
            "Peak resident set, read once indexed",
            "MB",
            memory("rss_peak"),
        ),
        (
            "Peak resident set over the daemon's life",
            "MB",
            memory("rss_peak_at_exit"),
        ),
        (
            "Peak physical footprint over the daemon's life (macOS's own measure, not RSS)",
            "MB",
            memory("footprint_peak_at_exit"),
        ),
    ]
    .into_iter()
    .filter_map(|(what, unit, figure)| Some(format!("- {what}: {}\n", figure.ok()?.text(unit))))
    .collect()
}

/// The rows as Markdown.
pub fn render(runs: &Runs, host: &Host<'_>) -> String {
    let m = host.facts;
    let ram = m.ram_mib.map_or("memory not known".to_string(), |mib| {
        format!("{:.0} GiB", mib as f64 / 1024.0)
    });
    let commit = m.commit.get(..12).unwrap_or(&m.commit);
    let dirty = if m.dirty {
        ", with uncommitted changes"
    } else {
        ""
    };
    let failed = if runs.failed.is_empty() {
        String::new()
    } else {
        format!(
            "- **Failed steps, not measured:** {}\n",
            runs.failed.join(", ")
        )
    };
    let rows: String = ROWS.iter().map(|row| line(row, runs) + "\n").collect();
    let beside = beside(runs);
    let beside = if beside.is_empty() {
        beside
    } else {
        format!("\nBeside the rows, on large:\n\n{beside}")
    };
    format!(
        "# Plan §1.7 on one machine, {}\n\n\
         - **Machine:** {}, {} CPUs, {ram}, {} ({}, {})\n\
         - **jfastlsp:** {commit}{dirty}\n\
         - **Idle:** {}\n\
         - **Power:** {}\n\
         {failed}\n\
         | Row | Budget | Measured | Verdict |\n|:--|:--|:--|:--|\n\
         {rows}{beside}\n\
         A median is held to the budget. How each figure is taken, and what it leaves out: \
         `doc/bench/README.md`, \"The rows on one machine\".\n",
        host.date,
        m.cpu_model,
        m.logical_cpus,
        m.os,
        m.kernel,
        m.arch,
        idle_line(&runs.loads),
        power_line(&runs.loads),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::tests::report;
    use crate::report::{Better, Metric as Measured};

    const MIB: u64 = 1024 * 1024;

    fn open(kind: &str, whole_ms: f64, read: Option<u64>) -> Open {
        Open {
            open: kind.to_string(),
            complete: true,
            first_ms: 100.0,
            whole_ms,
            java_bytes: 300 * MIB,
            disk_read_bytes: read,
            vm_stat: None,
        }
    }

    fn load(step: &str, idle: Option<f64>) -> Load {
        Load {
            step: step.to_string(),
            idle_pct: idle,
            cpus: 10,
            mains: Some(true),
            low_power: Some(false),
        }
    }

    fn with(stem: &str, metrics: Vec<Measured>) -> Runs {
        Runs {
            reports: BTreeMap::from([(stem.to_string(), report(metrics))]),
            ..Runs::default()
        }
    }

    fn sessions(name: &str, unit: &str, values: Vec<f64>) -> Measured {
        Measured::median_of(name.to_string(), unit, Better::Smaller, values)
    }

    fn text(runs: &Runs) -> String {
        let facts = report(Vec::new()).machine;
        render(
            runs,
            &Host {
                facts: &facts,
                date: "2026-12-23",
            },
        )
    }

    fn row(text: &str, name: &str) -> String {
        text.lines()
            .find(|l| l.starts_with(&format!("| {name}")))
            .unwrap()
            .to_string()
    }

    fn cold(runs: &Runs) -> String {
        row(&text(runs), "Full syntax index, cold (large)")
    }

    fn cold_opens(opens: Vec<Open>) -> Runs {
        Runs {
            opens: BTreeMap::from([("large".to_string(), opens)]),
            cold: Cold::Purge,
            ..Runs::default()
        }
    }

    #[test]
    fn should_hold_every_row_of_the_plan_to_its_own_budgets_when_listed() {
        // given: the budget column of plan §1.7's table
        let plan = include_str!("../../../doc/plan.md");
        let budgets: Vec<&str> = plan
            .lines()
            .skip_while(|l| !l.starts_with("| Metric (corpus) | Budget |"))
            .skip(2)
            .take_while(|l| l.starts_with('|'))
            .map(|l| l.split('|').nth(2).unwrap())
            .collect();
        // when
        // then: as many rows, in the same order; every budget as the plan writes it, and none left out
        assert_eq!(budgets.len(), ROWS.len());
        for (budget, row) in budgets.iter().zip(ROWS) {
            for (bound, sources) in row.bounds {
                assert!(
                    budget.contains(&bound.text()),
                    "{}: {}",
                    row.name,
                    bound.text()
                );
                for (label, source) in *sources {
                    if let Metric(_, name) | Answer(_, name, _) = source {
                        assert!(name.contains(bound.stat), "{}: {label} is {name}", row.name);
                    }
                }
            }
            let theirs = budget.matches(['<', '≤']).count();
            assert_eq!(theirs, row.bounds.len(), "{}", row.name);
        }
    }

    #[test]
    fn should_enforce_the_limit_it_prints_when_a_figure_is_just_over_it() {
        // given
        let cases = [
            (at_most("", 13.0, S), "≤ 13 s", 13_000.0, 13_000.1),
            (below("p95", 50.0, Ms), "p95 < 50 ms", 49.9, 50.0),
            (at_most("", 250.0, Mb), "≤ 250 MB", 250.0, 250.1),
        ];
        // when
        // then
        for (bound, text, within, over) in cases {
            assert_eq!(bound.text(), text);
            assert!(
                !bound.exceeded_by(within) && bound.exceeded_by(over),
                "{text}"
            );
        }
    }

    #[test]
    fn should_say_not_measured_with_a_reason_when_nothing_ran() {
        // given
        // when
        let text = text(&Runs::default());
        // then
        let rows: Vec<&str> = text
            .lines()
            .filter(|l| l.starts_with("| "))
            .skip(1)
            .collect();
        assert_eq!(rows.len(), ROWS.len());
        assert!(
            rows.iter().all(|r| r.contains("| – | not measured: ")),
            "{text}"
        );
    }

    #[test]
    fn should_say_not_measured_when_only_half_of_a_row_is() {
        // given
        let half = |value| {
            let name = "jfl-worktrees/medium/whole";
            with(
                "jfl-worktrees-medium",
                vec![sessions(name, "ms", vec![value])],
            )
        };
        // when
        let within = row(&text(&half(900.0)), "Marginal");
        let over = row(&text(&half(2_000.0)), "Marginal");
        // then: the half is shown, and only a figure that is over needs no other
        assert!(within.contains("whole index: 900 ms"), "{within}");
        assert!(
            within.contains("not measured: the report of jfl-worktrees-medium has no such figure")
        );
        assert!(
            over.contains("**over**, in part: at the same commit"),
            "{over}"
        );
    }

    #[test]
    fn should_measure_nothing_when_the_answers_were_empty() {
        // given: three sessions, one of which found nothing
        let found =
            |name: &str, values| sessions(&format!("jfl-lsp/medium/{name}/found"), "count", values);
        let runs = |values: Vec<f64>| {
            with(
                "jfl-lsp-medium",
                vec![
                    sessions("jfl-lsp/medium/first_definition_ms", "ms", vec![5.0]),
                    found("first_definition", values),
                ],
            )
        };
        // when
        // then
        let first = |values| row(&text(&runs(values)), "First useful answer");
        assert!(first(vec![1.0, 1.0, 0.0]).contains("not measured: the requests found nothing"));
        assert!(first(vec![1.0, 1.0, 1.0]).ends_with("| within |"));
    }

    #[test]
    fn should_hold_the_median_and_show_the_range_when_sessions_repeat() {
        // given
        let name = "jfl-lsp/medium/initialize_warm_ms";
        let initialize = |values| {
            let runs = with("jfl-lsp-medium", vec![sessions(name, "ms", values)]);
            row(&text(&runs), "`initialize`")
        };
        // when
        let within = initialize(vec![150.0, 260.0, 160.0]);
        let over = initialize(vec![200.0, 260.0, 160.0]);
        // then
        assert!(
            within.contains("160 ms (median of 3, 150 to 260)"),
            "{within}"
        );
        assert!(
            within.ends_with("within, but not in every run |"),
            "{within}"
        );
        assert!(over.ends_with("**over** |"), "{over}");
    }

    #[test]
    fn should_never_hold_the_footprint_to_the_rss_budget_when_it_is_all_there_is() {
        // given
        let runs = |metrics| with("jfl-memory-large", metrics);
        let footprint = sessions(
            "jfl-memory/large/footprint_peak_at_exit",
            "MiB",
            vec![100.0],
        );
        let peak = sessions("jfl-memory/large/rss_peak_at_exit", "MiB", vec![240.0]);
        // when
        let alone = text(&runs(vec![footprint.clone()]));
        let both = text(&runs(vec![footprint, peak]));
        // then: 240 MiB is 252 MB
        assert!(row(&alone, "Peak RSS").contains("not measured"));
        assert!(alone.contains("(macOS's own measure, not RSS): 105 MB"));
        let both = row(&both, "Peak RSS");
        assert!(
            both.contains("the whole daemon: 252 MB") && both.contains("**over**"),
            "{both}"
        );
    }

    #[test]
    fn should_give_no_cold_figure_when_nothing_shows_the_cache_was_empty() {
        // given
        let vm_stat = |pages: u64| {
            format!(
                "Mach Virtual Memory Statistics: (page size of 16384 bytes)\nFile-backed pages: {pages}.\n"
            )
        };
        let mac = |after: u64| Open {
            vm_stat: Some([vm_stat(40_000), vm_stat(after)]),
            ..open("cold", 9_000.0, None)
        };
        let good = open("cold", 9_000.0, Some(320 * MIB));
        // when
        // then: 19,200 pages of 16 KiB are 300 MiB
        assert!(cold(&cold_opens(vec![good.clone(); 3])).ends_with("| within |"));
        let on_mac = cold(&cold_opens(vec![mac(20_000); 3]));
        assert!(
            on_mac.contains("| within: the file cache shrank"),
            "{on_mac}"
        );
        for unproven in [
            mac(21_000),
            open("cold", 9_000.0, None),
            open("cold", 9_000.0, Some(5)),
        ] {
            let runs = cold_opens(vec![good.clone(), good.clone(), unproven]);
            let line = cold(&runs);
            assert!(line.contains("| – | not measured: nothing shows"), "{line}");
            assert!(!text(&runs).contains("First answer, file cache emptied"));
        }
    }

    #[test]
    fn should_give_no_cold_figure_when_the_opens_were_not_asked_for_whole_or_all_there() {
        // given
        let good = open("cold", 9_000.0, Some(320 * MIB));
        let partial = Open {
            complete: false,
            ..good.clone()
        };
        let with_cold = |cold| Runs {
            cold,
            ..cold_opens(vec![good.clone(); 3])
        };
        // when
        // then
        assert!(cold(&cold_opens(vec![good.clone()])).contains("not measured: 1 of 3 opens ended"));
        assert!(
            cold(&cold_opens(vec![good.clone(), good.clone(), partial]))
                .contains("not measured: a view was not complete")
        );
        assert!(
            cold(&cold_opens(vec![open("warm", 9.0, Some(320 * MIB))])).contains("did not run")
        );
        assert!(cold(&with_cold(Cold::NotAsked)).contains("not measured: the file cache was not"));
        assert!(cold(&with_cold(Cold::Refused)).contains("not measured: sudo was refused"));
    }

    #[test]
    fn should_read_nothing_of_a_step_when_it_failed() {
        // given: a cold step that printed all it had to and then failed, and one that did not
        let dir = std::env::temp_dir().join(format!("jfl-bench-rows-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let log = |kind: &str| {
            format!(
                "bench-views: /x\n    row: {{\"open\":\"{kind}\",\"complete\":true,\"first_ms\":1.5,\"whole_ms\":2.5,\"java_bytes\":7,\"disk_read_bytes\":8,\"vm_stat\":null}}\n"
            )
            .repeat(3)
        };
        let put = |name: &str, text: &str| std::fs::write(dir.join(name), text).unwrap();
        put("views-cold-medium.log", &log("cold"));
        put("views-cold-large.log", &log("cold"));
        put("failed", "views-cold-medium\n/Users/someone\n");
        // when
        let text = text(&Runs::read(&dir, Cold::Purge).unwrap());
        // then
        assert!(cold(&Runs::read(&dir, Cold::Purge).unwrap()).ends_with("| within |"));
        let medium = row(&text, "Full syntax index, cold (medium)");
        assert!(
            medium.contains("| – | not measured: the step views-cold-medium failed"),
            "{medium}"
        );
        assert!(
            text.contains("**Failed steps, not measured:** views-cold-medium\n"),
            "{text}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn should_say_so_first_when_the_machine_was_busy_or_on_battery() {
        // given
        let on = |loads| Runs {
            loads,
            ..Runs::default()
        };
        let battery = Load {
            mains: Some(false),
            low_power: Some(true),
            ..load("b", Some(99.0))
        };
        // when
        let busy = text(&on(vec![
            load("a", Some(97.0)),
            load("views-large", Some(91.0)),
        ]));
        let unknown = text(&on(vec![load("a", Some(97.0)), load("b", None)]));
        let idle = text(&on(vec![load("a", Some(97.0)), load("b", Some(99.0))]));
        let battery = text(&on(vec![battery]));
        // then
        assert!(
            busy.contains(
                "**NO: these figures do not count.** CPUs busy before views-large (0.9)\n"
            ),
            "{busy}"
        );
        assert!(unknown.contains("**not known**: 1 of 2"), "{unknown}");
        assert!(
            idle.contains("yes, at each of 2 checks (at most 0.3 CPUs busy)"),
            "{idle}"
        );
        assert!(battery.contains("**battery, at least once: these figures do not count**"));
        assert!(
            battery.contains("**Low Power Mode on, at least once: these figures do not count**")
        );
        assert!(text(&Runs::default()).contains("**not known**"));
    }

    #[test]
    fn should_print_nothing_personal_when_a_report_holds_paths_and_names() {
        // given
        let mut told = report(vec![sessions(
            "jfl-lsp/medium/initialize_warm_ms",
            "ms",
            vec![5.0, 6.0],
        )]);
        told.notes = vec!["/Users/someone/secret".to_string()];
        told.corpus.repo = "someone".to_string();
        told.machine.disk = Some(crate::machine::Disk {
            filesystem: "//someone@host/share".to_string(),
            size_gib: 1,
        });
        let runs = Runs {
            reports: BTreeMap::from([("jfl-lsp-medium".to_string(), told.clone())]),
            ..Runs::default()
        };
        // when
        let text = render(
            &runs,
            &Host {
                facts: &told.machine,
                date: "2026-12-23",
            },
        );
        // then
        assert!(text.contains("5.5 ms"), "{text}");
        assert!(
            !text.contains("someone") && !text.contains("/Users"),
            "{text}"
        );
        assert!(!is_step("/Users/someone") && !is_step("") && is_step("jfl-lsp-medium"));
    }

    #[test]
    fn should_read_only_the_row_lines_when_a_log_has_others() {
        // given
        let log = "bench-views: /x\n    row: {\"open\":\"cold\",\"complete\":true,\"first_ms\":1.5,\"whole_ms\":2.5,\"java_bytes\":7,\"disk_read_bytes\":8,\"vm_stat\":null}\n  rescan\n";
        // when
        let opens = parse_opens(log).unwrap();
        // then
        assert_eq!(opens.len(), 1);
        assert!(opens[0].was_cold());
        assert!(parse_opens("row: {}\n").is_err());
    }
}
