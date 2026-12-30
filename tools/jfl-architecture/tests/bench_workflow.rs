//! Where the benchmark gate runs and with which rights (BENCH-04, fnd §7.1, §9): `bench-gate` is
//! reached from `bench.yml` alone, never from `just check` or `scripts/land.sh`, and of
//! `bench.yml`'s jobs only the one that runs no code of this repository may write.

use std::collections::BTreeSet;
use std::error::Error;
use std::path::PathBuf;
use std::process::Command;

use jfl_architecture::checkout::manifest_dir;
use jfl_architecture::ci;
use serde_json::Value as Json;
use serde_norway::Value;

type TestResult = Result<(), Box<dyn Error>>;

/// The one script of the `store` job, whose token may write: it creates the history's branch through
/// GitHub's API when there is none, and passes when another run created it meanwhile.
const CREATE_BRANCH: &str = r#"branches="$(gh api "repos/$REPO/git/matching-refs/heads/gh-pages" --jq '.[].ref')"
if ! grep -qx refs/heads/gh-pages <<<"$branches"; then
  tree="$(gh api "repos/$REPO/git/trees" -f 'tree[][path]=README.md' -f 'tree[][mode]=100644' \
    -f 'tree[][type]=blob' -f 'tree[][content]=The benchmark history (bench.yml).' --jq .sha)"
  commit="$(gh api "repos/$REPO/git/commits" -f message='Start the benchmark history' -f tree="$tree" --jq .sha)"
  gh api "repos/$REPO/git/refs" -f ref=refs/heads/gh-pages -f sha="$commit" --silent \
    || gh api "repos/$REPO/git/ref/heads/gh-pages" --silent
fi
"#;

/// How `store` finds what the candidate of the pushed commit measured (FND-23): by commit id, a green run
/// that a push to a candidate branch started, or it fails.
const FIND_RUN: &str = r#"run="$(gh api "repos/$REPO/actions/workflows/bench.yml/runs?head_sha=$SHA&event=push&status=success&per_page=100" \
  --jq "[.workflow_runs[] | select((.head_branch // \"\") | startswith(\"candidate/\")) | .id][0] // empty")"
[ -n "$run" ] || { echo "no green candidate run measured $SHA: run this workflow on main by hand" >&2; exit 1; }
echo "run=$run" >>"$GITHUB_OUTPUT"
"#;

