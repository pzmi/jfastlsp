//! What GitHub says of a candidate (FND-23, ADR 0050): `scripts/land.sh` pushes a merged commit to
//! a branch below `candidate/` and moves `main` to it only when this says `green`. The landing checkout's own
//! xtask judges, never the candidate's, so a commit cannot shorten the list of what must have run.
//!
//! The rule is an allowlist, by commit id: each workflow of [`WORKFLOWS`] has a run of this very commit,
//! started by a push to a branch below [`BRANCHES`] in this repository; the run's last attempt is complete and a
//! success; and so is every job of it but those named in [`Workflow::may_skip`]. A run that a dispatch or a
//! pull request started counts for nothing, whatever its result: one from a fork has the event
//! `pull_request`, and only who may push here can start a `push`. What is missing, skipped, cancelled or
//! unknown is never green.
//!
//! What this cannot see: a job of the right name whose steps do nothing. `ARCH-ci-lockstep` holds the steps
//! of `ci.yml`, `bench_workflow.rs` those of `bench.yml`, and review reads a change of either.
//!
//! GitHub is read by `gh api` (REST) alone, which holds the token; nothing here sees or prints it.
//!
//! Pinned by: the tests below (each state of a run, and the lists against the workflow files) and
//! tools/jfl-architecture/tests/land_scripts.rs (the command, against a stand-in for `gh`).

use std::process::{Command, Stdio};

use serde_json::Value;

/// `candidate verdict`'s exit code when a run is not over yet.
const WAIT: i32 = 3;
/// `candidate verdict`'s exit code when GitHub's answer could not be read; the caller may ask again.
const UNREADABLE: i32 = 4;

/// Where candidates are pushed. The branch has a number and serves one commit after another, so the commit id
/// alone says whose a run is.
const BRANCHES: &str = "candidate/";

/// A workflow that judges a candidate.
struct Workflow {
    /// Its file, as the API names it.
    path: &'static str,
    /// Jobs that must be there and be a success.
    needs: &'static [&'static str],
    /// Jobs that may be skipped: they run on `main` or by hand only.
    may_skip: &'static [&'static str],
    /// Whether a job that is in neither list is refused. `ci.yml`'s jobs are not listed here: `Required`
    /// needs each of them, and each must be a success all the same.
    closed: bool,
    /// The changes that start it (empty: any), as its `paths:` has them.
    paths: &'static [&'static str],
}

/// Every workflow that a push to a candidate branch starts.
const WORKFLOWS: [Workflow; 4] = [
    Workflow {
        path: ".github/workflows/ci.yml",
        needs: &["Required"],
        may_skip: &[],
        closed: false,
        paths: &[],
    },
    Workflow {
        path: ".github/workflows/bench.yml",
        needs: &[
            "Regression gate",
            "Precision against javac",
            "Precision with Lombok",
            "Complete lists on medium",
        ],
        may_skip: &[
            "Store the history",
            "Cold index",
            "jdtls on the medium corpus",
        ],
        closed: true,
        paths: &[],
    },
    Workflow {
        path: ".github/workflows/codeql.yml",
        needs: &["Analyze (rust)", "Analyze (actions)"],
        may_skip: &[],
        closed: true,
        paths: &[],
    },
    Workflow {
        path: ".github/workflows/jdk-names.yml",
        needs: &["The table against the JDK", "Class files against the JDK"],
        may_skip: &[],
        closed: true,
        paths: &[
            "crates/jfl-lang-java/jdk/**",
            "tools/jdk-names/**",
            "scripts/jdk-names-fetch.sh",
            ".github/workflows/jdk-names.yml",
        ],
    },
];

impl Workflow {
    /// Whether a push that changed `files` starts it.
    fn starts(&self, files: &[&str]) -> bool {
        self.paths.is_empty()
            || files.iter().any(|file| {
                self.paths.iter().any(|path| match path.strip_suffix("**") {
                    Some(dir) => file.starts_with(dir),
                    None => file == path,
                })
            })
    }
}

/// A workflow run, as the API lists it: its last attempt.
#[derive(Debug, Clone)]
struct Run {
    id: u64,
    path: String,
    status: String,
    conclusion: Option<String>,
    attempt: u64,
    jobs: Vec<Job>,
}

