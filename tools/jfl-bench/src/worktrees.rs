//! The `jfl-worktrees` suite (LSP-06, plan §1.7): what an agent's worktree costs, and how soon an
//! edit on disk is answered, through the built `jfl lsp`.
//!
//! The worktrees are linked, made with `git worktree add --detach` at the checkout's own commit
//! under `.claude/worktrees/` (as agents make them; the checkout ignores the directory) and removed
//! when the suite ends, whatever its outcome; what an interrupted run left, the next one removes
//! ([`remove_leftovers`]). Edits go into them only: the pinned checkout stays
//! clean.
//!
//! - **Marginal cost.** The checkout is opened and wholly indexed (`rss_base_peak`, `rss_base`: the
//!   daemon's peak and current resident set then); then each worktree in turn is
//!   asked a definition (`first_answer`: from the request to its reply, the view's open included)
//!   and hovered until its status no longer says the index is partial (`whole`). The daemon's
//!   resident set is read at each of `counts` open worktrees: `rss_per_worktree/<n>` is the
//!   growth over the checkout alone, divided by `n`. At one commit no
//!   file differs, so this is the floor of a nearby commit's cost.
//! - **Freshness lag** (`freshness/<where>`): a line is inserted above a declaration, and
//!   `textDocument/definition` asked until the reply names the declaration's new line; the time
//!   runs from the write's end to that reply. `edited_file` asks in the edited file (the request's own
//!   stat, plan §4.3), `other_file` at a use in another file (the watch).
//!   `freshness/<where>/stale` counts the replies that did not show the edit yet.
//!
//! Pinned by: this module's tests, and `tests/lsp_arm.rs` for the client.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use serde_json::{Value, json};

use crate::arms::{Site, usage_sites};
use crate::error::{BenchError, Context, Result};
use crate::jfl::{JflRun, Session, definition, initialize, settle};
use crate::lsp;
use crate::procfs;
use crate::queries;
use crate::report::{Better, Metric, QuerySlot};
use crate::suite::JflWorktrees;

/// The corpus size on which the daemon's memory is steady enough to gate: over five sessions the base
/// spread by 4 % and the mean of ten worktrees by 6 % on medium, by 10 % and 7 % on small, whose
/// few tens of MiB the allocator's own steps move (`doc/bench/README.md`, "What gates").
const MEMORY_GATES_ON: &str = "medium";

/// Linked worktrees of a checkout, removed when dropped.
struct Trees<'a> {
    root: &'a Path,
    made: Vec<PathBuf>,
}

impl Trees<'_> {
    fn add(&mut self) -> Result<PathBuf> {
        let path = self.root.join(".claude/worktrees").join(format!(
            "jfl-bench-{}-{:02}",
            std::process::id(),
            self.made.len()
        ));
        // Recorded first, so a half-made worktree is removed too.
        self.made.push(path.clone());
        git(
            self.root,
            &["worktree", "add", "--quiet", "--detach"],
            &path,
        )?;
        Ok(path)
    }
}

impl Drop for Trees<'_> {
    fn drop(&mut self) {
        for path in &self.made {
            if let Err(e) = git(self.root, &["worktree", "remove", "--force"], path) {
                eprintln!("jfl-bench: {e}");
            }
        }
    }
}

/// The process that made `name`, when it is `jfl-bench-<pid><rest>` and `rest` has `digits` digits
/// after a `-` (none at all for 0): the names of this harness's worktrees and scratch directories.
fn maker(name: &str, digits: usize) -> Option<u32> {
    let numbers = name.strip_prefix("jfl-bench-")?;
    let (pid, rest) = numbers.split_once('-').unwrap_or((numbers, ""));
    let plain = |s: &str| s.chars().all(|c| c.is_ascii_digit());
    (plain(pid) && plain(rest) && rest.len() == digits && numbers.contains('-') == (digits > 0))
        .then(|| pid.parse().ok())?
}

/// The directories right in `dir` that a run which is gone made.
fn left_in(dir: &Path, digits: usize) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter(|e| maker(&e.file_name().to_string_lossy(), digits).is_some_and(procfs::is_gone))
        .map(|e| e.path())
        .collect()
}