fn root() -> PathBuf {
    manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn bench_yml() -> Result<Value, Box<dyn Error>> {
    let text = std::fs::read_to_string(root().join(".github/workflows/bench.yml"))?;
    Ok(serde_norway::from_str(&text)?)
}

/// The justfile as `just` reads it.
fn justfile_dump() -> Result<Json, Box<dyn Error>> {
    let out = Command::new("just")
        .args(["--dump", "--dump-format", "json", "--justfile"])
        .arg(root().join("justfile"))
        .output()?;
    if !out.status.success() {
        return Err(String::from_utf8_lossy(&out.stderr).into_owned().into());
    }
    Ok(serde_json::from_slice(&out.stdout)?)
}

/// Every string in `value`.
fn strings(value: &Json, out: &mut Vec<String>) {
    match value {
        Json::String(s) => out.push(s.clone()),
        Json::Array(items) => items.iter().for_each(|v| strings(v, out)),
        Json::Object(map) => map.values().for_each(|v| strings(v, out)),
        _ => {}
    }
}

/// The recipes of `dump` whose body, parameters or dependencies name `bench-gate` or run
/// `jfl-bench gate-run`.
fn recipes_that_gate(dump: &Json) -> Result<BTreeSet<String>, Box<dyn Error>> {
    let recipes = dump
        .get("recipes")
        .and_then(Json::as_object)
        .ok_or("no recipes in the dump")?;
    let mut found = BTreeSet::new();
    for (name, recipe) in recipes {
        let mut said = Vec::new();
        for part in ["body", "dependencies", "parameters"] {
            strings(
                recipe.get(part).ok_or("a recipe without its parts")?,
                &mut said,
            );
        }
        if said
            .iter()
            .any(|s| s.contains("bench-gate") || s.contains("gate-run"))
        {
            found.insert(name.clone());
        }
    }
    Ok(found)
}

#[test]
fn should_reach_bench_gate_from_its_own_recipe_only_when_the_justfile_is_dumped() -> TestResult {
    // given
    let mut dump = justfile_dump()?;
    let catalog = ci::xtask_catalog(&root()).map_err(|f| f.to_string())?;
    let scripts = std::fs::read_dir(root().join("scripts"))?
        .map(|entry| Ok(std::fs::read_to_string(entry?.path())?))
        .collect::<Result<Vec<String>, Box<dyn Error>>>()?;

    // when
    let gating = recipes_that_gate(&dump)?;
    // The negative control: `check` made to depend on it.
    let check = dump
        .pointer_mut("/recipes/check/dependencies")
        .and_then(Json::as_array_mut)
        .ok_or("no dependencies of check")?;
    check.push(serde_json::json!({"recipe": "bench-gate", "arguments": []}));
    let planted = recipes_that_gate(&dump)?;

    // then: `check` and `quick` run the catalog's stages, `land.sh` is one of the scripts
    assert_eq!(gating, BTreeSet::from(["bench-gate".to_owned()]));
    assert!(planted.contains("check"));
    assert!(!catalog.contains("bench"), "{catalog}");
    assert!(scripts.len() > 10);
    assert!(
        scripts
            .iter()
            .all(|text| !text.contains("bench-gate") && !text.contains("gate-run"))
    );
    Ok(())
}

#[test]
fn should_block_when_a_candidate_or_a_plain_dispatch_starts_it() -> TestResult {
    // given
    let workflow = bench_yml()?;
    // when
    let on = workflow.get("on").ok_or("no triggers")?;
    let triggers: Vec<&str> = on
        .as_mapping()
        .ok_or("on is no mapping")?
        .keys()
        .filter_map(Value::as_str)
        .collect();
    let default = |input: &str| {
        on.get("workflow_dispatch")?
            .get("inputs")?
            .get(input)?
            .get("default")?
            .as_str()
    };
    let measure = workflow
        .get("jobs")
        .and_then(|jobs| jobs.get("bench-gate")?.get("steps")?.as_sequence())
        .ok_or("no gate steps")?
        .iter()
        .find_map(|step| step.get("env").filter(|env| env.get("MODE").is_some()))
        .ok_or("no step with a MODE")?;
    // then: never a pull request, whose code would run beside a token that may write; and a push,
    // which has no inputs, takes the same values as a dispatch that sets none
    assert_eq!(triggers, ["push", "schedule", "workflow_dispatch"]);
    assert_eq!(
        on.get("push"),
        Some(&serde_norway::from_str(
            "branches: [main, \"candidate/**\"]"
        )?)
    );
    assert_eq!(
        workflow
            .get("jobs")
            .and_then(|jobs| jobs.get("bench-gate")?.get("if")?.as_str()),
        Some(
            "(github.event_name == 'push' && github.ref != 'refs/heads/main') || github.event_name == 'schedule' || inputs.job == 'gate'"
        )
    );
    assert_eq!(default("mode"), Some("block"));
    assert_eq!(default("plant"), Some("none"));
    assert_eq!(
        measure,
        &serde_norway::from_str::<Value>(
            "{MODE: \"${{ inputs.mode || 'block' }}\", PLANT: \"${{ inputs.plant || 'none' }}\"}"
        )?
    );
    Ok(())
}

#[test]
fn should_store_nothing_when_the_gate_failed_or_a_slowdown_was_planted() -> TestResult {
    // given
    let workflow = bench_yml()?;
    // when
    let store = workflow
        .get("jobs")
        .and_then(|jobs| jobs.get("store"))
        .ok_or("no store job")?;
    let gate = workflow
        .get("jobs")
        .and_then(|jobs| jobs.get("bench-gate"))
        .ok_or("no gate job")?;
    // then: a manual run stores only after a gate that passed. A push to main runs no gate: it stores the
    // report of the candidate's run, which it finds by commit id and only when that run is green. The weekly
    // run stores nothing, and nothing turns the gate's failure into a success
    assert_eq!(
        store.get("needs").and_then(Value::as_str),
        Some("bench-gate")
    );
    assert_eq!(
        store.get("if").and_then(Value::as_str),
        Some(
            "!cancelled() && github.ref == 'refs/heads/main' && (inputs.plant || 'none') == 'none' && (github.event_name == 'push' || (github.event_name == 'workflow_dispatch' && needs.bench-gate.result == 'success'))"
        )
    );
    let steps = store
        .get("steps")
        .and_then(Value::as_sequence)
        .ok_or("no steps")?;
    let [find, download, ..] = steps.as_slice() else {
        return Err("too few steps".into());
    };
    assert_eq!(find.get("id").and_then(Value::as_str), Some("candidate"));
    assert_eq!(
        find.get("if").and_then(Value::as_str),
        Some("github.event_name == 'push'")
    );
    assert_eq!(find.get("run").and_then(Value::as_str), Some(FIND_RUN));
    assert_eq!(
        download
            .get("with")
            .and_then(|with| with.get("run-id"))
            .and_then(Value::as_str),
        Some("${{ steps.candidate.outputs.run || github.run_id }}")
    );
    assert_eq!(gate.get("continue-on-error"), None);
    assert!(
        gate.get("steps")
            .and_then(Value::as_sequence)
            .ok_or("no gate steps")?
            .iter()
            .all(|step| step.get("continue-on-error").is_none())
    );
    Ok(())
}

#[test]
fn should_fail_on_a_drop_in_usefulness_when_a_candidate_is_pushed() -> TestResult {
    // given
    let workflow = bench_yml()?;
    let recipe = std::fs::read_to_string(root().join("justfile"))?;
    let expected = [
        ("precision", 0, "- run: just precision small"),
        // After it is the cache of Lombok's JAR.
        (
            "precision-lombok",
            1,
            "[{id: fetch, run: bash scripts/lombok-fetch.sh}, {run: just precision lombok}]",
        ),
        (
            "precision-complete",
            0,
            "- run: just bench-complete medium-without-aspectj",
        ),
    ];
    for (id, after, runs) in expected {
        // when
        let job = workflow
            .get("jobs")
            .and_then(|jobs| jobs.get(id))
            .ok_or(id)?;
        let steps = job
            .get("steps")
            .and_then(Value::as_sequence)
            .ok_or("no steps")?;
        let runs: Vec<Value> = serde_norway::from_str(runs)?;
        let end = steps.len().saturating_sub(after);
        let recipes = steps.get(end.saturating_sub(runs.len())..end);

        // then: on every candidate, the recipes that hold small, the files with Lombok and a copy of medium to their
        // pins, each in a job of its own, and nothing that hides a failure
        assert_eq!(
            job.get("if").and_then(Value::as_str),
            Some(
                "(github.event_name == 'push' && github.ref != 'refs/heads/main') || github.event_name == 'schedule' || inputs.job == 'precision'"
            ),
            "{id}"
        );
        assert_eq!(recipes, Some(&runs[..]), "{id}");
        assert_eq!(job.get("needs"), None, "{id}");
        assert_eq!(job.get("continue-on-error"), None, "{id}");
        assert!(steps.iter().all(|s| s.get("continue-on-error").is_none()));
    }
    assert!(recipe.contains(
        "small|lombok) {{cargo}} run --locked --quiet -p jfl-bench -- precision --pins \"tools/jfl-bench/precision/$corpus.json\" \"$scratch/figures.json\""
    ));
    assert!(recipe.contains(
        "precision --pins tools/jfl-bench/precision/medium-without-aspectj.json \"$scratch/figures.json\""
    ));
    Ok(())
}

#[test]
fn should_take_lombok_from_a_cache_when_there_is_one() -> TestResult {
    // given
    let workflow = bench_yml()?;
    let steps = workflow
        .get("jobs")
        .and_then(|jobs| jobs.get("precision-lombok"))
        .and_then(|job| job.get("steps"))
        .and_then(Value::as_sequence)
        .ok_or("no steps")?;
    let at = |action: &str| {
        steps.iter().position(|step| {
            step.get("uses")
                .and_then(Value::as_str)
                .is_some_and(|uses| uses.starts_with(action))
        })
    };
    // when
    let restore = at("actions/cache/restore@").ok_or("nothing restored")?;
    let save = at("actions/cache/save@").ok_or("nothing kept")?;
    let asked = steps
        .iter()
        .position(|step| step.get("run").and_then(Value::as_str) == Some("just precision lombok"))
        .ok_or("no lombok step")?;
    let with = |step: usize, input: &str| {
        steps
            .get(step)
            .and_then(|step| step.get("with"))
            .and_then(|with| with.get(input))
            .and_then(Value::as_str)
    };
    // then: before it is asked for, from the directory of scripts/lombok-fetch.sh; kept only on `main`, whatever the figures
    // say, and only when it was fetched
    assert!(restore < asked && asked < save);
    assert_eq!(with(restore, "path"), Some("~/.cache/jfastlsp/lombok"));
    assert_eq!(
        with(restore, "key"),
        Some("lombok-${{ hashFiles('scripts/lombok-fetch.sh') }}")
    );
    for input in ["path", "key"] {
        assert_eq!(with(restore, input), with(save, input), "{input}");
    }
    assert_eq!(
        steps
            .get(save)
            .and_then(|step| step.get("if"))
            .and_then(Value::as_str),
        Some(
            "always() && github.ref == 'refs/heads/main' && steps.fetch.outcome == 'success' && steps.lombok.outputs.cache-hit != 'true'"
        )
    );
    Ok(())
}

#[test]
fn should_let_only_store_write_when_it_runs_no_code_of_the_repository() -> TestResult {
    // given
    let workflow = bench_yml()?;
    let jobs = workflow
        .get("jobs")
        .and_then(Value::as_mapping)
        .ok_or("no jobs")?;
    // when
    let mut writers = Vec::new();
    for (id, job) in jobs {
        assert_eq!(
            job.get("runs-on").and_then(Value::as_str),
            Some("ubuntu-24.04")
        );
        assert!(
            job.get("timeout-minutes").is_some(),
            "{id:?} has no time limit"
        );
        if job.get("permissions").is_some() {
            writers.push((id.as_str().unwrap_or_default(), job));
        }
    }
    // then
    assert_eq!(
        workflow.get("permissions"),
        Some(&serde_norway::from_str("contents: read")?)
    );
    let [("store", store)] = writers.as_slice() else {
        return Err(format!("jobs with permissions of their own: {writers:?}").into());
    };
    assert_eq!(
        store.get("permissions"),
        Some(&serde_norway::from_str("{contents: write, actions: read}")?)
    );
    let steps = store
        .get("steps")
        .and_then(Value::as_sequence)
        .ok_or("no steps")?;
    let actions: Vec<&str> = steps
        .iter()
        .filter_map(|s| s.get("uses")?.as_str()?.split('@').next())
        .collect();
    let runs: Vec<&str> = steps
        .iter()
        .filter_map(|s| s.get("run")?.as_str())
        .collect();
    assert_eq!(
        actions,
        [
            "actions/download-artifact",
            "benchmark-action/github-action-benchmark"
        ],
        "the action leaves its clone behind, so it runs once in a job"
    );
    assert_eq!(runs, [FIND_RUN, CREATE_BRANCH]);
    Ok(())
}

#[test]
fn should_store_in_the_series_the_gate_reads_when_the_history_is_written() -> TestResult {
    // given
    let recipe = std::fs::read_to_string(root().join("justfile"))?;
    let workflow = bench_yml()?;
    let steps = |job: &str| workflow.get("jobs")?.get(job)?.get("steps")?.as_sequence();
    // when
    let class = workflow
        .get("env")
        .and_then(|e| e.get("RUNNER_CLASS"))
        .and_then(Value::as_str);
    let stored = steps("store")
        .and_then(|s| s.last()?.get("with")?.as_mapping())
        .ok_or("no store step")?;
    let gate_reads = steps("bench-gate").ok_or("no gate steps")?.iter().any(|s| {
        s.get("run").and_then(Value::as_str)
            == Some("just bench-gate \"$RUNNER_CLASS\" \"$MODE\" \"$PLANT\"")
    });
    // then: the series is named as the class, for the action and for `jfl-bench`
    // (`history::baseline`), and the file is the one the recipe writes
    assert!(class.is_some_and(|c| c.contains("ubuntu-24.04")));
    assert_eq!(
        stored.get("name").and_then(Value::as_str),
        Some("${{ env.RUNNER_CLASS }}")
    );
    assert_eq!(
        stored.get("output-file-path").and_then(Value::as_str),
        Some("bench-gate/store/history.json")
    );
    assert!(gate_reads);
    assert!(recipe.contains("history --out \"$out/store\""));
    Ok(())
}