/// A job of a run's last attempt.
#[derive(Debug, Clone)]
struct Job {
    id: u64,
    name: String,
    /// `None` until it is over.
    conclusion: Option<String>,
    /// How many steps it has; a job that no runner took has none.
    steps: usize,
}

/// What the runs of a candidate come to.
#[derive(Debug, PartialEq, Eq)]
enum Verdict {
    /// Every expected run is complete and a success.
    Green,
    /// Not over yet, and nothing has failed.
    Wait(String),
    /// It may not land: why, and the jobs that failed.
    Refuse {
        why: Vec<String>,
        failed: Vec<(u64, String)>,
    },
}

/// A job that is over and stops the landing: failed, cancelled, timed out, or skipped where it may not be.
fn stops(job: &Job, workflow: &Workflow) -> bool {
    match job.conclusion.as_deref() {
        None | Some("success") => false,
        Some("skipped") => !workflow.may_skip.contains(&job.name.as_str()),
        Some(_) => true,
    }
}

/// Judges the runs that the push of a candidate started, whose commit changed `files`.
fn judge(runs: &[Run], files: &[&str]) -> Verdict {
    let mut why = Vec::new();
    let mut failed = Vec::new();
    let mut waiting = Vec::new();
    for run in runs {
        if !WORKFLOWS.iter().any(|w| w.path == run.path) {
            why.push(format!(
                "{} ran, which is no workflow that judges a candidate (tools/xtask/src/candidate.rs)",
                run.path
            ));
        }
    }
    for workflow in &WORKFLOWS {
        let own: Vec<&Run> = runs.iter().filter(|r| r.path == workflow.path).collect();
        if own.is_empty() && workflow.starts(files) {
            waiting.push(format!("{} has not started", workflow.path));
        }
        for run in own {
            judge_run(run, workflow, &mut why, &mut failed, &mut waiting);
        }
    }
    let jobs = || runs.iter().flat_map(|run| &run.jobs);
    if !failed.is_empty()
        && jobs().all(|job| {
            job.steps == 0
                && !matches!(
                    job.conclusion.as_deref(),
                    None | Some("success" | "skipped")
                )
        })
    {
        why.insert(
            0,
            "every job ended without a single step: that is GitHub's quota, spending limit or an outage, not the commit. Tell the owner once; `--local` lands without GitHub"
                .to_owned(),
        );
    }
    if !why.is_empty() {
        Verdict::Refuse { why, failed }
    } else if waiting.is_empty() {
        Verdict::Green
    } else {
        Verdict::Wait(waiting.join("; "))
    }
}

/// Adds what `run` of `workflow` says to the three lists.
fn judge_run(
    run: &Run,
    workflow: &Workflow,
    why: &mut Vec<String>,
    failed: &mut Vec<(u64, String)>,
    waiting: &mut Vec<String>,
) {
    let path = workflow.path;
    if run.attempt > 2 {
        why.push(format!(
            "{path} was run {} times; a red job is run again at most once (doc/sdlc.md §5)",
            run.attempt
        ));
    }
    for job in run.jobs.iter().filter(|job| stops(job, workflow)) {
        let ended = job.conclusion.as_deref().unwrap_or("nothing");
        why.push(format!("{path}: job `{}` ended `{ended}`", job.name));
        failed.push((job.id, job.name.clone()));
    }
    for job in &run.jobs {
        let name = job.name.as_str();
        if workflow.closed && !workflow.needs.contains(&name) && !workflow.may_skip.contains(&name)
        {
            why.push(format!("{path}: job `{name}` is not one that is expected"));
        }
    }
    if run.status != "completed" {
        waiting.push(format!("{path} is {}", run.status));
        return;
    }
    if run.conclusion.as_deref() != Some("success") {
        why.push(format!(
            "{path} ended `{}`",
            run.conclusion.as_deref().unwrap_or("nothing")
        ));
    }
    for needed in workflow.needs {
        if !run
            .jobs
            .iter()
            .any(|job| job.name == *needed && job.conclusion.as_deref() == Some("success"))
        {
            why.push(format!(
                "{path}: job `{needed}` is no success, or is missing"
            ));
        }
    }
    if let Some(job) = run.jobs.iter().find(|job| job.conclusion.is_none()) {
        why.push(format!("{path} is over, and its job `{}` is not", job.name));
    }
}