/// Removes what interrupted runs left (a signal skips every `Drop`): their linked worktrees of
/// `root`, and their scratch directories in `temp`. By this harness's own names only, and
/// never those of a run that is still there.
///
/// Pinned by: `tests::should_remove_only_a_gone_run_s_directories_when_a_run_starts`.
fn remove_leftovers(root: &Path, temp: &Path) {
    for tree in left_in(&root.join(".claude/worktrees"), 2) {
        // Twice: one interrupted while it was made is locked.
        if let Err(e) = git(root, &["worktree", "remove", "--force", "--force"], &tree) {
            eprintln!("jfl-bench: {e}");
        }
    }
    for scratch in left_in(temp, 0) {
        if let Err(e) = std::fs::remove_dir_all(&scratch) {
            eprintln!("jfl-bench: remove {}: {e}", scratch.display());
        }
    }
}

fn git(root: &Path, args: &[&str], path: &Path) -> Result<()> {
    let out = Command::new("git")
        .arg("-C")
        .arg(root)
        .args(args)
        .arg(path)
        .output()
        .context("run git worktree")?;
    if out.status.success() {
        return Ok(());
    }
    Err(BenchError::new(format!(
        "git {args:?} {}: {}",
        path.display(),
        String::from_utf8_lossy(&out.stderr).trim()
    )))
}

/// `site` in the worktree `tree` of `root`.
fn moved(site: &Site, root: &Path, tree: &Path) -> Site {
    let file = site.file.strip_prefix(root).unwrap_or(&site.file);
    Site {
        file: tree.join(file),
        ..site.clone()
    }
}

/// A declaration a definition named: its URI, and where its name starts.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Declared {
    uri: String,
    line: u64,
    character: u64,
}

/// The one location of a definition's result; `None` for none or several.
fn declared(result: &Value) -> Option<Declared> {
    let one = match result.as_array().map(Vec::as_slice) {
        Some([one]) => one,
        Some(_) => return None,
        None => result,
    };
    let start = one.get("range")?.get("start")?;
    Some(Declared {
        uri: one.get("uri")?.as_str()?.to_string(),
        line: start.get("line")?.as_u64()?,
        character: start.get("character")?.as_u64()?,
    })
}

/// The peak (where the platform tells it of a running process) and the current resident set of
/// `pid`, MiB.
fn rss_mib(pid: Option<u32>) -> Option<(Option<f64>, f64)> {
    let status = procfs::read_status(Some(pid?))?;
    let mib = |kib: u64| kib as f64 / 1024.0;
    Some((status.peak_kib.map(mib), mib(status.rss_kib?)))
}