fn text<'a>(value: &'a Value, key: &str) -> Result<&'a str, String> {
    value
        .get(key)
        .and_then(Value::as_str)
        .ok_or_else(|| format!("GitHub's answer has no text `{key}`"))
}

fn number(value: &Value, key: &str) -> Result<u64, String> {
    value
        .get(key)
        .and_then(Value::as_u64)
        .ok_or_else(|| format!("GitHub's answer has no number `{key}`"))
}

/// The conclusion of a run or a job: `None` while it is `null`.
fn conclusion(value: &Value) -> Result<Option<String>, String> {
    match value.get("conclusion") {
        Some(Value::Null) => Ok(None),
        Some(Value::String(ended)) => Ok(Some(ended.clone())),
        _ => Err("GitHub's answer has no `conclusion`".to_owned()),
    }
}

/// The list `key` of `page`, which must be all of it: a second page would be a run that nobody looked at.
fn list<'a>(page: &'a Value, key: &str) -> Result<&'a [Value], String> {
    let items = page
        .get(key)
        .and_then(Value::as_array)
        .ok_or_else(|| format!("GitHub's answer has no list `{key}`"))?;
    let total = number(page, "total_count")?;
    if u64::try_from(items.len()).ok() != Some(total) {
        return Err(format!(
            "GitHub's answer holds {} of {total} `{key}`",
            items.len()
        ));
    }
    Ok(items)
}

/// The runs of `page` that the push of `sha` to a candidate branch in `repo` started, without their jobs.
fn pushed_runs(page: &Value, repo: &str, sha: &str) -> Result<Vec<Run>, String> {
    let mut runs = Vec::new();
    for item in list(page, "workflow_runs")? {
        let home = item
            .get("head_repository")
            .and_then(|r| r.get("full_name"))
            .and_then(Value::as_str);
        if text(item, "head_sha")? != sha
            || text(item, "event")? != "push"
            || !item
                .get("head_branch")
                .and_then(Value::as_str)
                .is_some_and(|branch| branch.starts_with(BRANCHES))
            || !home.is_some_and(|home| home.eq_ignore_ascii_case(repo))
        {
            continue;
        }
        runs.push(Run {
            id: number(item, "id")?,
            path: text(item, "path")?.to_owned(),
            status: text(item, "status")?.to_owned(),
            conclusion: conclusion(item)?,
            attempt: number(item, "run_attempt")?,
            jobs: Vec::new(),
        });
    }
    Ok(runs)
}

/// The jobs of `page`, each of which must be of `sha`.
fn jobs(page: &Value, sha: &str) -> Result<Vec<Job>, String> {
    let mut jobs = Vec::new();
    for item in list(page, "jobs")? {
        if text(item, "head_sha")? != sha {
            return Err("GitHub's answer holds a job of another commit".to_owned());
        }
        jobs.push(Job {
            id: number(item, "id")?,
            name: text(item, "name")?.to_owned(),
            conclusion: conclusion(item)?,
            steps: item
                .get("steps")
                .and_then(Value::as_array)
                .map_or(0, Vec::len),
        });
    }
    Ok(jobs)
}

/// One `GET` of GitHub's REST API.
fn get(path: &str) -> Result<Value, String> {
    let output = Command::new("gh")
        .args(["api", path])
        .env_remove("GH_DEBUG")
        .stdin(Stdio::null())
        .output()
        .map_err(|err| format!("cannot run gh: {err}"))?;
    if !output.status.success() {
        return Err(format!(
            "gh api {path}: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    serde_json::from_slice(&output.stdout).map_err(|err| format!("gh api {path}: {err}"))
}

/// The runs of the candidate `sha`, without their jobs.
fn read_runs(repo: &str, sha: &str) -> Result<Vec<Run>, String> {
    let page = get(&format!(
        "repos/{repo}/actions/runs?head_sha={sha}&per_page=100"
    ))?;
    pushed_runs(&page, repo, sha)
}

/// `candidate verdict REPO SHA FILES`: 0 green, 1 refused, 3 not over yet, 4 not to be read. The words go to
/// stderr; stdout names each failed job, `<id> <name>`, for the caller to keep its log.
pub(crate) fn verdict(repo: &str, sha: &str, changed: &str) -> i32 {
    let read = || -> Result<Vec<Run>, String> {
        let mut runs = read_runs(repo, sha)?;
        for run in &mut runs {
            let page = get(&format!(
                "repos/{repo}/actions/runs/{}/jobs?per_page=100",
                run.id
            ))?;
            run.jobs = jobs(&page, sha)?;
        }
        Ok(runs)
    };
    let files: Vec<&str> = changed.lines().collect();
    match read().map(|runs| judge(&runs, &files)) {
        Ok(Verdict::Green) => {
            eprintln!("candidate: {sha} is green in every workflow");
            0
        }
        Ok(Verdict::Wait(what)) => {
            eprintln!("candidate: waiting: {what}");
            WAIT
        }
        Ok(Verdict::Refuse { why, failed }) => {
            for reason in why {
                eprintln!("candidate: {reason}");
            }
            for (id, name) in failed {
                println!("{id} {name}");
            }
            1
        }
        Err(problem) => {
            eprintln!("candidate: {problem}");
            UNREADABLE
        }
    }
}

/// `candidate unfinished REPO SHA`: the ids of the candidate's runs that are not over, one per line.
pub(crate) fn unfinished(repo: &str, sha: &str) -> i32 {
    match read_runs(repo, sha) {
        Ok(runs) => {
            for run in runs.iter().filter(|run| run.status != "completed") {
                println!("{}", run.id);
            }
            0
        }
        Err(problem) => {
            eprintln!("candidate: {problem}");
            UNREADABLE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SHA: &str = "1111111111111111111111111111111111111111";
    const REPO: &str = "someone/jfastlsp";

    fn job(id: u64, name: &str, conclusion: Option<&str>) -> Job {
        Job {
            id,
            name: name.to_owned(),
            conclusion: conclusion.map(str::to_owned),
            steps: 3,
        }
    }

    fn run(id: u64, file: &str, jobs: Vec<Job>) -> Run {
        Run {
            id,
            path: format!(".github/workflows/{file}"),
            status: "completed".to_owned(),
            conclusion: Some("success".to_owned()),
            attempt: 1,
            jobs,
        }
    }

    /// The runs of a candidate that may land.
    fn green() -> [Run; 3] {
        let ok = Some("success");
        [
            run(
                1,
                "ci.yml",
                vec![job(10, "DCO", ok), job(11, "Required", ok)],
            ),
            run(
                2,
                "bench.yml",
                vec![
                    job(20, "Regression gate", ok),
                    job(21, "Precision against javac", ok),
                    job(25, "Precision with Lombok", ok),
                    job(26, "Complete lists on medium", ok),
                    job(22, "Store the history", Some("skipped")),
                    job(23, "Cold index", Some("skipped")),
                    job(24, "jdtls on the medium corpus", Some("skipped")),
                ],
            ),
            run(
                3,
                "codeql.yml",
                vec![
                    job(30, "Analyze (rust)", ok),
                    job(31, "Analyze (actions)", ok),
                ],
            ),
        ]
    }

    /// The reasons of a refusal, joined; anything else is said as it is.
    fn refusal(verdict: &Verdict) -> String {
        match verdict {
            Verdict::Refuse { why, .. } => format!("refused: {}", why.join("; ")),
            other => format!("{other:?}"),
        }
    }

    /// The verdict on the green runs after `change`.
    fn after(change: impl FnOnce(&mut [Run; 3])) -> Verdict {
        let mut runs = green();
        change(&mut runs);
        judge(&runs, &["a.txt"])
    }

    #[test]
    fn should_be_green_when_every_expected_run_and_job_is_a_success() {
        // given
        let runs = green();

        // when
        let verdict = judge(&runs, &["a.txt"]);

        // then
        assert_eq!(verdict, Verdict::Green);
    }

    #[test]
    fn should_never_be_green_when_an_expected_run_is_missing() {
        // given
        for missing in 0..3 {
            let mut runs = green().to_vec();
            runs.remove(missing);

            // when
            let verdict = judge(&runs, &["a.txt"]);

            // then
            assert!(
                matches!(&verdict, Verdict::Wait(what) if what.contains("has not started")),
                "{verdict:?}"
            );
        }
    }

    #[test]
    fn should_wait_when_a_run_is_not_over_and_nothing_failed() {
        // given
        let running = |runs: &mut [Run; 3]| {
            let [ci, ..] = runs;
            ci.status = "in_progress".to_owned();
            ci.conclusion = None;
            ci.jobs = vec![job(10, "DCO", Some("success")), job(11, "Required", None)];
        };

        // when
        let verdict = after(running);

        // then
        assert_eq!(
            verdict,
            Verdict::Wait(".github/workflows/ci.yml is in_progress".to_owned())
        );
    }

    #[test]
    fn should_refuse_before_the_rest_is_over_when_a_job_has_failed() {
        // given
        let failing = |runs: &mut [Run; 3]| {
            let [ci, ..] = runs;
            ci.status = "in_progress".to_owned();
            ci.conclusion = None;
            ci.jobs = vec![job(10, "DCO", Some("failure")), job(11, "Required", None)];
        };

        // when
        let verdict = after(failing);

        // then
        assert!(
            matches!(&verdict, Verdict::Refuse { failed, .. } if *failed == [(10, "DCO".to_owned())]),
            "{verdict:?}"
        );
    }

    #[test]
    fn should_refuse_when_a_job_ended_in_anything_but_success() {
        // given
        for ended in [
            "failure",
            "cancelled",
            "skipped",
            "timed_out",
            "neutral",
            "action_required",
            "something new",
        ] {
            // when: a job of ci.yml, and one that bench.yml needs, while the runs say `success`
            let ci = after(|[ci, ..]| {
                ci.jobs = vec![
                    job(10, "DCO", Some(ended)),
                    job(11, "Required", Some("success")),
                ]
            });
            let bench = after(|[_, bench, _]| {
                if let Some(gate) = bench.jobs.first_mut() {
                    gate.conclusion = Some(ended.to_owned());
                }
            });

            // then
            assert!(
                refusal(&ci).contains(&format!("job `DCO` ended `{ended}`")),
                "{ci:?}"
            );
            assert!(
                refusal(&bench).contains(&format!("job `Regression gate` ended `{ended}`")),
                "{bench:?}"
            );
        }
    }

    #[test]
    fn should_refuse_when_a_run_did_not_end_in_success() {
        // given
        for ended in [
            Some("cancelled"),
            Some("startup_failure"),
            Some("stale"),
            None,
        ] {
            // when
            let verdict = after(|[_, _, codeql]| {
                codeql.conclusion = ended.map(str::to_owned);
            });

            // then
            assert!(
                refusal(&verdict).contains("codeql.yml ended"),
                "{ended:?}: {verdict:?}"
            );
        }
    }

    #[test]
    fn should_refuse_when_a_needed_job_is_missing_or_not_over() {
        // given: the runs say `success` in each case
        let no_required = after(|[ci, ..]| ci.jobs.truncate(1));
        let no_language = after(|[_, _, codeql]| codeql.jobs.truncate(1));
        let open = after(|[ci, ..]| ci.jobs.push(job(12, "Tests", None)));

        // when
        let said = [no_required, no_language, open].map(|v| refusal(&v));

        // then
        let [no_required, no_language, open] = said;
        assert!(
            no_required.contains("job `Required` is no success"),
            "{no_required}"
        );
        assert!(
            no_language.contains("job `Analyze (actions)` is no success"),
            "{no_language}"
        );
        assert!(open.contains("its job `Tests` is not"), "{open}");
    }

    #[test]
    fn should_refuse_when_a_workflow_or_a_job_is_not_known() {
        // given
        let mut runs = green().to_vec();
        runs.push(run(4, "new.yml", vec![job(40, "New", Some("success"))]));

        // when
        let workflow = judge(&runs, &["a.txt"]);
        let one_job = after(|[_, bench, _]| {
            bench.jobs.push(job(25, "New", Some("success")));
        });

        // then
        assert!(refusal(&workflow).contains("new.yml ran, which is no workflow"));
        assert!(refusal(&one_job).contains("job `New` is not one that is expected"));
    }

    #[test]
    fn should_expect_the_jdk_s_names_only_when_the_commit_touches_them() {
        // given
        let runs = green();
        let (table, classes) = ("The table against the JDK", "Class files against the JDK");
        let with = |jobs: &[(&str, &str)]| {
            let jobs = (40..).zip(jobs);
            let jobs = jobs.map(|(id, (name, end))| job(id, name, Some(end)));
            let mut runs = runs.to_vec();
            runs.push(run(4, "jdk-names.yml", jobs.collect()));
            judge(&runs, &["scripts/jdk-names-fetch.sh"])
        };

        // when
        let untouched = judge(&runs, &["scripts/land.sh", "tools/jdk-names.txt"]);
        let touched = [
            "crates/jfl-lang-java/jdk/names.txt",
            "scripts/jdk-names-fetch.sh",
        ]
        .map(|file| judge(&runs, &["a.txt", file]));
        let both = with(&[(table, "success"), (classes, "success")]);
        let short = [
            (table, with(&[(table, "failure"), (classes, "success")])),
            (classes, with(&[(table, "success"), (classes, "failure")])),
            (table, with(&[(classes, "success")])),
            (classes, with(&[(table, "success")])),
        ];

        // then
        assert_eq!(untouched, Verdict::Green);
        for verdict in touched {
            assert!(matches!(verdict, Verdict::Wait(_)), "{verdict:?}");
        }
        assert_eq!(both, Verdict::Green);
        for (name, verdict) in short {
            assert!(refusal(&verdict).contains(name), "{name}: {verdict:?}");
        }
    }

    #[test]
    fn should_take_the_second_attempt_and_no_third_when_a_run_was_started_again() {
        // given
        let attempts = |attempt| after(|[ci, ..]| ci.attempt = attempt);

        // when
        let (second, third) = (attempts(2), attempts(3));

        // then
        assert_eq!(second, Verdict::Green);
        assert!(refusal(&third).contains("run 3 times"), "{third:?}");
    }

    #[test]
    fn should_name_the_quota_when_no_job_ran_a_step() {
        // given: each job red with no step; then one that ran
        let dead = |[ci, bench, codeql]: &mut [Run; 3]| {
            for run in [ci, bench, codeql] {
                run.conclusion = Some("failure".to_owned());
                for job in &mut run.jobs {
                    job.conclusion = Some("failure".to_owned());
                    job.steps = 0;
                }
            }
        };

        // when
        let none = after(dead);
        let one = after(|runs| {
            dead(runs);
            let [ci, ..] = runs;
            if let Some(job) = ci.jobs.first_mut() {
                job.steps = 4;
            }
        });

        // then
        assert!(refusal(&none).contains("quota"), "{none:?}");
        assert!(refusal(&none).contains("--local"), "{none:?}");
        assert!(!refusal(&one).contains("quota"), "{one:?}");
    }

    /// The text of a workflow file of this checkout.
    fn file(path: &str) -> String {
        std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join(path),
        )
        .unwrap_or_default()
    }

    /// The display names of the jobs of a workflow: the `name:` lines at a job's own depth, a matrix of
    /// languages written out.
    fn job_names(text: &str) -> Vec<String> {
        let languages: Vec<&str> = text
            .lines()
            .find_map(|line| line.trim().strip_prefix("language: [")?.strip_suffix(']'))
            .map(|list| list.split(", ").collect())
            .unwrap_or_default();
        text.lines()
            .filter_map(|line| line.strip_prefix("    name: "))
            .flat_map(|name| {
                if name.contains("${{") {
                    languages
                        .iter()
                        .map(|language| name.replace("${{ matrix.language }}", language))
                        .collect()
                } else {
                    vec![name.to_owned()]
                }
            })
            .collect()
    }

    #[test]
    fn should_name_the_jobs_of_the_workflow_files_when_the_lists_are_compared() {
        // given: every workflow that a push to a candidate branch starts
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows");
        let mut started: Vec<String> = std::fs::read_dir(dir)
            .into_iter()
            .flatten()
            .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
            .map(|name| format!(".github/workflows/{name}"))
            .filter(|path| file(path).contains("\"candidate/**\"]"))
            .collect();
        started.sort();

        // when
        let mut known: Vec<&str> = WORKFLOWS.iter().map(|w| w.path).collect();
        known.sort_unstable();

        // then
        assert_eq!(started, known);
        for workflow in &WORKFLOWS {
            let text = file(workflow.path);
            let mut there = job_names(&text);
            let mut listed: Vec<&str> = [workflow.needs, workflow.may_skip].concat();
            if workflow.closed {
                there.sort();
                listed.sort_unstable();
                assert_eq!(there, listed, "{}", workflow.path);
            } else {
                assert!(there.len() > 5, "{there:?}");
                assert!(listed.iter().all(|job| there.iter().any(|t| t == job)));
            }
            let paths: Vec<&str> = text
                .lines()
                .skip_while(|line| *line != "    paths:")
                .skip(1)
                .map_while(|line| line.strip_prefix("      - "))
                .collect();
            assert_eq!(paths, workflow.paths, "{}", workflow.path);
        }
    }

    /// A run as the API writes it, with `change` made to it.
    fn listed(change: impl FnOnce(&mut Value)) -> Value {
        let mut run = serde_json::json!({
            "id": 1, "path": ".github/workflows/ci.yml", "event": "push", "head_sha": SHA,
            "head_branch": "candidate/12", "status": "completed",
            "conclusion": "success", "run_attempt": 1,
            "head_repository": {"full_name": REPO},
        });
        change(&mut run);
        serde_json::json!({"total_count": 1, "workflow_runs": [run]})
    }

    fn set(run: &mut Value, key: &str, value: Value) {
        if let Some(field) = run.get_mut(key) {
            *field = value;
        }
    }

    #[test]
    fn should_count_a_run_only_when_the_push_of_this_commit_started_it_here() {
        // given: each with one field of another run
        let others = [
            (
                "head_sha",
                serde_json::json!("2222222222222222222222222222222222222222"),
            ),
            ("event", serde_json::json!("workflow_dispatch")),
            ("event", serde_json::json!("pull_request")),
            ("head_branch", serde_json::json!("main")),
            ("head_branch", serde_json::json!("other/candidate/12")),
            ("head_branch", Value::Null),
            (
                "head_repository",
                serde_json::json!({"full_name": "fork/jfastlsp"}),
            ),
            ("head_repository", Value::Null),
        ];

        // when
        let own = pushed_runs(&listed(|_| ()), REPO, SHA);
        let counted: Vec<_> = others
            .into_iter()
            .map(|(key, value)| pushed_runs(&listed(|run| set(run, key, value)), REPO, SHA))
            .map(|runs| runs.map(|runs| runs.len()))
            .collect();

        // then
        assert_eq!(own.map(|runs| runs.len()), Ok(1));
        assert_eq!(counted, vec![Ok(0); 8]);
    }

    #[test]
    fn should_read_nothing_from_an_answer_when_it_is_not_whole() {
        // given
        let mut page = listed(|_| ());
        set(&mut page, "total_count", serde_json::json!(2));
        let no_status = listed(|run| {
            if let Some(fields) = run.as_object_mut() {
                fields.remove("status");
            }
        });
        let other_job = serde_json::json!({"total_count": 1, "jobs": [{
            "id": 1, "name": "Required", "conclusion": "success", "steps": [],
            "head_sha": "2222222222222222222222222222222222222222",
        }]});

        // when
        let answers = [
            pushed_runs(&page, REPO, SHA).err(),
            pushed_runs(&no_status, REPO, SHA).err(),
            jobs(&other_job, SHA).err(),
        ];

        // then
        assert!(answers.iter().all(Option::is_some), "{answers:?}");
    }
}