/// The suite.
pub fn worktrees_suite(
    r: &JflRun<'_>,
    w: &JflWorktrees,
    notes: &mut Vec<String>,
) -> Result<(Vec<Metric>, Vec<QuerySlot>)> {
    if !r.jfl.is_file() {
        return Err(BenchError::new(format!("no jfl at {}", r.jfl.display())));
    }
    let picked = queries::pick(r.root, w.sites, r.seed)?;
    let sites = usage_sites(r.root, &picked);
    let first = sites.first().context("no usage site picked")?;
    let slots = sites
        .iter()
        .enumerate()
        .map(|(i, s)| QuerySlot {
            slot: format!("s{i:02}"),
            name_blake3: blake3::hash(s.name.as_bytes()).to_hex().to_string(),
        })
        .collect();
    remove_leftovers(r.root, &std::env::temp_dir());
    let parent = r.scratch.join("jfl-worktrees");
    crate::jdtls::fresh_dir(&parent)?;
    let state = parent.join("state");
    let ms = |t: Instant| t.elapsed().as_secs_f64() * 1e3;
    let size = r.size;

    let mut trees = Trees {
        root: r.root,
        made: Vec::new(),
    };
    let mut session = Session::start(r, w.deadline_secs, &state, "worktrees")?;
    initialize(&mut session, r.root, false)?;
    session
        .client
        .request("textDocument/definition", definition(first))?;
    settle(&mut session, first)?;
    let daemon = procfs::find(&["daemon", "--state-dir", &state.display().to_string()]);
    let base = rss_mib(daemon);
    match base {
        None => notes.push("jfl-worktrees: the daemon's RSS could not be read: left out".into()),
        Some((None, _)) => notes.push(
            "jfl-worktrees: no peak RSS of a running process here (macOS): `jfl-memory` has the peak"
                .into(),
        ),
        Some(_) => {}
    }
    let memory = |name: String, mib: f64, steady: bool| {
        let metric = Metric::single(
            format!("jfl-worktrees/{size}/{name}"),
            "MiB",
            Better::Smaller,
            mib,
        );
        if steady && size == MEMORY_GATES_ON {
            metric.gating()
        } else {
            metric
        }
    };
    let mut metrics = Vec::new();
    if let Some((peak, now)) = base {
        if let Some(peak) = peak {
            metrics.push(memory("rss_base_peak".to_string(), peak, true));
        }
        metrics.push(memory("rss_base".to_string(), now, true));
    }

    let (mut answers, mut wholes) = (Vec::new(), Vec::new());
    for &count in &w.counts {
        while trees.made.len() < count {
            let tree = trees.add()?;
            let site = moved(first, r.root, &tree);
            let t = Instant::now();
            session
                .client
                .request("textDocument/definition", definition(&site))?;
            answers.push(ms(t));
            settle(&mut session, &site)?;
            wholes.push(ms(t));
        }
        if let (Some((_, base)), Some((_, now))) = (base, rss_mib(daemon)) {
            // The mean of fewer worktrees spreads by 10 % (three) and 39 % (one).
            metrics.push(memory(
                format!("rss_per_worktree/{count}"),
                (now - base) / count as f64,
                count >= 10,
            ));
        }
    }
    for (name, times) in [("first_answer", answers), ("whole", wholes)] {
        metrics.push(Metric::median_over(
            format!("jfl-worktrees/{size}/{name}"),
            "ms",
            Better::Smaller,
            times,
            "worktrees",
        ));
    }

    let tree = trees.made.first().context("no worktree")?.clone();
    let mut targets = Vec::new();
    for site in &sites {
        let site = moved(site, r.root, &tree);
        let (result, _) = session
            .client
            .request("textDocument/definition", definition(&site))?;
        if let Some(found) = declared(&result)
            && found.uri != lsp::file_uri(&site.file)
            && !targets
                .iter()
                .any(|(_, d, _): &(Site, Declared, PathBuf)| d.uri == found.uri)
        {
            let path = tree_path(&tree, &found)?;
            targets.push((site, found, path));
        }
    }
    if targets.is_empty() {
        return Err(BenchError::new(
            "jfl-worktrees: no picked site has one definition in another file; pass another --seed",
        ));
    }
    notes.push(format!(
        "jfl-worktrees: freshness over {} targets, {} edits each in each place; linked worktrees at \
         the checkout's own commit",
        targets.len(),
        r.runs
    ));
    for (place, in_edited) in [("edited_file", true), ("other_file", false)] {
        let (mut lags, mut stale) = (Vec::new(), 0_u64);
        for round in 0..r.warmup.saturating_add(r.runs) {
            for (site, target, path) in &mut targets {
                let text = std::fs::read(&path).context(format!("read {}", path.display()))?;
                let mut edited = b"\n".to_vec();
                edited.extend_from_slice(&text);
                std::fs::write(&path, edited).context(format!("write {}", path.display()))?;
                let t = Instant::now();
                target.line = target.line.saturating_add(1);
                let ask = if in_edited {
                    json!({"textDocument": {"uri": target.uri},
                        "position": {"line": target.line, "character": target.character}})
                } else {
                    definition(site)
                };
                let mut misses = 0_u64;
                loop {
                    let reply = session
                        .client
                        .request("textDocument/definition", ask.clone());
                    if reply.is_ok_and(|(r, _)| declared(&r).as_ref() == Some(&*target)) {
                        break;
                    }
                    misses = misses.saturating_add(1);
                    session.alive()?;
                }
                if round >= r.warmup {
                    lags.push(ms(t));
                    stale = stale.saturating_add(misses);
                }
            }
        }
        for (label, p) in [("p50", 0.5), ("p95", 0.95)] {
            metrics.push(Metric::percentile_over(
                format!("jfl-worktrees/{size}/freshness/{place}/{label}"),
                "ms",
                Better::Smaller,
                lags.clone(),
                p,
                label,
                "edits",
            ));
        }
        metrics.push(Metric::single(
            format!("jfl-worktrees/{size}/freshness/{place}/stale"),
            "count",
            Better::Info,
            stale as f64,
        ));
    }
    session.end()?;
    Ok((metrics, slots))
}

/// The file of `target`, which must be in `tree`: an answer never names a path to write to
/// anywhere else.
fn tree_path(tree: &Path, target: &Declared) -> Result<PathBuf> {
    crate::e1::list_java(tree)
        .into_iter()
        .find(|p| lsp::file_uri(p) == target.uri)
        .context(format!(
            "{} is not a source of {}",
            target.uri,
            tree.display()
        ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_read_one_declaration_when_a_definition_names_one() {
        // given
        let at = json!({"uri": "file:///A.java",
            "range": {"start": {"line": 3, "character": 13}, "end": {"line": 3, "character": 14}}});
        // when
        let one = declared(&json!([at]));
        let others = [json!([at, at]), json!([]), Value::Null].map(|v| declared(&v));
        // then
        assert_eq!(
            one,
            Some(Declared {
                uri: "file:///A.java".into(),
                line: 3,
                character: 13
            })
        );
        assert_eq!(others, [None, None, None]);
    }

    /// A repository of one commit.
    fn repository(name: &str) -> PathBuf {
        let root = std::env::temp_dir().join(format!("jfl-bench-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let run = |args: &[&str]| {
            let ok = Command::new("git")
                .arg("-C")
                .arg(&root)
                .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
                .args(["-c", "commit.gpgsign=false"])
                .args(args)
                .output()
                .unwrap()
                .status
                .success();
            assert!(ok, "{args:?}");
        };
        run(&["init", "--quiet"]);
        std::fs::write(root.join("A.java"), "class A {}\n").unwrap();
        run(&["add", "A.java"]);
        run(&["commit", "--quiet", "--message", "a"]);
        root
    }

    #[test]
    fn should_remove_only_a_gone_run_s_directories_when_a_run_starts() {
        // given: a process that has ended, and this one, each with a worktree and a scratch
        let root = repository("leftovers");
        let mut child = Command::new("true").spawn().unwrap();
        let gone = child.id();
        child.wait().unwrap();
        let trees = root.join(".claude/worktrees");
        let temp = root.join("temp");
        let tree = |name: String| {
            let path = trees.join(name);
            git(&root, &["worktree", "add", "--quiet", "--detach"], &path).unwrap();
            path
        };
        let own = std::process::id();
        let left = [
            tree(format!("jfl-bench-{gone}-00")),
            temp.join(format!("jfl-bench-{gone}")),
        ];
        let kept = [
            tree(format!("jfl-bench-{own}-00")),
            tree(format!("jfl-bench-{gone}-mine")),
            tree("wt-01".to_string()),
            temp.join(format!("jfl-bench-{own}")),
            temp.join(format!("jfl-bench-trees-{gone}")),
            temp.join("jfl-bench-"),
        ];
        for dir in left.iter().chain(&kept) {
            std::fs::create_dir_all(dir).unwrap();
        }
        // when
        remove_leftovers(&root, &temp);
        // then
        assert!(left.iter().all(|d| !d.exists()));
        for dir in &kept {
            assert!(dir.exists(), "{}", dir.display());
        }
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn should_remove_its_worktrees_when_dropped() {
        // given
        let root = repository("trees");
        // when
        let mut trees = Trees {
            root: &root,
            made: Vec::new(),
        };
        let made = [trees.add().unwrap(), trees.add().unwrap()];
        let there = made.iter().all(|t| t.join("A.java").is_file());
        drop(trees);
        // then
        assert!(there);
        assert!(made.iter().all(|t| !t.exists()));
        let _ = std::fs::remove_dir_all(&root);
    }
}
