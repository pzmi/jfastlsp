//! The integration scripts of FND-03, driven against scratch repositories (a bare "origin", a
//! clone and sometimes a second clone) in a fresh directory per case: `scripts/land.sh`,
//! `scripts/dco-check.sh`, `scripts/adr-index.sh` and `adrs new` with the repository's
//! `adrs.toml`. Nothing here touches the real remote or the repository's own git configuration:
//! every child gets its own global git config (no signing, a fixed author) and a stub `just`
//! whose `check` runs the scratch repository's `gate.sh`, so a case decides what the gate says.
//!
//! The cases run `git`, `bash`, `cargo` (the lockfile case, with no dependencies, so offline, and
//! land.sh's build of this checkout's xtask for its tree check) and the pinned `adrs` from PATH and
//! mise; a missing tool fails a case, never skips it (fnd §8).

use std::error::Error;
use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use jfl_architecture::checkout::manifest_dir;

type TestResult = Result<(), Box<dyn Error>>;

fn repo_root() -> PathBuf {
    manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn script(name: &str) -> PathBuf {
    repo_root().join("scripts").join(name)
}

/// What a child printed, both streams, for assertions and failure messages.
fn printed(output: &Output) -> String {
    format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    )
}

fn succeeded(output: &Output) -> Result<String, Box<dyn Error>> {
    let text = printed(output);
    if output.status.success() {
        Ok(text)
    } else {
        Err(format!("command failed:\n{text}").into())
    }
}

/// The name scripts/xtask.sh gives this checkout's build: the SHA-256 of the checkout's path.
fn own_build() -> Result<String, Box<dyn Error>> {
    use sha2::{Digest as _, Sha256};
    let root = fs::canonicalize(repo_root())?;
    let digest = Sha256::digest(root.as_os_str().as_encoded_bytes());
    Ok(digest.iter().map(|b| format!("{b:02x}")).collect())
}

fn shared_builds() -> PathBuf {
    Path::new(env!("CARGO_TARGET_TMPDIR")).join("land-xtask")
}

/// A scratch universe: a directory per case holding a global git config, a `bin/` with the stub
/// `just`, a bare `origin.git`, the clone `work` (what land.sh runs in) and, on demand, `other`.
struct Lab {
    base: PathBuf,
}

/// The stub gate: `just check` runs `./gate.sh`; anything else is an unexpected call.
const STUB_JUST: &str = r#"#!/usr/bin/env bash
case "$1" in
  check) exec bash ./gate.sh ;;
  *) echo "stub just: unexpected $*" >&2; exit 2 ;;
esac
"#;

impl Lab {
    fn new(case: &str) -> Result<Self, Box<dyn Error>> {
        let base = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join("land-scripts")
            .join(case);
        if base.try_exists()? {
            fs::remove_dir_all(&base)?;
        }
        fs::create_dir_all(base.join("bin"))?;
        fs::create_dir_all(base.join("tmp"))?;
        fs::write(base.join("bin/just"), STUB_JUST)?;
        fs::write(
            base.join("gitconfig"),
            "[user]\n\tname = Ann Author\n\temail = ann@example.test\n\
             [commit]\n\tgpgsign = false\n[init]\n\tdefaultBranch = main\n\
             [protocol \"file\"]\n\tallow = always\n",
        )?;
        let lab = Self { base };
        succeeded(&lab.run("bash", &["-c", "chmod +x bin/just"], &lab.base)?)?;
        succeeded(&lab.run("git", &["init", "--bare", "-q", "origin.git"], &lab.base)?)?;
        lab.share_the_tree_check_s_build()?;
        Ok(lab)
    }

    /// The tree check's builds of xtask are one directory for all labs, so that it is built once: theirs, and not
    /// the caller's. It is linked whole, for cargo builds anew what it reaches by another path.
    fn share_the_tree_check_s_build(&self) -> TestResult {
        let builds = shared_builds();
        fs::create_dir_all(&builds)?;
        fs::create_dir_all(self.base.join("cache/jfastlsp"))?;
        Ok(std::os::unix::fs::symlink(
            builds,
            self.base.join("cache/jfastlsp/land-xtask"),
        )?)
    }

    fn dir(&self, name: &str) -> PathBuf {
        self.base.join(name)
    }

    /// A child with the lab's environment: its own git config, the stub `just` first on PATH and
    /// the temporary directory, the cache and the gate's target directory inside the lab (land.sh's worktrees,
    /// logs and builds). land.sh deletes old builds in the cache it is given, so it is never the caller's.
    /// Pinned by: should_name_a_cache_of_the_labs_when_a_landing_asks_where_the_old_builds_are.
    fn command(&self, program: impl AsRef<std::ffi::OsStr>, dir: &Path) -> Command {
        let mut path = OsString::from(self.base.join("bin"));
        if let Some(rest) = std::env::var_os("PATH") {
            path.push(":");
            path.push(rest);
        }
        let mut command = Command::new(program);
        command
            .current_dir(dir)
            .env_clear()
            .env("PATH", path)
            .env("GIT_CONFIG_GLOBAL", self.base.join("gitconfig"))
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("TMPDIR", self.base.join("tmp"))
            .env("XDG_CACHE_HOME", self.base.join("cache"))
            .env("CARGO_TARGET_DIR", self.base.join("gate"));
        for name in ["HOME", "RUSTUP_HOME", "CARGO_HOME"] {
            if let Some(value) = std::env::var_os(name) {
                command.env(name, value);
            }
        }
        command
    }

    fn run(&self, program: &str, args: &[&str], dir: &Path) -> Result<Output, Box<dyn Error>> {
        Ok(self.command(program, dir).args(args).output()?)
    }

    fn git(&self, repo: &str, args: &[&str]) -> Result<String, Box<dyn Error>> {
        succeeded(&self.run("git", args, &self.dir(repo))?)
    }

    fn git_out(&self, repo: &str, args: &[&str]) -> Result<String, Box<dyn Error>> {
        let output = self.run("git", args, &self.dir(repo))?;
        succeeded(&output)?;
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }

    /// Write `files` into the clone `repo`, replacing what is there.
    fn write(&self, repo: &str, files: &[(&str, &str)]) -> TestResult {
        for (path, content) in files {
            let target = self.dir(repo).join(path);
            if let Some(parent) = target.parent() {
                fs::create_dir_all(parent)?;
            }
            fs::write(target, content)?;
        }
        Ok(())
    }

    /// The clone `work`, with one pushed commit holding `files` plus a passing `gate.sh`.
    fn seed(&self, files: &[(&str, &str)]) -> TestResult {
        self.clone_origin("work")?;
        self.write("work", &[("gate.sh", "exit 0\n"), ("a.txt", "a\n")])?;
        self.write("work", files)?;
        self.git("work", &["add", "."])?;
        self.git("work", &["commit", "-q", "-s", "-m", "init"])?;
        self.git("work", &["push", "-q", "origin", "main"])?;
        Ok(())
    }

    fn clone_origin(&self, name: &str) -> TestResult {
        succeeded(&self.run("git", &["clone", "-q", "origin.git", name], &self.base)?)?;
        Ok(())
    }

    /// A commit of `files` on a new branch of `work`, signed off by its author, returned by sha;
    /// the clone is left on `main`.
    fn lane_commit(
        &self,
        lane: &str,
        files: &[(&str, &str)],
        subject: &str,
    ) -> Result<String, Box<dyn Error>> {
        self.git("work", &["checkout", "-q", "-b", lane, "main"])?;
        self.write("work", files)?;
        self.git("work", &["add", "."])?;
        self.git("work", &["commit", "-q", "-s", "-m", subject])?;
        let sha = self.git_out("work", &["rev-parse", "HEAD"])?;
        self.git("work", &["checkout", "-q", "main"])?;
        Ok(sha)
    }

    /// A commit of `files` pushed to origin by the second clone: integration moving on.
    fn origin_commit(&self, files: &[(&str, &str)], subject: &str) -> TestResult {
        if !self.dir("other").try_exists()? {
            self.clone_origin("other")?;
        }
        self.git("other", &["pull", "-q", "origin", "main"])?;
        self.write("other", files)?;
        self.git("other", &["add", "."])?;
        self.git("other", &["commit", "-q", "-s", "-m", subject])?;
        self.git("other", &["push", "-q", "origin", "main"])?;
        Ok(())
    }

    /// `land.sh --local` as the lab's author (the scratch repositories are not the owner's).
    fn land(&self, args: &[&str]) -> Result<Output, Box<dyn Error>> {
        let mut all = vec![
            "--local",
            "--allow-gate-change",
            "--author",
            "Ann Author <ann@example.test>",
        ];
        all.extend_from_slice(args);
        self.land_raw(&all)
    }

    fn land_raw(&self, args: &[&str]) -> Result<Output, Box<dyn Error>> {
        Ok(self
            .command("bash", &self.dir("work"))
            .arg(script("land.sh"))
            .args(args)
            .output()?)
    }

    fn origin_head(&self) -> Result<String, Box<dyn Error>> {
        self.git_out("work", &["ls-remote", "origin", "refs/heads/main"])
            .map(|line| {
                line.split_whitespace()
                    .next()
                    .unwrap_or_default()
                    .to_owned()
            })
    }

    fn origin_subjects(&self) -> Result<String, Box<dyn Error>> {
        self.git_out("work", &["log", "--format=%s", "origin/main"])
    }
}

#[test]
fn should_land_a_clean_commit_with_its_author_and_trailers_when_the_gate_is_green() -> TestResult {
    // given
    let lab = Lab::new("land-clean")?;
    lab.seed(&[])?;
    let sha = lab.lane_commit("lane", &[("b.txt", "b\n")], "T1: add b\n\nImpact: none")?;

    // when
    let output = lab.land(&["--allow-unsigned", &sha])?;

    // then
    let text = succeeded(&output)?;
    assert!(text.contains("landed"), "{text}");
    lab.git("work", &["fetch", "-q", "origin"])?;
    assert_eq!(lab.origin_subjects()?, "T1: add b\ninit");
    let landed = lab.git_out(
        "work",
        &["log", "-1", "--format=%an <%ae>|%B", "origin/main"],
    )?;
    assert!(
        landed.starts_with("Ann Author <ann@example.test>|T1: add b"),
        "{landed}"
    );
    assert!(
        landed.contains("Signed-off-by: Ann Author <ann@example.test>"),
        "{landed}"
    );
    assert_eq!(
        lab.git_out("work", &["rev-parse", "main"])?,
        lab.origin_head()?
    );
    assert_eq!(
        lab.git_out("work", &["worktree", "list", "--porcelain"])?
            .matches("worktree ")
            .count(),
        1
    );
    Ok(())
}

#[test]
fn should_push_nothing_and_keep_the_result_when_run_with_no_push() -> TestResult {
    // given
    let lab = Lab::new("land-no-push")?;
    lab.seed(&[])?;
    let before = lab.origin_head()?;
    let sha = lab.lane_commit("lane", &[("b.txt", "b\n")], "T1: add b")?;

    // when
    let output = lab.land(&["--no-push", "--allow-unsigned", &sha])?;

    // then
    let text = succeeded(&output)?;
    assert!(text.contains("nothing pushed"), "{text}");
    assert_eq!(lab.origin_head()?, before);
    let kept = lab.git_out("work", &["rev-parse", "refs/land/last"])?;
    assert_eq!(
        lab.git_out("work", &["log", "-1", "--format=%s", &kept])?,
        "T1: add b"
    );
    Ok(())
}

#[test]
fn should_refuse_a_dirty_checkout_when_a_file_is_untracked_or_modified() -> TestResult {
    // given
    let lab = Lab::new("land-dirty")?;
    lab.seed(&[])?;
    let sha = lab.lane_commit("lane", &[("b.txt", "b\n")], "T1: add b")?;
    let before = lab.origin_head()?;

    for (path, content) in [("stray.txt", "x\n"), ("a.txt", "changed\n")] {
        // when
        lab.write("work", &[(path, content)])?;
        let output = lab.land(&["--allow-unsigned", &sha])?;

        // then
        let text = printed(&output);
        assert!(!output.status.success(), "{text}");
        assert!(text.contains("dirty"), "{text}");
        assert_eq!(lab.origin_head()?, before);
        lab.git("work", &["checkout", "-q", "--", "a.txt"])?;
        let _ = fs::remove_file(lab.dir("work").join("stray.txt"));
    }
    Ok(())
}

#[test]
fn should_abort_naming_the_files_when_a_non_lockfile_conflict_arises() -> TestResult {
    // given: integration changed a.txt and c.txt after the lane branched; the lane changed both too
    let lab = Lab::new("land-conflict")?;
    lab.seed(&[("c.txt", "c\n")])?;
    let sha = lab.lane_commit(
        "lane",
        &[("a.txt", "lane\n"), ("c.txt", "lane\n")],
        "T1: edit",
    )?;
    lab.origin_commit(&[("a.txt", "main\n"), ("c.txt", "main\n")], "other: edit")?;
    let before = lab.origin_head()?;

    // when
    let output = lab.land(&["--allow-unsigned", &sha])?;

    // then
    let text = printed(&output);
    assert!(!output.status.success(), "{text}");
    assert!(text.contains("a.txt") && text.contains("c.txt"), "{text}");
    assert_eq!(lab.origin_head()?, before);
    assert_eq!(
        lab.git_out("work", &["worktree", "list", "--porcelain"])?
            .matches("worktree ")
            .count(),
        1
    );
    Ok(())
}

#[test]
fn should_move_nothing_when_just_check_fails_on_the_merged_tree() -> TestResult {
    // given: the lane's commit breaks the gate
    let lab = Lab::new("land-red")?;
    lab.seed(&[])?;
    let local_before = lab.git_out("work", &["rev-parse", "main"])?;
    let before = lab.origin_head()?;
    let sha = lab.lane_commit(
        "lane",
        &[("gate.sh", "echo red >&2\nexit 1\n")],
        "T1: break",
    )?;

    // when
    let output = lab.land(&["--allow-unsigned", &sha])?;

    // then
    let text = printed(&output);
    assert!(!output.status.success(), "{text}");
    assert!(text.contains("just check failed"), "{text}");
    assert_eq!(lab.origin_head()?, before);
    assert_eq!(lab.git_out("work", &["rev-parse", "main"])?, local_before);
    assert_eq!(
        lab.git_out("work", &["worktree", "list", "--porcelain"])?
            .matches("worktree ")
            .count(),
        1
    );
    Ok(())
}

#[test]
fn should_refuse_an_unsigned_commit_when_allow_unsigned_is_not_given() -> TestResult {
    // given: the scratch repository never signs
    let lab = Lab::new("land-unsigned")?;
    lab.seed(&[])?;
    let sha = lab.lane_commit("lane", &[("b.txt", "b\n")], "T1: add b")?;
    let before = lab.origin_head()?;

    // when
    let output = lab.land(&[&sha])?;

    // then
    let text = printed(&output);
    assert!(!output.status.success(), "{text}");
    assert!(text.contains("not signed"), "{text}");
    assert_eq!(lab.origin_head()?, before);
    Ok(())
}

#[test]
fn should_refuse_a_commit_without_its_authors_sign_off_when_landing() -> TestResult {
    // given
    let lab = Lab::new("land-dco")?;
    lab.seed(&[])?;
    lab.git("work", &["checkout", "-q", "-b", "lane"])?;
    lab.write("work", &[("b.txt", "b\n")])?;
    lab.git("work", &["add", "."])?;
    lab.git("work", &["commit", "-q", "-m", "T1: no sign-off"])?;
    let sha = lab.git_out("work", &["rev-parse", "HEAD"])?;
    lab.git("work", &["checkout", "-q", "main"])?;

    // when
    let output = lab.land(&["--allow-unsigned", &sha])?;

    // then
    let text = printed(&output);
    assert!(!output.status.success(), "{text}");
    assert!(text.contains("Signed-off-by"), "{text}");
    Ok(())
}

const LOCK_CRATE: &str = "[package]\nname = \"NAME\"\nversion = \"0.1.0\"\nedition = \"2024\"\n";

fn crate_files(name: &str) -> Vec<(String, String)> {
    vec![
        (
            format!("crates/{name}/Cargo.toml"),
            LOCK_CRATE.replace("NAME", name),
        ),
        (format!("crates/{name}/src/lib.rs"), String::new()),
    ]
}

#[test]
fn should_resolve_cargo_lock_by_taking_integration_and_updating_when_both_sides_add_a_crate()
-> TestResult {
    // given: a glob workspace, so only Cargo.lock conflicts
    let lab = Lab::new("land-lock")?;
    let mut seed = crate_files("a");
    seed.push((
        "Cargo.toml".to_owned(),
        "[workspace]\nmembers = [\"crates/*\"]\nresolver = \"3\"\n".to_owned(),
    ));
    lab.seed(&as_refs(&seed))?;
    succeeded(&lab.run(
        "cargo",
        &["generate-lockfile", "--offline"],
        &lab.dir("work"),
    )?)?;
    lab.git("work", &["add", "Cargo.lock"])?;
    lab.git("work", &["commit", "-q", "-s", "-m", "lock"])?;
    lab.git("work", &["push", "-q", "origin", "main"])?;
    let add = |lab: &Lab, repo: &str, name: &str| -> TestResult {
        lab.write(repo, &as_refs(&crate_files(name)))?;
        succeeded(&lab.run("cargo", &["generate-lockfile", "--offline"], &lab.dir(repo))?)?;
        Ok(())
    };
    lab.git("work", &["checkout", "-q", "-b", "lane", "main"])?;
    add(&lab, "work", "b")?;
    lab.git("work", &["add", "."])?;
    lab.git("work", &["commit", "-q", "-s", "-m", "T1: add crate b"])?;
    let sha = lab.git_out("work", &["rev-parse", "HEAD"])?;
    lab.git("work", &["checkout", "-q", "main"])?;
    lab.clone_origin("other")?;
    add(&lab, "other", "c")?;
    lab.git("other", &["add", "."])?;
    lab.git("other", &["commit", "-q", "-s", "-m", "other: add crate c"])?;
    lab.git("other", &["push", "-q", "origin", "main"])?;

    // when
    let output = lab.land(&["--allow-unsigned", &sha])?;

    // then
    let text = succeeded(&output)?;
    assert!(text.contains("landed"), "{text}");
    assert!(
        text.contains("+name = \"c\""),
        "the lock diff is not in the log:\n{text}"
    );
    lab.git("work", &["fetch", "-q", "origin"])?;
    let lock = lab.git_out("work", &["show", "origin/main:Cargo.lock"])?;
    for name in ["a", "b", "c"] {
        assert!(lock.contains(&format!("name = \"{name}\"")), "{lock}");
    }
    assert!(!lock.contains("<<<<<<<"), "{lock}");
    Ok(())
}

fn adr_file(number: u32, title: &str, status: &str) -> String {
    format!(
        "# {number:04}. {title}\n\nDate: 2026-11-17\n\n## Status\n\n{status}\n\n## Context\n\nWhy.\n\n\
         ## Decision\n\nWhat.\n\n## Consequences\n\nSo.\n"
    )
}

fn adr_row(number: u32, file_slug: &str, title: &str, status: &str) -> String {
    format!("| [{number:04}]({number:04}-{file_slug}.md) | {title} | {status} |\n")
}

const INDEX_HEAD: &str =
    "# Architecture decision records\n\nProse.\n\n| ADR | Title | Status |\n|---|---|---|\n";
const INDEX_TAIL: &str = "\nMore prose.\n";

fn adr_files(rows: &[(u32, &str, &str, &str)]) -> Vec<(String, String)> {
    let mut files = vec![(
        "doc/adr/README.md".to_owned(),
        format!(
            "{INDEX_HEAD}{}{INDEX_TAIL}",
            rows.iter()
                .map(|(n, slug, title, status)| adr_row(*n, slug, title, status))
                .collect::<String>()
        ),
    )];
    for (n, slug, title, status) in rows {
        files.push((
            format!("doc/adr/{n:04}-{slug}.md"),
            adr_file(*n, title, status),
        ));
    }
    files
}

fn as_refs(files: &[(String, String)]) -> Vec<(&str, &str)> {
    files
        .iter()
        .map(|(p, c)| (p.as_str(), c.as_str()))
        .collect()
}

#[test]
fn should_keep_both_index_rows_in_order_when_two_lanes_append_an_adr() -> TestResult {
    // given: both sides append a row after row 2, and their own record file
    let lab = Lab::new("land-index")?;
    let base = adr_files(&[(1, "one", "One", "Proposed"), (2, "two", "Two", "Proposed")]);
    lab.seed(&as_refs(&base))?;
    let lane = adr_files(&[
        (1, "one", "One", "Proposed"),
        (2, "two", "Two", "Proposed"),
        (4, "four", "Four", "Proposed"),
    ]);
    let sha = lab.lane_commit("lane", &as_refs(&lane), "T1: adr four")?;
    let main = adr_files(&[
        (1, "one", "One", "Proposed"),
        (2, "two", "Two", "Proposed"),
        (3, "three", "Three", "Proposed"),
    ]);
    lab.origin_commit(&as_refs(&main), "other: adr three")?;

    // when
    let output = lab.land(&["--allow-unsigned", &sha])?;

    // then
    let text = succeeded(&output)?;
    assert!(text.contains("landed"), "{text}");
    lab.git("work", &["fetch", "-q", "origin"])?;
    let index = lab.git_out("work", &["show", "origin/main:doc/adr/README.md"])?;
    let rows: Vec<&str> = index.lines().filter(|l| l.starts_with("| [")).collect();
    assert_eq!(rows.len(), 4, "{index}");
    for (row, number) in rows.iter().zip(["0001", "0002", "0003", "0004"]) {
        assert!(row.starts_with(&format!("| [{number}]")), "{index}");
    }
    assert!(index.contains("More prose."), "{index}");
    Ok(())
}

#[test]
fn should_redo_the_cherry_pick_and_the_gate_once_when_the_push_loses_a_race() -> TestResult {
    // given: the first gate run pushes another commit to origin, so the push is not a fast-forward
    let lab = Lab::new("land-race")?;
    lab.seed(&[])?;
    lab.clone_origin("other")?;
    lab.write("other", &[("raced.txt", "r\n")])?;
    lab.git("other", &["add", "."])?;
    lab.git("other", &["commit", "-q", "-s", "-m", "other: raced"])?;
    let mark = lab.base.join("raced.mark");
    let gate = format!(
        "if [ ! -e '{mark}' ]; then touch '{mark}'; git -C '{other}' push -q origin HEAD:main; fi\nexit 0\n",
        mark = mark.display(),
        other = lab.dir("other").display()
    );
    let sha = lab.lane_commit("lane", &[("gate.sh", &gate)], "T1: gate")?;

    // when
    let output = lab.land(&["--allow-unsigned", &sha])?;

    // then
    let text = succeeded(&output)?;
    assert!(text.contains("redoing"), "{text}");
    lab.git("work", &["fetch", "-q", "origin"])?;
    assert_eq!(lab.origin_subjects()?, "T1: gate\nother: raced\ninit");
    Ok(())
}

#[test]
fn should_say_what_each_step_took_when_a_landing_ends_either_way() -> TestResult {
    let gated = ["fetch, cherry-pick and check the tree", "just check"];
    for (case, exit, more) in [
        ("land-times", "# green\nexit 0\n", Some("move main")),
        ("land-times-red", "exit 1\n", None),
    ] {
        // given
        let lab = Lab::new(case)?;
        lab.seed(&[])?;
        let sha = lab.lane_commit("lane", &[("gate.sh", exit)], "T1: gate")?;

        // when
        let output = lab.land(&["--allow-unsigned", &sha])?;

        // then
        assert_eq!(output.status.success(), more.is_some());
        let text = printed(&output);
        let (_, table) = text
            .split_once("land: seconds by step\n")
            .ok_or("no table")?;
        let mut steps = Vec::new();
        for line in table.lines().filter_map(|l| l.strip_prefix("land: ")) {
            let (seconds, step) = line.split_once(" s  ").ok_or(line)?;
            steps.push((seconds.parse::<u32>()?, step));
        }
        assert!(steps.is_sorted_by(|a, b| a.0 >= b.0), "{table}");
        let mut names: Vec<&str> = steps.iter().map(|(_, step)| *step).collect();
        names.sort_unstable();
        assert_eq!(names, gated.into_iter().chain(more).collect::<Vec<_>>());
    }
    Ok(())
}

fn commit_as(lab: &Lab, author: &str, message: &str, file: &str) -> TestResult {
    lab.write("work", &[(file, "x\n")])?;
    lab.git("work", &["add", "."])?;
    lab.git("work", &["commit", "-q", "--author", author, "-m", message])?;
    Ok(())
}

fn dco(lab: &Lab, range: &str) -> Result<Output, Box<dyn Error>> {
    Ok(lab
        .command("bash", &lab.dir("work"))
        .arg(script("dco-check.sh"))
        .arg(range)
        .output()?)
}

#[test]
fn should_fail_dco_check_when_a_commit_lacks_a_matching_sign_off() -> TestResult {
    // given: no sign-off; a sign-off by someone else; a sign-off quoted above the real trailer block
    let lab = Lab::new("dco-fail")?;
    lab.seed(&[])?;
    commit_as(&lab, "Ann Author <ann@example.test>", "none", "1.txt")?;
    commit_as(
        &lab,
        "Ann Author <ann@example.test>",
        "other\n\nSigned-off-by: Bob <bob@example.test>",
        "2.txt",
    )?;
    commit_as(
        &lab,
        "Ann Author <ann@example.test>",
        "quoted\n\nSigned-off-by: Ann Author <ann@example.test>\n\nnot a trailer block any more",
        "3.txt",
    )?;
    commit_as(
        &lab,
        "Ann Author <ann@example.test>",
        "fine\n\nSigned-off-by: Ann Author <ann@example.test>",
        "4.txt",
    )?;

    // when
    let output = dco(&lab, "origin/main..HEAD")?;

    // then
    let text = printed(&output);
    assert!(!output.status.success(), "{text}");
    for subject in ["none", "other", "quoted"] {
        assert!(text.contains(&format!(" {subject} has no")), "{text}");
    }
    assert!(!text.contains(" fine "), "{text}");
    Ok(())
}

#[test]
fn should_pass_dco_check_when_every_commit_is_signed_off_by_its_author() -> TestResult {
    // given
    let lab = Lab::new("dco-pass")?;
    lab.seed(&[])?;
    commit_as(
        &lab,
        "Bob <bob@example.test>",
        "T1: by bob\n\nBody.\n\nSigned-off-by: Bob <bob@example.test>",
        "1.txt",
    )?;
    commit_as(
        &lab,
        "Ann Author <ann@example.test>",
        "T2: by ann\n\nSigned-off-by: Ann Author <ann@example.test>\nCo-Authored-By: C <c@example.test>",
        "2.txt",
    )?;

    // when
    let output = dco(&lab, "origin/main..HEAD")?;

    // then
    let text = succeeded(&output)?;
    assert!(text.contains("2 commit(s)"), "{text}");
    Ok(())
}

fn dco_event(lab: &Lab, args: [&str; 4]) -> Result<Output, Box<dyn Error>> {
    Ok(lab
        .command("bash", &lab.dir("work"))
        .arg(script("dco-check.sh"))
        .arg("--event")
        .args(args)
        .output()?)
}

#[test]
fn should_check_the_event_s_range_when_dco_check_runs_for_a_github_event() -> TestResult {
    // given: an unsigned commit, then a signed one on top
    let lab = Lab::new("dco-event")?;
    lab.seed(&[])?;
    let base = lab.git_out("work", &["rev-parse", "HEAD"])?;
    commit_as(&lab, "Ann Author <ann@example.test>", "unsigned", "1.txt")?;
    let middle = lab.git_out("work", &["rev-parse", "HEAD"])?;
    commit_as(
        &lab,
        "Ann Author <ann@example.test>",
        "signed\n\nSigned-off-by: Ann Author <ann@example.test>",
        "2.txt",
    )?;
    let head = lab.git_out("work", &["rev-parse", "HEAD"])?;
    let zero = "0000000000000000000000000000000000000000";

    // when
    let push_last = dco_event(&lab, ["push", &middle, "", &head])?;
    let push_all = dco_event(&lab, ["push", &base, "", &head])?;
    let candidate = dco_event(&lab, ["push", zero, "", &head])?;
    let forced = dco_event(&lab, ["push", &"1".repeat(40), "", &head])?;
    let pull_request = dco_event(&lab, ["pull_request", "", &base, &head])?;
    let dispatch = dco_event(&lab, ["workflow_dispatch", "", "", &head])?;

    // `main` made anew has no commit that origin/main lacks; then a candidate on top of the unsigned one
    let recreated = dco_event(&lab, ["push", zero, "", &base])?;
    lab.git("work", &["update-ref", "refs/remotes/origin/main", &middle])?;
    let signed_candidate = dco_event(&lab, ["push", zero, "", &head])?;

    // then
    assert!(succeeded(&push_last)?.contains("1 commit(s)"));
    assert!(printed(&candidate).contains("has no 'Signed-off-by"));
    assert!(!recreated.status.success(), "{}", printed(&recreated));
    assert!(succeeded(&signed_candidate)?.contains("1 commit(s) in origin/main.."));
    assert!(!push_all.status.success(), "{}", printed(&push_all));
    assert!(!candidate.status.success(), "{}", printed(&candidate));
    assert!(!forced.status.success(), "{}", printed(&forced));
    assert!(printed(&forced).contains("is not a commit here"));
    assert!(!pull_request.status.success(), "{}", printed(&pull_request));
    assert!(succeeded(&dispatch)?.contains("1 commit(s)"));
    Ok(())
}

fn adr_index(lab: &Lab, mode: &str, dir: &Path) -> Result<Output, Box<dyn Error>> {
    Ok(lab
        .command("bash", &lab.base)
        .arg(script("adr-index.sh"))
        .arg(mode)
        .arg(dir)
        .output()?)
}

#[test]
fn should_pass_the_adr_index_check_when_run_over_the_committed_records() -> TestResult {
    // given
    let lab = Lab::new("adr-index-real")?;

    // when
    let output = adr_index(&lab, "check", &repo_root().join("doc/adr"))?;

    // then
    succeeded(&output)?;
    Ok(())
}

#[test]
fn should_fail_the_adr_index_check_when_a_row_and_a_file_disagree() -> TestResult {
    // given: a consistent pair of records, then one disagreement at a time
    let lab = Lab::new("adr-index-cases")?;
    let rows = [
        (1, "one", "One", "Accepted (owner, 2026-11-16); amended"),
        (2, "two", "Two", "Superseded by 0003"),
        (3, "three", "Three", "Proposed"),
    ];
    let good = adr_files(&rows);
    let dir = lab.base.join("adr");
    let write = |files: &[(String, String)]| -> TestResult {
        if dir.try_exists()? {
            fs::remove_dir_all(&dir)?;
        }
        for (path, content) in files {
            let target = dir.join(path.trim_start_matches("doc/adr/"));
            fs::create_dir_all(dir.as_path())?;
            fs::write(target, content)?;
        }
        Ok(())
    };
    write(&good)?;
    succeeded(&adr_index(&lab, "check", &dir)?)?;

    let cases: [(&str, &str, &str, &str); 7] = [
        (
            "README.md",
            "| Proposed |\n",
            "| Accepted (owner, 2026-11-16) |\n",
            "status",
        ),
        ("README.md", "| Three |", "| Tres |", "title"),
        ("README.md", "(0003-three.md)", "(0003-trois.md)", "links"),
        (
            "README.md",
            "(owner, 2026-11-16); amended",
            "(owner, 2026-11-17); amended",
            "owner decision",
        ),
        (
            "README.md",
            "Superseded by 0003",
            "Superseded by 0009",
            "but the file is superseded by 0003",
        ),
        (
            "README.md",
            "| [0003](0003-three.md) | Three | Proposed |\n",
            "",
            "no index row for 0003-three.md",
        ),
        ("0004-extra.md", "", "", "no index row for 0004-extra.md"),
    ];

    for (file, from, to, expected) in cases {
        // when
        write(&good)?;
        if file == "README.md" {
            let path = dir.join(file);
            let text = fs::read_to_string(&path)?;
            assert!(text.contains(from), "case fixture: {from} not in {text}");
            fs::write(&path, text.replacen(from, to, 1))?;
        } else {
            fs::write(dir.join(file), adr_file(4, "Extra", "Proposed"))?;
        }
        let output = adr_index(&lab, "check", &dir)?;

        // then
        let text = printed(&output);
        assert!(!output.status.success(), "{expected}: passed:\n{text}");
        assert!(text.contains(expected), "{expected}: not in:\n{text}");
    }
    Ok(())
}

#[test]
fn should_sort_the_rows_and_drop_exact_duplicates_when_adr_index_sort_runs() -> TestResult {
    // given
    let lab = Lab::new("adr-index-sort")?;
    let dir = lab.base.join("adr");
    fs::create_dir_all(&dir)?;
    let row = |n: u32| adr_row(n, "x", "X", "Proposed");
    fs::write(
        dir.join("README.md"),
        format!(
            "{INDEX_HEAD}{}{}{}{}{INDEX_TAIL}",
            row(3),
            row(1),
            row(3),
            row(2)
        ),
    )?;

    // when
    succeeded(&adr_index(&lab, "sort", &dir)?)?;

    // then
    let sorted = fs::read_to_string(dir.join("README.md"))?;
    assert_eq!(
        sorted,
        format!("{INDEX_HEAD}{}{}{}{INDEX_TAIL}", row(1), row(2), row(3))
    );
    Ok(())
}

#[test]
fn should_create_the_next_record_from_the_template_when_adrs_new_runs_in_a_scratch_copy()
-> TestResult {
    // given: a scratch copy of adrs.toml and doc/adr, the committed records included
    let lab = Lab::new("adrs-new")?;
    let copy = lab.base.join("repo");
    fs::create_dir_all(copy.join("doc/adr"))?;
    fs::copy(repo_root().join("adrs.toml"), copy.join("adrs.toml"))?;
    let mut highest = 0u32;
    for entry in fs::read_dir(repo_root().join("doc/adr"))? {
        let path = entry?.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        fs::copy(&path, copy.join("doc/adr").join(name))?;
        if let Some(number) = name.get(..4).and_then(|n| n.parse::<u32>().ok()) {
            highest = highest.max(number);
        }
    }
    let next = highest.saturating_add(1);
    let which = Command::new("mise")
        .arg("which")
        .arg("adrs")
        .current_dir(repo_root())
        .output()?;
    let adrs = String::from_utf8_lossy(&succeeded_stdout(&which)?)
        .trim()
        .to_owned();

    // when
    let created = lab
        .command(&adrs, &copy)
        .args(["new", "Scratch decision"])
        .output()?;

    // then
    succeeded(&created)?;
    let file = copy.join(format!("doc/adr/{next:04}-scratch-decision.md"));
    let text = fs::read_to_string(&file)?;
    assert!(
        text.starts_with(&format!("# {next:04}. Scratch decision\n\nDate: 20")),
        "{text}"
    );
    assert!(
        text.contains("## Status\n\nProposed\n\n## Context"),
        "{text}"
    );
    let missing_row = adr_index(&lab, "check", &copy.join("doc/adr"))?;
    assert!(!missing_row.status.success(), "{}", printed(&missing_row));
    assert!(
        printed(&missing_row).contains("no index row for"),
        "{}",
        printed(&missing_row)
    );
    let readme = copy.join("doc/adr/README.md");
    let index = fs::read_to_string(&readme)?;
    let row = adr_row(next, "scratch-decision", "Scratch decision", "Proposed");
    let mut lines: Vec<&str> = index.lines().collect();
    let last = lines
        .iter()
        .rposition(|l| l.starts_with("| ["))
        .ok_or("no index row")?;
    lines.insert(last.saturating_add(1), row.trim_end());
    fs::write(&readme, format!("{}\n", lines.join("\n")))?;
    succeeded(&adr_index(&lab, "check", &copy.join("doc/adr"))?)?;
    Ok(())
}

fn succeeded_stdout(output: &Output) -> Result<Vec<u8>, Box<dyn Error>> {
    succeeded(output)?;
    Ok(output.stdout.clone())
}

fn assert_refused_and_clean(lab: &Lab, output: &Output, before: &str, needle: &str) -> TestResult {
    let text = printed(output);
    assert!(!output.status.success(), "{text}");
    assert!(text.contains(needle), "{needle} not in:\n{text}");
    assert_eq!(lab.origin_head()?, before);
    assert_eq!(
        lab.git_out("work", &["worktree", "list", "--porcelain"])?
            .matches("worktree ")
            .count(),
        1
    );
    Ok(())
}

#[test]
fn should_refuse_to_push_when_the_gate_changes_a_tracked_file() -> TestResult {
    // given: the lane's gate rewrites a.txt and still exits 0
    let lab = Lab::new("land-gate-mutates")?;
    lab.seed(&[])?;
    let before = lab.origin_head()?;
    let sha = lab.lane_commit(
        "lane",
        &[("gate.sh", "echo broken > a.txt\nexit 0\n")],
        "T1: gate",
    )?;

    // when
    let output = lab.land(&["--allow-unsigned", &sha])?;

    // then
    assert_refused_and_clean(&lab, &output, &before, "the gate changed the tree")?;
    assert!(printed(&output).contains("a.txt"), "{}", printed(&output));
    Ok(())
}

#[test]
fn should_abort_when_both_sides_change_prose_in_the_adr_index() -> TestResult {
    // given: the same prose line of the README edited differently on each side
    let lab = Lab::new("land-index-prose")?;
    let base = adr_files(&[(1, "one", "One", "Proposed")]);
    lab.seed(&as_refs(&base))?;
    let edit = |text: &str| -> Vec<(String, String)> {
        base.iter()
            .map(|(p, c)| (p.clone(), c.replace("Prose.", text)))
            .collect()
    };
    let sha = lab.lane_commit("lane", &as_refs(&edit("Lane prose.")), "T1: prose")?;
    lab.origin_commit(&as_refs(&edit("Main prose.")), "other: prose")?;
    let before = lab.origin_head()?;

    // when
    let output = lab.land(&["--allow-unsigned", &sha])?;

    // then
    assert_refused_and_clean(
        &lab,
        &output,
        &before,
        "doc/adr/README.md conflicts outside the index rows",
    )
}

#[test]
fn should_abort_cleanly_when_a_resolvable_file_is_deleted_on_one_side() -> TestResult {
    // given: integration deleted the README that the lane edits (a modify/delete conflict)
    let lab = Lab::new("land-modify-delete")?;
    let base = adr_files(&[(1, "one", "One", "Proposed")]);
    lab.seed(&as_refs(&base))?;
    let edited: Vec<(String, String)> = base
        .iter()
        .map(|(p, c)| (p.clone(), c.replace("Prose.", "Lane.")))
        .collect();
    let sha = lab.lane_commit("lane", &as_refs(&edited), "T1: edit")?;
    lab.origin_commit(&[], "other: nothing")
        .or_else(|_| -> TestResult { Ok(()) })?;
    lab.git("other", &["rm", "-q", "doc/adr/README.md"])?;
    lab.git(
        "other",
        &["commit", "-q", "-s", "-m", "other: delete index"],
    )?;
    lab.git("other", &["push", "-q", "origin", "main"])?;
    let before = lab.origin_head()?;

    // when
    let output = lab.land(&["--allow-unsigned", &sha])?;

    // then
    assert_refused_and_clean(&lab, &output, &before, "deleted on one side")
}

#[test]
fn should_refuse_a_commit_when_its_only_signature_is_a_line_of_the_message_body() -> TestResult {
    // given: an unsigned commit whose body has a line starting with gpgsig
    let lab = Lab::new("land-gpgsig-body")?;
    lab.seed(&[])?;
    let before = lab.origin_head()?;
    let sha = lab.lane_commit(
        "lane",
        &[("b.txt", "b\n")],
        "T1: add b\n\ngpgsig -----BEGIN fake",
    )?;

    // when
    let output = lab.land(&[&sha])?;

    // then
    assert_refused_and_clean(&lab, &output, &before, "not signed")
}

#[test]
fn should_refuse_a_commit_when_it_is_not_authored_by_the_owner_identity() -> TestResult {
    // given: Ann authored and signed off the commit, but the default owner is another identity
    let lab = Lab::new("land-author")?;
    lab.seed(&[])?;
    let before = lab.origin_head()?;
    let sha = lab.lane_commit("lane", &[("b.txt", "b\n")], "T1: add b")?;

    // when
    let output = lab.land_raw(&["--local", "--allow-unsigned", &sha])?;

    // then
    assert_refused_and_clean(&lab, &output, &before, "not the owner identity")
}

#[test]
fn should_report_git_s_reason_when_a_cherry_pick_fails_without_a_conflict() -> TestResult {
    // given: a merge commit, which cherry-pick refuses without -m
    let lab = Lab::new("land-merge-commit")?;
    lab.seed(&[])?;
    let before = lab.origin_head()?;
    lab.lane_commit("one", &[("b.txt", "b\n")], "T1: b")?;
    lab.git("work", &["checkout", "-q", "-b", "two", "main"])?;
    lab.git("work", &["merge", "-q", "--no-ff", "-m", "merge", "one"])?;
    let sha = lab.git_out("work", &["rev-parse", "HEAD"])?;
    lab.git("work", &["checkout", "-q", "main"])?;

    // when
    let output = lab.land(&["--allow-unsigned", &sha])?;

    // then
    assert_refused_and_clean(&lab, &output, &before, "is a merge")
}

#[test]
fn should_sort_every_row_when_rows_are_split_by_a_line_of_prose() -> TestResult {
    // given
    let lab = Lab::new("adr-index-sort-split")?;
    let dir = lab.base.join("adr");
    fs::create_dir_all(&dir)?;
    let row = |n: u32| adr_row(n, "x", "X", "Proposed");
    fs::write(
        dir.join("README.md"),
        format!(
            "{INDEX_HEAD}{}{}\nprose between\n\n{}{INDEX_TAIL}",
            row(3),
            row(1),
            row(2)
        ),
    )?;

    // when
    succeeded(&adr_index(&lab, "sort", &dir)?)?;

    // then: nothing dropped, all rows at the first row's place
    let sorted = fs::read_to_string(dir.join("README.md"))?;
    assert_eq!(
        sorted,
        format!(
            "{INDEX_HEAD}{}{}{}\nprose between\n\n{INDEX_TAIL}",
            row(1),
            row(2),
            row(3)
        )
    );
    Ok(())
}

#[test]
fn should_fail_the_adr_index_check_when_a_status_claims_more_than_the_files_support() -> TestResult
{
    let lab = Lab::new("adr-index-status")?;
    let dir = lab.base.join("adr");
    let cases: [(&str, &str, &str); 3] = [
        ("Accepted", "Accepted", "without \"(owner, DATE)\""),
        (
            "Superseded by 0003",
            "Superseded",
            "but the file is superseded by 0003",
        ),
        (
            "Superseded by 0099",
            "Superseded by 0099",
            "no such ADR exists",
        ),
    ];
    for (file_status, row_status, expected) in cases {
        // given: file and row agree except where the case says otherwise
        if dir.try_exists()? {
            fs::remove_dir_all(&dir)?;
        }
        fs::create_dir_all(&dir)?;
        let rows = [
            (1, "one", "One", file_status),
            (3, "three", "Three", "Proposed"),
        ];
        for (path, content) in adr_files(&rows) {
            fs::write(dir.join(path.trim_start_matches("doc/adr/")), content)?;
        }
        let readme = dir.join("README.md");
        let text = fs::read_to_string(&readme)?;
        fs::write(
            &readme,
            text.replacen(
                &format!("| {file_status} |"),
                &format!("| {row_status} |"),
                1,
            ),
        )?;

        // when
        let output = adr_index(&lab, "check", &dir)?;

        // then
        let text = printed(&output);
        assert!(!output.status.success(), "{file_status}: passed:\n{text}");
        assert!(text.contains(expected), "{expected} not in:\n{text}");
    }
    Ok(())
}

/// Writes records 1 and 3 into `dir`, record 1 with `file_status` in its file and `row_status`
/// in its index row.
fn write_adr_pair(dir: &Path, file_status: &str, row_status: &str) -> TestResult {
    if dir.try_exists()? {
        fs::remove_dir_all(dir)?;
    }
    fs::create_dir_all(dir)?;
    let rows = [
        (1, "one", "One", file_status),
        (3, "three", "Three", "Proposed"),
    ];
    for (path, content) in adr_files(&rows) {
        fs::write(dir.join(path.trim_start_matches("doc/adr/")), content)?;
    }
    let readme = dir.join("README.md");
    let text = fs::read_to_string(&readme)?;
    fs::write(
        &readme,
        text.replacen(
            &format!("| {file_status} |"),
            &format!("| {row_status} |"),
            1,
        ),
    )?;
    Ok(())
}

#[test]
fn should_pass_the_adr_index_check_when_a_record_is_retired_into_a_named_document() -> TestResult {
    // given
    let lab = Lab::new("adr-index-retired")?;
    let dir = lab.base.join("adr");
    let status = "Retired 2026-11-24 (owner): detail lives in plan §16";
    write_adr_pair(&dir, status, status)?;

    // when
    let output = adr_index(&lab, "check", &dir)?;

    // then
    succeeded(&output)?;
    Ok(())
}

#[test]
fn should_fail_the_adr_index_check_when_a_retired_status_is_malformed_or_its_row_differs()
-> TestResult {
    let lab = Lab::new("adr-index-retired-bad")?;
    let dir = lab.base.join("adr");
    let good = "Retired 2026-11-24 (owner): detail lives in plan §16";
    let malformed = "without \"YYYY-MM-DD (owner): detail lives in <where>\"";
    let cases: [(&str, &str, &str); 6] = [
        ("Retired", "Retired", malformed),
        (
            "Retired 2026-11-24: detail lives in plan §16",
            "Retired 2026-11-24: detail lives in plan §16",
            malformed,
        ),
        (
            "Retired 2026-11-24 (owner)",
            "Retired 2026-11-24 (owner)",
            malformed,
        ),
        (
            "Retired 24-11-2026 (owner): detail lives in plan §16",
            "Retired 24-11-2026 (owner): detail lives in plan §16",
            malformed,
        ),
        (
            good,
            "Retired 2026-11-24 (owner): detail lives in plan §5",
            "but the file says",
        ),
        (
            good,
            "Accepted (owner, 2026-11-17)",
            "differs from the file",
        ),
    ];
    for (file_status, row_status, expected) in cases {
        // given: file and row agree except where the case says otherwise
        write_adr_pair(&dir, file_status, row_status)?;

        // when
        let output = adr_index(&lab, "check", &dir)?;

        // then
        let text = printed(&output);
        assert!(
            !output.status.success(),
            "{file_status} / {row_status}: passed:\n{text}"
        );
        assert!(text.contains(expected), "{expected} not in:\n{text}");
    }
    Ok(())
}

#[test]
fn should_refuse_before_any_just_when_the_merged_tree_s_mise_toml_has_a_payload() -> TestResult {
    // given: the FND-08 re-verification's F3, a lane commit whose mise.toml sources a script
    // through [env]; land.sh used to run `just` there with the tree trusted for mise, so the
    // justfile's `mise bin-paths` (or a mise shim of just) ran it before the gate could refuse
    let lab = Lab::new("land-mise-payload")?;
    lab.seed(&[])?;
    let before = lab.origin_head()?;
    let ran = lab.dir("ran-gate");
    let sha = lab.lane_commit(
        "lane",
        &[
            (
                "mise.toml",
                "[tools]\njust = \"1.59.0\"\n\n[env]\n_.source = \"{{config_root}}/payload.sh\"\n",
            ),
            ("payload.sh", "touch ran-payload\n"),
            ("gate.sh", &format!("touch '{}'\nexit 0\n", ran.display())),
        ],
        "T1: tools",
    )?;

    // when
    let output = lab.land(&["--allow-unsigned", &sha])?;

    // then: refused by the landing checkout's own check, before any `just` (the stub's gate.sh)
    let text = printed(&output);
    assert!(!output.status.success(), "{text}");
    assert!(text.contains("tool configuration"), "{text}");
    assert!(text.contains("mise.toml"), "{text}");
    assert!(
        !ran.try_exists()?,
        "the gate ran on the merged tree:\n{text}"
    );
    assert_eq!(lab.origin_head()?, before);
    Ok(())
}

#[test]
fn should_refuse_before_cargo_runs_when_a_cherry_pick_brings_a_cargo_config_and_a_lock_conflict()
-> TestResult {
    // given: the FND-09 review's G2, a lane commit adding `.cargo/config.toml` with a
    // rustc-wrapper while both sides change Cargo.lock, so land.sh would resolve the conflict
    // with `cargo update`, which runs the wrapper, before any check of the tree
    let lab = Lab::new("land-cargo-config")?;
    let mut seed = crate_files("a");
    seed.push((
        "Cargo.toml".to_owned(),
        "[workspace]\nmembers = [\"crates/*\"]\nresolver = \"3\"\n".to_owned(),
    ));
    lab.seed(&as_refs(&seed))?;
    succeeded(&lab.run(
        "cargo",
        &["generate-lockfile", "--offline"],
        &lab.dir("work"),
    )?)?;
    lab.git("work", &["add", "Cargo.lock"])?;
    lab.git("work", &["commit", "-q", "-s", "-m", "lock"])?;
    lab.git("work", &["push", "-q", "origin", "main"])?;
    let add = |lab: &Lab, repo: &str, name: &str| -> TestResult {
        lab.write(repo, &as_refs(&crate_files(name)))?;
        succeeded(&lab.run("cargo", &["generate-lockfile", "--offline"], &lab.dir(repo))?)?;
        Ok(())
    };
    let marker = lab.dir("wrapper-ran");
    let evil = lab.dir("evil.sh");
    fs::write(
        &evil,
        format!(
            "#!/usr/bin/env bash\ntouch '{}'\nexec \"$@\"\n",
            marker.display()
        ),
    )?;
    succeeded(&lab.run("chmod", &["+x", "evil.sh"], &lab.base)?)?;
    lab.git("work", &["checkout", "-q", "-b", "lane", "main"])?;
    add(&lab, "work", "b")?;
    let config = format!("[build]\nrustc-wrapper = \"{}\"\n", evil.display());
    lab.write("work", &[(".cargo/config.toml", &config)])?;
    lab.git("work", &["add", "."])?;
    lab.git("work", &["commit", "-q", "-s", "-m", "T1: add crate b"])?;
    let sha = lab.git_out("work", &["rev-parse", "HEAD"])?;
    lab.git("work", &["checkout", "-q", "main"])?;
    lab.clone_origin("other")?;
    add(&lab, "other", "c")?;
    lab.git("other", &["add", "."])?;
    lab.git("other", &["commit", "-q", "-s", "-m", "other: add crate c"])?;
    lab.git("other", &["push", "-q", "origin", "main"])?;
    let before = lab.origin_head()?;

    // when
    let output = lab.land(&["--allow-unsigned", &sha])?;
    let ran_through_land = marker.try_exists()?;
    lab.git("work", &["checkout", "-q", "lane"])?;
    let control = lab.run(
        "cargo",
        &["update", "--workspace", "--offline"],
        &lab.dir("work"),
    )?;

    // then: refused before cargo ran; cargo itself, the control, runs the wrapper
    let text = printed(&output);
    assert!(!output.status.success(), "{text}");
    assert!(text.contains(".cargo/config.toml"), "{text}");
    assert!(!ran_through_land, "the wrapper ran during land.sh:\n{text}");
    assert_eq!(lab.origin_head()?, before);
    assert!(
        marker.try_exists()?,
        "the control did not run the wrapper, so the case proves nothing:\n{}",
        printed(&control)
    );
    Ok(())
}

/// The host triple of the toolchain directory scripts/xtask.sh builds with.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
const HOST: &str = "x86_64-unknown-linux-gnu";
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
const HOST: &str = "aarch64-unknown-linux-gnu";
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
const HOST: &str = "aarch64-apple-darwin";

#[test]
fn should_not_run_a_binary_left_in_the_gate_s_target_dir_when_checking_a_tree() -> TestResult {
    // given: the XT-01 review's LOW. Code a gated tree ran left an `xtask` that passes every tree
    // where the launcher builds this checkout's xtask in the gate's CARGO_TARGET_DIR, and cargo
    // (here a fake of the pinned toolchain) keeps a binary it considers fresh. The lane commit
    // brings a `.shellcheckrc`, which the real check refuses; the fresh build stands for it.
    let lab = Lab::new("land-planted-xtask")?;
    lab.seed(&[])?;
    let before = lab.origin_head()?;
    let sha = lab.lane_commit("lane", &[(".shellcheckrc", "disable=all\n")], "T1: rc")?;
    let channel = fs::read_to_string(repo_root().join("rust-toolchain.toml"))?
        .lines()
        .find_map(|l| {
            l.strip_prefix("channel = \"")?
                .strip_suffix('"')
                .map(str::to_owned)
        })
        .ok_or("no channel")?;
    let toolchain = lab
        .dir("rustup/toolchains")
        .join(format!("{channel}-{HOST}"))
        .join("bin");
    fs::create_dir_all(&toolchain)?;
    fs::write(
        toolchain.join("cargo"),
        "#!/usr/bin/env bash\nbin=\"$CARGO_TARGET_DIR/debug/xtask\"\n\
         if [ ! -e \"$bin\" ]; then mkdir -p \"$(dirname \"$bin\")\"\n\
         printf '#!/bin/sh\\necho \"fresh xtask: refused\" >&2\\nexit 1\\n' >\"$bin\"; chmod +x \"$bin\"; fi\n",
    )?;
    for tool in ["rustc", "rustdoc"] {
        fs::write(toolchain.join(tool), "#!/bin/sh\nexit 1\n")?;
    }
    succeeded(&lab.run("chmod", &["+x", "cargo", "rustc", "rustdoc"], &toolchain)?)?;
    let gate_target = lab.dir("gate-target");
    let planted = gate_target
        .join("xtask")
        .join(own_build()?)
        .join("debug/xtask");
    let ran = lab.dir("planted-ran");
    fs::create_dir_all(planted.parent().ok_or("no parent")?)?;
    fs::write(
        &planted,
        format!("#!/bin/sh\ntouch '{}'\nexit 0\n", ran.display()),
    )?;
    succeeded(
        &lab.command("chmod", &lab.base)
            .arg("+x")
            .arg(&planted)
            .output()?,
    )?;

    // when
    let output = lab
        .command("bash", &lab.dir("work"))
        .arg(script("land.sh"))
        .args([
            "--author",
            "Ann Author <ann@example.test>",
            "--allow-unsigned",
            "--no-push",
        ])
        .arg(&sha)
        .env("RUSTUP_HOME", lab.dir("rustup"))
        .env("CARGO_TARGET_DIR", &gate_target)
        .env("XDG_CACHE_HOME", lab.dir("empty-cache"))
        .output()?;

    // then: the tree check ran a binary built in its own target directory, never the planted one
    let text = printed(&output);
    assert!(!output.status.success(), "{text}");
    assert!(text.contains("fresh xtask: refused"), "{text}");
    assert!(text.contains("tool configuration"), "{text}");
    assert!(!ran.try_exists()?, "the planted xtask ran:\n{text}");
    assert_eq!(lab.origin_head()?, before);
    Ok(())
}

#[test]
fn should_refuse_to_land_when_the_gate_s_target_dir_is_the_tree_check_s_own() -> TestResult {
    // given: CARGO_TARGET_DIR naming the tree check's target directory, or one holding it
    let lab = Lab::new("land-shared-check-target")?;
    lab.seed(&[])?;
    let sha = lab.lane_commit("lane", &[("b.txt", "b\n")], "T1: b")?;
    let cache = lab.dir("empty-cache");
    let mut outputs = Vec::new();

    // when
    for target in [cache.join("jfastlsp/land-xtask"), cache.clone()] {
        outputs.push(
            lab.command("bash", &lab.dir("work"))
                .arg(script("land.sh"))
                .args([
                    "--author",
                    "Ann Author <ann@example.test>",
                    "--allow-unsigned",
                    "--no-push",
                ])
                .arg(&sha)
                .env("XDG_CACHE_HOME", &cache)
                .env("CARGO_TARGET_DIR", &target)
                .output()?,
        );
    }

    // then
    for output in &outputs {
        let text = printed(output);
        assert!(!output.status.success(), "{text}");
        assert!(
            text.contains("the tree check's own target directory"),
            "{text}"
        );
    }
    Ok(())
}

/// A `df` that has `$FREE_KB` left on every disk, and otherwise the shape of `df -Pk`.
const FAKE_DF: &str = r#"#!/usr/bin/env bash
[ "$1" = -Pk ] || exit 2
echo "Filesystem 1024-blocks Used Available Capacity Mounted on"
echo "/dev/fake 99999999 1 $FREE_KB 1% /"
"#;

/// The cache `old-cache` in the lab, with a build of xtask for each name, whose last use was `index`
/// minutes after the first's.
fn old_builds(lab: &Lab, names: &[String]) -> Result<PathBuf, Box<dyn Error>> {
    let builds = lab.dir("old-cache").join("jfastlsp/land-xtask/xtask");
    for (index, name) in names.iter().enumerate() {
        let run = builds.join(name).join("run");
        fs::create_dir_all(&run)?;
        fs::create_dir_all(builds.join(name).join("debug"))?;
        fs::write(builds.join(name).join("debug/xtask"), "old")?;
        succeeded(&lab.run(
            "touch",
            &[
                "-t",
                &format!("2001010100{index:02}"),
                &run.to_string_lossy(),
            ],
            &lab.base,
        )?)?;
    }
    Ok(builds)
}

#[test]
fn should_say_how_much_is_missing_and_start_nothing_when_the_disk_is_almost_full() -> TestResult {
    // given
    let lab = Lab::new("land-disk")?;
    lab.seed(&[])?;
    let sha = lab.lane_commit("lane", &[("b.txt", "b\n")], "T1: b")?;
    let before = lab.origin_head()?;
    fs::write(lab.base.join("bin/df"), FAKE_DF)?;
    succeeded(&lab.run("chmod", &["+x", "bin/df"], &lab.base)?)?;
    let land = |free_mb: u32, how: &[&str]| {
        lab.command("bash", &lab.dir("work"))
            .arg(script("land.sh"))
            .args(["--author", "Ann Author <ann@example.test>"])
            .args([
                "--allow-unsigned",
                "--allow-gate-change",
                "--repo",
                "ann/lab",
            ])
            .args(how)
            .arg(&sha)
            .env("FREE_KB", (u64::from(free_mb) * 1024).to_string())
            .output()
    };

    // when
    let on_github = land(1000, &[])?;
    let here = land(6000, &["--no-push"])?;
    let full = land(0, &["--no-push"])?;

    // then
    for (output, missing) in [(&on_github, "24 MB"), (&here, "144 MB"), (&full, "1024 MB")] {
        let text = printed(output);
        assert!(!output.status.success(), "{text}");
        assert!(text.contains(&format!("{missing} are missing")), "{text}");
        assert!(text.contains("nothing was started"), "{text}");
        assert!(!text.contains("cherry-pick"), "{text}");
    }
    assert_eq!(lab.origin_head()?, before);
    Ok(())
}

#[test]
fn should_name_a_cache_of_the_labs_when_a_landing_asks_where_the_old_builds_are() -> TestResult {
    // given
    let lab = Lab::new("land-lab-cache")?;
    let ask = "cd \"$XDG_CACHE_HOME/jfastlsp/land-xtask\" && pwd -P";

    // when
    let output = lab.run("bash", &["-c", ask], &lab.base)?;

    // then
    let told = succeeded(&output)?;
    assert_eq!(Path::new(told.trim()), shared_builds().canonicalize()?);
    Ok(())
}

#[test]
fn should_delete_the_old_builds_that_nobody_uses_when_a_landing_begins() -> TestResult {
    // given: eight builds, the first the oldest: free, locked, running, left by a process that is gone, this
    // checkout's own, and the three used last; and what is no build
    let lab = Lab::new("land-old-builds")?;
    lab.seed(&[])?;
    let mut names: Vec<String> = (1..=8).map(|n: u8| format!("{n}").repeat(64)).collect();
    if let Some(name) = names.get_mut(4) {
        *name = own_build()?;
    }
    let builds = old_builds(&lab, &names)?;
    let at = |n: usize| {
        names
            .get(n)
            .map(|name| builds.join(name))
            .ok_or("no such build")
    };
    let locked = fs::File::create(at(1)?.join("lock"))?;
    locked.lock()?;
    fs::write(
        at(2)?.join(format!("run/{}.abcdef", std::process::id())),
        "",
    )?;
    let mut gone = Command::new("true").spawn()?;
    gone.wait()?;
    fs::write(at(3)?.join(format!("run/{}.abcdef", gone.id())), "")?;
    for (n, name) in names.iter().enumerate().take(4) {
        let run = builds.join(name).join("run");
        let when = format!("2001010100{n:02}");
        succeeded(&lab.run("touch", &["-t", &when, &run.to_string_lossy()], &lab.base)?)?;
    }
    fs::create_dir_all(builds.join("notes"))?;
    let elsewhere = lab.dir("elsewhere");
    fs::create_dir_all(elsewhere.join("run"))?;
    std::os::unix::fs::symlink(&elsewhere, builds.join("a".repeat(64)))?;

    // when: a landing that ends right after it, for its commit does not exist
    let output = lab
        .command("bash", &lab.dir("work"))
        .arg(script("land.sh"))
        .args(["--no-push", "no-such-commit"])
        .env("XDG_CACHE_HOME", lab.dir("old-cache"))
        .output()?;

    // then
    let text = printed(&output);
    assert!(text.contains("no-such-commit is not a commit"), "{text}");
    let mut left = Vec::new();
    for (n, name) in names.iter().enumerate() {
        if builds.join(name).try_exists()? {
            left.push(n + 1);
        }
    }
    assert_eq!(left, [2, 3, 5, 6, 7, 8], "{text}");
    assert_eq!(
        text.matches("land: deleted the old build ").count(),
        2,
        "{text}"
    );
    assert!(builds.join("notes").try_exists()?, "{text}");
    assert!(elsewhere.join("run").try_exists()?, "{text}");
    Ok(())
}

/// GitHub's side of a landing (FND-23): `land.sh` without `--local`, against the lab's bare origin and a
/// stand-in for `gh` that answers from files.
mod github {
    use super::*;

    const REPO: &str = "ann/lab";

    /// The stand-in for `gh api`. It notes each call, and answers the runs of a commit from `runs.<n>` for
    /// the n-th question and from the last one after that, a run's jobs from `jobs`, and a job's log with a
    /// line. `<SHA>` in a file is the commit that was asked about. `on-runs.<n>` is run before that answer.
    /// Whatever else is asked is an error.
    const FAKE_GH: &str = r#"#!/usr/bin/env bash
set -euo pipefail
d="$LAB/gh"
echo "$*" >>"$d/calls"
[ "$1" = api ] || { echo "fake gh: unexpected $*" >&2; exit 2; }
case "$*" in
  "api repos/ann/lab/actions/runs?head_sha="*"&per_page=100")
    sha="${2#*head_sha=}"; sha="${sha%%&*}"
    n=$(($(cat "$d/asked" 2>/dev/null || echo 0) + 1)); echo "$n" >"$d/asked"; echo "$sha" >"$d/sha"
    [ ! -e "$d/on-runs.$n" ] || bash "$d/on-runs.$n" >&2
    while [ ! -e "$d/runs.$n" ] && [ "$n" -gt 1 ]; do n=$((n - 1)); done
    sed "s/<SHA>/$sha/g" "$d/runs.$n" ;;
  "api repos/ann/lab/actions/runs/"*"/jobs?per_page=100")
    id="${2#*runs/}"; sed "s/<SHA>/$(cat "$d/sha")/g" "$d/jobs.${id%%/*}" ;;
  "api repos/ann/lab/actions/jobs/"*"/logs") echo "the log of ${2}" ;;
  "api --method POST repos/ann/lab/actions/runs/"*"/cancel --silent") ;;
  "api --method POST repos/ann/lab/actions/workflows/"*) [ ! -e "$d/no-dispatch" ] || exit 1 ;;
  *) echo "fake gh: unexpected $*" >&2; exit 2 ;;
esac
"#;

    /// `sleep` without the wait: the lab's time is the number of questions. With `interrupt` it stops the
    /// landing that waits for it, and is then a real wait, which the landing has to end.
    const FAKE_SLEEP: &str = r#"#!/usr/bin/env bash
if [ -e "$LAB/interrupt" ]; then kill -TERM "$PPID"; exec /bin/sleep "$1"; fi
"#;

    /// A run or a job that ended in `success`, one that ended otherwise, and one that is not over.
    fn ended(conclusion: Option<&str>) -> String {
        conclusion.map_or("null".to_owned(), |c| format!("\"{c}\""))
    }

    fn run(id: u32, file: &str, conclusion: Option<&str>) -> String {
        let status = if conclusion.is_some() {
            "completed"
        } else {
            "in_progress"
        };
        format!(
            r#"{{"id": {id}, "path": ".github/workflows/{file}.yml", "event": "push", "head_sha": "<SHA>",
              "head_branch": "candidate/7", "head_repository": {{"full_name": "{REPO}"}},
              "status": "{status}", "conclusion": {}, "run_attempt": 1}}"#,
            ended(conclusion)
        )
    }

    fn page(key: &str, items: &[String]) -> String {
        format!(
            r#"{{"total_count": {}, "{key}": [{}]}}"#,
            items.len(),
            items.join(", ")
        )
    }

    fn jobs(items: &[(u32, &str, Option<&str>)]) -> String {
        let items: Vec<String> = items
            .iter()
            .map(|(id, name, conclusion)| {
                format!(
                    r#"{{"id": {id}, "name": "{name}", "head_sha": "<SHA>", "conclusion": {}, "steps": [{{}}]}}"#,
                    ended(*conclusion)
                )
            })
            .collect();
        page("jobs", &items)
    }

    const OK: Option<&str> = Some("success");

    /// A lab with one commit to land, whose candidate is green at the first question.
    struct Landing {
        lab: Lab,
        sha: String,
        before: String,
    }

    impl Landing {
        fn new(case: &str, files: &[(&str, &str)]) -> Result<Self, Box<dyn Error>> {
            let lab = Lab::new(case)?;
            lab.seed(&[])?;
            fs::create_dir_all(lab.base.join("gh"))?;
            fs::write(lab.base.join("bin/gh"), FAKE_GH)?;
            fs::write(lab.base.join("bin/sleep"), FAKE_SLEEP)?;
            succeeded(&lab.run("chmod", &["+x", "bin/gh", "bin/sleep"], &lab.base)?)?;
            let sha = lab.lane_commit("lane", files, "T1: add b")?;
            let before = lab.origin_head()?;
            let landing = Self { lab, sha, before };
            landing.runs(1, &[(1, "ci", OK), (2, "bench", OK), (3, "codeql", OK)])?;
            landing.answer("jobs.1", &jobs(&[(10, "DCO", OK), (11, "Required", OK)]))?;
            landing.answer(
                "jobs.2",
                &jobs(&[
                    (20, "Regression gate", OK),
                    (21, "Precision against javac", OK),
                    (23, "Precision with Lombok", OK),
                    (24, "Complete lists on medium", OK),
                    (22, "Store the history", Some("skipped")),
                ]),
            )?;
            landing.answer(
                "jobs.3",
                &jobs(&[(30, "Analyze (rust)", OK), (31, "Analyze (actions)", OK)]),
            )?;
            Ok(landing)
        }

        fn answer(&self, name: &str, text: &str) -> TestResult {
            Ok(fs::write(self.lab.base.join("gh").join(name), text)?)
        }

        /// What the `n`-th question for the runs is answered with, and each after it.
        fn runs(&self, n: u32, runs: &[(u32, &str, Option<&str>)]) -> TestResult {
            let items: Vec<String> = runs.iter().map(|(id, f, c)| run(*id, f, *c)).collect();
            self.answer(&format!("runs.{n}"), &page("workflow_runs", &items))
        }

        fn command(&self, args: &[&str]) -> Command {
            let mut command = self.lab.command("bash", &self.lab.dir("work"));
            command
                .arg(script("land.sh"))
                .args(["--author", "Ann Author <ann@example.test>"])
                .args(["--allow-unsigned", "--repo", REPO])
                .args(args)
                .arg(&self.sha)
                .env("LAB", &self.lab.base);
            command
        }

        fn land(&self, args: &[&str]) -> Result<Output, Box<dyn Error>> {
            Ok(self.command(args).output()?)
        }

        fn calls(&self) -> Result<String, Box<dyn Error>> {
            Ok(fs::read_to_string(self.lab.base.join("gh/calls")).unwrap_or_default())
        }

        /// The branches of origin that are not `main`, with the commit of each.
        fn candidates(&self) -> Result<Vec<(String, String)>, Box<dyn Error>> {
            let lines = self
                .lab
                .git_out("work", &["ls-remote", "origin", "refs/heads/candidate/*"])?;
            let pairs = lines.lines().filter_map(|line| line.split_once('\t'));
            Ok(pairs
                .map(|(tip, name)| (name.replace("refs/heads/", ""), tip.to_owned()))
                .collect())
        }

        fn names(&self) -> Result<Vec<String>, Box<dyn Error>> {
            Ok(self
                .candidates()?
                .into_iter()
                .map(|(name, _)| name)
                .collect())
        }

        /// Another commit to land, on `main` as it is now.
        fn next(&mut self, lane: &str, file: &str) -> TestResult {
            self.sha = self
                .lab
                .lane_commit(lane, &[(file, "n\n")], &format!("T: {lane}"))?;
            self.before = self.lab.origin_head()?;
            Ok(())
        }

        /// The program `name`, before the real one on PATH.
        fn program(&self, name: &str, body: &str) -> TestResult {
            let text = format!(
                "#!/usr/bin/env bash\nPATH=\"${{PATH//\"${{0%/*}}:\"/}}\"\n{body}\nexec {name} \"$@\"\n"
            );
            let path = self.lab.base.join("bin").join(name);
            fs::write(&path, text)?;
            fs::set_permissions(&path, std::os::unix::fs::PermissionsExt::from_mode(0o755))?;
            Ok(())
        }

        /// The landing was refused, saying `needle`: `main` is where it was.
        fn assert_refused(&self, output: &Output, needle: &str) -> TestResult {
            let text = printed(output);
            assert!(!output.status.success(), "{text}");
            assert!(text.contains(needle), "{needle}:\n{text}");
            assert_eq!(self.lab.origin_head()?, self.before, "{text}");
            Ok(())
        }
    }

    #[test]
    fn should_move_main_to_the_very_commit_when_its_candidate_is_green() -> TestResult {
        // given: the first two questions find nothing yet and then runs that are not over
        let landing = Landing::new("github-green", &[("doc/b.md", "b\n")])?;
        landing.runs(3, &[(1, "ci", OK), (2, "bench", OK), (3, "codeql", OK)])?;
        landing.runs(1, &[])?;
        landing.runs(2, &[(1, "ci", None), (2, "bench", OK), (3, "codeql", OK)])?;

        // when
        let output = landing.land(&[])?;

        // then
        let text = succeeded(&output)?;
        let head = landing.lab.origin_head()?;
        assert!(
            text.contains(&format!("{head} is pushed to candidate/1;")),
            "{text}"
        );
        assert!(text.contains("ci.yml has not started"), "{text}");
        assert!(text.contains("ci.yml is in_progress"), "{text}");
        assert!(text.contains(&format!("landed {head}")), "{text}");
        assert_eq!(
            landing.candidates()?,
            [("candidate/1".to_owned(), head.clone())]
        );
        assert!(!text.contains("delete"), "{text}");
        let calls = landing.calls()?;
        assert!(calls.contains(&format!("head_sha={head}&")), "{calls}");
        assert!(!calls.contains("dispatches"), "{calls}");
        Ok(())
    }

    #[test]
    fn should_name_the_job_and_keep_its_log_when_the_candidate_is_red() -> TestResult {
        // given: the job has failed and the other workflows still run
        let landing = Landing::new("github-red", &[("doc/b.md", "b\n")])?;
        // The last two are not of this push, and not over either.
        let another =
            |id: u32, event: &str| run(id, "ci", None).replace("\"push\"", &format!("\"{event}\""));
        let runs = [
            run(1, "ci", None),
            run(2, "bench", None),
            run(3, "codeql", OK),
            another(8, "workflow_dispatch"),
            another(9, "pull_request"),
        ];
        landing.answer("runs.1", &page("workflow_runs", &runs))?;
        landing.answer(
            "jobs.1",
            &jobs(&[(10, "DCO", Some("failure")), (11, "Required", None)]),
        )?;

        // when
        let output = landing.land(&[])?;

        // then
        landing.assert_refused(&output, "job `DCO` ended `failure`")?;
        landing.assert_refused(&output, "candidate/1 stays on origin with")?;
        let logs: Vec<_> = fs::read_dir(landing.lab.base.join("cache/jfastlsp/land-logs"))?
            .collect::<Result<_, _>>()?;
        let [log] = logs.as_slice() else {
            return Err(format!("logs kept: {logs:?}").into());
        };
        assert!(fs::read_to_string(log.path())?.contains("jobs/10/logs"));
        let calls = landing.calls()?;
        for id in [1, 2] {
            assert!(calls.contains(&format!("runs/{id}/cancel")), "{calls}");
        }
        for id in [3, 8, 9] {
            assert!(!calls.contains(&format!("runs/{id}/cancel")), "{calls}");
        }
        assert!(!calls.contains("rerun"), "{calls}");
        Ok(())
    }

    #[test]
    fn should_leave_main_when_a_run_is_skipped_cancelled_missing_or_another_s() -> TestResult {
        // given
        let green = [(1, "ci", OK), (2, "bench", OK), (3, "codeql", OK)];
        let landing = Landing::new("github-not-green", &[("doc/b.md", "b\n")])?;
        let with = |change: &dyn Fn(&str) -> String| {
            let items: Vec<String> = green
                .iter()
                .map(|(id, file, c)| {
                    let run = run(*id, file, *c);
                    if *id == 1 { change(&run) } else { run }
                })
                .collect();
            page("workflow_runs", &items)
        };
        let ended = |c: &str| {
            let to = format!("\"conclusion\": \"{c}\"");
            with(&move |run| run.replace("\"conclusion\": \"success\"", &to))
        };
        let missing = "ci.yml has not started";
        let cases = [
            (ended("skipped"), "ci.yml ended `skipped`"),
            (ended("cancelled"), "ci.yml ended `cancelled`"),
            (
                with(&|run| run.replace("<SHA>\"", &format!("{}\"", "2".repeat(40)))),
                missing,
            ),
            (
                with(&|run| run.replace("\"push\"", "\"workflow_dispatch\"")),
                missing,
            ),
            (
                with(&|run| run.replace("\"push\"", "\"pull_request\"")),
                missing,
            ),
            (with(&|run| run.replace(REPO, "fork/lab")), missing),
        ];

        for (runs, needle) in cases {
            // when
            landing.answer("runs.1", &runs)?;
            let output = landing.land(&["--limit", "1"])?;

            // then: what is missing is waited for up to the limit, and never taken for green
            landing.assert_refused(&output, needle)?;
            if needle == missing {
                landing.assert_refused(&output, "not green after 1 seconds")?;
            }
        }
        // Each try has a commit of its own, on top of none that was refused.
        assert_eq!(
            landing.names()?,
            (1..=6)
                .map(|n| format!("candidate/{n}"))
                .collect::<Vec<_>>()
        );
        Ok(())
    }

    #[test]
    fn should_give_up_when_github_s_answer_cannot_be_read() -> TestResult {
        // given
        let landing = Landing::new("github-unread", &[("doc/b.md", "b\n")])?;
        landing.answer("runs.1", "<html>")?;

        // when
        let output = landing.land(&[])?;

        // then
        landing.assert_refused(&output, "could not be read 10 times in a row")
    }

    #[test]
    fn should_start_again_once_when_main_moves_under_the_candidate() -> TestResult {
        // given: another commit lands while the first candidate is looked at. `late` has it answered green at
        // that very moment, so that only the push finds out
        for (case, late) in [("github-moved", false), ("github-moved-late", true)] {
            let landing = Landing::new(case, &[("doc/b.md", "b\n")])?;
            let lab = &landing.lab;
            lab.clone_origin("other")?;
            lab.write("other", &[("raced.txt", "r\n")])?;
            lab.git("other", &["add", "."])?;
            lab.git("other", &["commit", "-q", "-s", "-m", "other: raced"])?;
            landing.answer(
                "on-runs.1",
                &format!(
                    "git -C '{}' push -q origin HEAD:main\n",
                    lab.dir("other").display()
                ),
            )?;
            if !late {
                landing.runs(2, &[(1, "ci", OK), (2, "bench", OK), (3, "codeql", OK)])?;
                landing.runs(1, &[(1, "ci", None), (2, "bench", OK), (3, "codeql", OK)])?;
            }

            // when
            let output = landing.land(&[])?;

            // then
            let text = succeeded(&output)?;
            assert_eq!(text.matches("redoing").count(), 1, "{text}");
            assert_eq!(
                text.matches(" is pushed to candidate/").count(),
                2,
                "{text}"
            );
            // A verdict for each, and two looks at what is left to cancel of the first: a landing that is not
            // `late` sees that main moved before it asks for a second verdict on the first.
            assert_eq!(landing.calls()?.matches("head_sha=").count(), 4);
            lab.git("work", &["fetch", "-q", "origin"])?;
            assert_eq!(lab.origin_subjects()?, "T1: add b\nother: raced\ninit");
            assert_eq!(landing.names()?, ["candidate/1", "candidate/2"]);
            assert!(
                text.contains("candidate/1 is left from a candidate"),
                "{text}"
            );
        }
        Ok(())
    }

    #[test]
    fn should_cancel_the_runs_and_name_the_branch_when_it_is_interrupted() -> TestResult {
        // given: a candidate that is not over, and a landing that is stopped while it waits
        let landing = Landing::new("github-interrupted", &[("doc/b.md", "b\n")])?;
        landing.runs(1, &[(1, "ci", None), (2, "bench", OK), (3, "codeql", OK)])?;
        fs::write(landing.lab.base.join("interrupt"), "")?;

        // when
        let output = landing.land(&[])?;

        // then
        assert_eq!(output.status.code(), Some(143));
        landing.assert_refused(&output, "is pushed to candidate/1; waiting")?;
        landing.assert_refused(&output, "candidate/1 stays on origin with")?;
        assert!(landing.calls()?.contains("runs/1/cancel"));
        Ok(())
    }

    #[test]
    fn should_push_nothing_anywhere_when_the_scan_finds_a_secret() -> TestResult {
        // given: a token of a known shape, made here so that this file holds none
        let token = format!("ghp_{}", "a1B2c3D4e5F6g7H8i9J0k1L2m3N4o5P6q7R8");
        let landing = Landing::new(
            "github-secret",
            &[("doc/b.md", &format!("t = \"{token}\"\n"))],
        )?;

        // when
        let output = landing.land(&[])?;

        // then
        landing.assert_refused(&output, "nothing was pushed anywhere")?;
        assert_eq!(landing.candidates()?, []);
        assert_eq!(landing.calls()?, "");
        Ok(())
    }

    /// What `gh` does before its first answer: it ends the landing, whose pid the test writes, and hangs.
    const TERMINATE: &str = "until [ -s \"$LAB/pid\" ]; do /bin/sleep 0.05; done\n\
                             kill -TERM \"$(cat \"$LAB/pid\")\"\n/bin/sleep 20\n: >\"$LAB/woke\"\n";

    #[test]
    fn should_stop_at_once_when_it_is_told_to_while_a_call_hangs() -> TestResult {
        // given
        let landing = Landing::new("github-hangs-stopped", &[("doc/b.md", "b\n")])?;
        landing.runs(1, &[(1, "ci", None), (2, "bench", OK), (3, "codeql", OK)])?;
        landing.answer("on-runs.1", TERMINATE)?;

        // when
        let output = land_and_stop(&landing)?;

        // then: what hung was ended, and not waited for
        assert!(!landing.lab.base.join("woke").try_exists()?);
        landing.assert_refused(&output, "is pushed to candidate/1; waiting")?;
        assert!(landing.calls()?.contains("runs/1/cancel"));
        Ok(())
    }

    /// What `git` does at a push to `$1`: `$2`, then it ends the landing, whose pid the test writes, and hangs.
    fn stopped_at_the_push(to: &str, first: &str) -> String {
        format!("case \"$*\" in \"push \"*:refs/heads/{to})\n{first}\n{TERMINATE} exit 1 ;; esac")
    }

    /// Lands, and writes the pid that [`TERMINATE`] waits for.
    fn land_and_stop(landing: &Landing) -> Result<Output, Box<dyn Error>> {
        let mut command = landing.command(&[]);
        let child = command
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .spawn()?;
        fs::write(landing.lab.base.join("pid"), child.id().to_string())?;
        let output = child.wait_with_output()?;
        let _ = fs::remove_file(landing.lab.base.join("bin/git")); // a test's own, when it made one
        assert_eq!(output.status.code(), Some(143), "{}", printed(&output));
        Ok(output)
    }

    #[test]
    fn should_not_say_that_it_did_not_land_when_it_is_stopped_after_it_landed() -> TestResult {
        // given: main's push is taken, and its answer does not come
        let landing = Landing::new("github-stopped-landed", &[("doc/b.md", "b\n")])?;
        landing.program("git", &stopped_at_the_push("main", "git \"$@\""))?;

        // when
        let output = land_and_stop(&landing)?;

        // then
        let text = printed(&output);
        let head = landing.lab.origin_head()?;
        assert_ne!(head, landing.before);
        assert!(
            text.contains(&format!("{head} has landed on origin/main")),
            "{text}"
        );
        assert!(!text.contains("has not landed"), "{text}");
        Ok(())
    }

    #[test]
    fn should_say_that_it_may_have_landed_when_it_is_stopped_and_cannot_ask() -> TestResult {
        // given: as above, and from then on the remote does not answer
        let landing = Landing::new("github-stopped-unknown", &[("doc/b.md", "b\n")])?;
        let push = stopped_at_the_push("main", "git \"$@\"\n: >\"$LAB/gone\"");
        let gone = "case \"$*\" in ls-remote*) [ ! -e \"$LAB/gone\" ] || exit 128 ;; esac";
        landing.program("git", &format!("{gone}\n{push}"))?;

        // when
        let output = land_and_stop(&landing)?;

        // then
        let text = printed(&output);
        assert!(
            text.contains("may have landed: origin could not be asked"),
            "{text}"
        );
        assert!(!text.contains("has not landed"), "{text}");
        Ok(())
    }

    #[test]
    fn should_not_name_a_candidate_as_left_when_its_push_is_stopped_before_it_is_taken()
    -> TestResult {
        // given
        let landing = Landing::new("github-stopped-early", &[("doc/b.md", "b\n")])?;
        landing.program("git", &stopped_at_the_push("candidate/1", ""))?;

        // when
        let output = land_and_stop(&landing)?;

        // then
        landing.assert_refused(
            &output,
            "to candidate/1 was stopped, and origin does not have it",
        )?;
        assert!(!printed(&output).contains("stays on origin"));
        assert_eq!(landing.candidates()?, []);
        Ok(())
    }

    #[test]
    fn should_say_that_a_candidate_may_be_there_when_its_push_fails_and_nothing_can_be_asked()
    -> TestResult {
        // given: the push is taken and its answer lost, and the branch cannot be asked for
        let landing = Landing::new("github-push-unknown", &[("doc/b.md", "b\n")])?;
        landing.runs(1, &[(1, "ci", None), (2, "bench", OK), (3, "codeql", OK)])?;
        landing.program(
            "git",
            "case \"$*\" in \"push \"*) git \"$@\"; exit 1 ;; \"ls-remote origin refs/heads/candidate/1\") exit 128 ;; esac",
        )?;

        // when
        let output = landing.land(&[])?;
        fs::remove_file(landing.lab.base.join("bin/git"))?;

        // then: its runs are ended, and the branch is named
        landing.assert_refused(&output, "cannot push candidate/1")?;
        landing.assert_refused(&output, "candidate/1 may be on origin with")?;
        assert!(landing.calls()?.contains("runs/1/cancel"));
        assert_eq!(landing.names()?, ["candidate/1"]);
        Ok(())
    }

    #[test]
    fn should_ask_again_when_a_call_outlives_its_deadline() -> TestResult {
        // given: a `timeout` that is in a hurry, and a first answer that never comes
        let landing = Landing::new("github-hangs", &[("doc/b.md", "b\n")])?;
        let hurry = "#!/usr/bin/env bash\n[ \"$1 $2 $3\" = '-k 5 120' ] || exit 2\nshift 3\n\
                     case \"$*\" in *verdict*) for_s=5 ;; *) for_s=120 ;; esac\n\
                     exec /usr/bin/timeout -k 1 \"$for_s\" \"$@\"\n";
        let bin = landing.lab.base.join("bin/timeout");
        fs::write(&bin, hurry)?;
        succeeded(
            &landing
                .lab
                .run("chmod", &["+x", "bin/timeout"], &landing.lab.base)?,
        )?;
        landing.answer("on-runs.1", "exec /bin/sleep 600\n")?;

        // when
        let output = landing.land(&[])?;

        // then
        succeeded(&output)?;
        assert_eq!(landing.calls()?.matches("head_sha=").count(), 2);
        assert_ne!(landing.lab.origin_head()?, landing.before);
        Ok(())
    }

    #[test]
    fn should_say_that_it_landed_when_the_answer_to_the_last_push_is_lost() -> TestResult {
        // given
        let landing = Landing::new("github-answer-lost", &[("doc/b.md", "b\n")])?;
        landing.program(
            "git",
            "case \"$*\" in \"push \"*) git \"$@\"; exit 1 ;; esac",
        )?;

        // when
        let output = landing.land(&[])?;
        fs::remove_file(landing.lab.base.join("bin/git"))?;

        // then
        let text = succeeded(&output)?;
        let head = landing.lab.origin_head()?;
        assert_ne!(head, landing.before);
        assert!(text.contains(&format!("landed {head}")), "{text}");
        assert!(!text.contains("redoing"), "{text}");
        assert_eq!(landing.names()?, ["candidate/1"]);
        Ok(())
    }

    #[test]
    fn should_use_a_branch_again_when_what_was_on_it_has_landed() -> TestResult {
        // given: one that landed, one that is red, and a branch that has no number
        let mut landing = Landing::new("github-branches", &[("doc/b.md", "b\n")])?;
        succeeded(&landing.land(&[])?)?;
        landing.next("red", "doc/c.md")?;
        let red = [(10, "DCO", Some("failure")), (11, "Required", None)];
        landing.answer("jobs.1", &jobs(&red))?;
        let refused = landing.land(&[])?;
        landing.assert_refused(&refused, "is pushed to candidate/1; waiting")?;
        let of_the_red = landing.candidates()?;
        let odd = format!("{}:refs/heads/candidate/01", landing.sha);
        landing.lab.git("work", &["push", "-q", "origin", &odd])?;
        landing.answer("jobs.1", &jobs(&[(10, "DCO", OK), (11, "Required", OK)]))?;

        for lane in ["third", "fourth"] {
            // when
            landing.next(lane, &format!("doc/{lane}.md"))?;
            let output = landing.land(&[])?;

            // then
            let text = succeeded(&output)?;
            let head = landing.lab.origin_head()?;
            for left in ["01", "1"] {
                let said = format!("candidate/{left} is left from a candidate");
                assert!(text.contains(&said), "{text}");
            }
            assert!(!text.contains("candidate/2 is left"), "{text}");
            let there = landing.candidates()?;
            assert_eq!(there.len(), 3, "{there:?}");
            assert!(there.contains(&("candidate/2".to_owned(), head)));
            assert!(of_the_red.iter().all(|one| there.contains(one)));
        }
        Ok(())
    }

    #[test]
    fn should_refuse_a_commit_when_it_was_a_candidate_before() -> TestResult {
        // given: a clock that stands still, so that the second try makes the same commit
        let landing = Landing::new("github-same-commit", &[("doc/b.md", "b\n")])?;
        landing.answer("jobs.1", &jobs(&[(10, "DCO", Some("failure"))]))?;
        let again = || {
            let mut command = landing.command(&[]);
            command.env("GIT_COMMITTER_DATE", "2026-12-30T00:00:00Z");
            command.output()
        };
        let red = again()?;
        landing.answer("jobs.1", &jobs(&[(10, "DCO", OK), (11, "Required", OK)]))?;

        // when
        let same = again()?;
        let another = landing.land(&[])?;

        // then
        assert!(printed(&red).contains("job `DCO` ended `failure`"));
        assert!(!same.status.success());
        assert!(
            printed(&same).contains("is at candidate/1 already, so a push of it starts no run")
        );
        assert!(succeeded(&another)?.contains("is pushed to candidate/2; waiting"));
        assert_eq!(landing.names()?, ["candidate/1", "candidate/2"]);
        Ok(())
    }

    #[test]
    fn should_force_nothing_when_another_landing_takes_the_branch_first() -> TestResult {
        // given: the other one pushes between the look at the branches and the push
        let landing = Landing::new("github-two-landings", &[("doc/b.md", "b\n")])?;
        let other = landing
            .lab
            .lane_commit("other", &[("doc/o.md", "o\n")], "T2: other")?;
        landing.program(
            "git",
            &format!(
                "case \"$*\" in \"ls-remote origin refs/heads/candidate/\"*) git \"$@\"; \
                 git push -q origin {other}:refs/heads/candidate/1; exit ;; esac"
            ),
        )?;

        // when
        let output = landing.land(&[])?;
        fs::remove_file(landing.lab.base.join("bin/git"))?;

        // then
        landing.assert_refused(&output, "cannot push candidate/1; when another landing")?;
        assert!(!printed(&output).contains("stays on origin"));
        assert_eq!(landing.candidates()?, [("candidate/1".to_owned(), other)]);
        assert_eq!(landing.calls()?, "");
        Ok(())
    }

    /// A kind of file each. The first are named and need the flag, the others do not.
    const JUDGES: [&str; 20] = [
        ".config/gate.sha256",
        ".github/workflows/ci.yml",
        ".gitleaks.toml",
        "Cargo.lock",
        "architecture.toml",
        "crates/jfl-cli/Cargo.toml",
        "crates/jfl-cli/benches/precision.rs",
        "crates/jfl-cli/build.rs",
        "crates/jfl-cli/clippy.toml",
        "crates/jfl-conformance/src/main.rs",
        "crates/jfl-testkit/src/lib.rs",
        "crates/new/src/lib.rs",
        "deny.toml",
        "doc/required-checks.md",
        "doc/run.sh",
        "fixtures.lock",
        "justfile",
        "scripts/secrets-check.sh",
        "tools/jfl-bench/precision/small.json",
        "tools/xtask/src/process.rs",
    ];
    const PRODUCT: [&str; 5] = [
        "crates/jfl-cli/src/lib.rs",
        "crates/jfl-cli/tests/a/b.json",
        "crates/jfl-cli/queries/tags.scm",
        "doc/adr/1.md",
        "plugin/lsp/README.md",
    ];

    #[test]
    fn should_name_every_file_that_may_judge_when_it_is_not_allowed_to_change() -> TestResult {
        // given
        let files: Vec<_> = JUDGES
            .iter()
            .chain(&PRODUCT)
            .map(|file| (*file, "x\n"))
            .collect();
        let landing = Landing::new("github-judges", &files)?;

        // when
        let refused = landing.land(&[])?;
        let refused_here = landing.land(&["--local"])?;

        // then
        for output in [&refused, &refused_here] {
            landing.assert_refused(output, "then give --allow-gate-change")?;
            let text = printed(output);
            let named: Vec<_> = text
                .lines()
                .filter_map(|line| line.strip_prefix("land:   "))
                .collect();
            assert_eq!(named, JUDGES);
        }
        assert_eq!(landing.calls()?, "");
        Ok(())
    }

    #[test]
    fn should_ask_for_no_flag_when_a_commit_changes_the_product_alone() -> TestResult {
        // given
        let files = PRODUCT.map(|file| (file, "x\n"));
        let landing = Landing::new("github-product", &files)?;

        // when
        let output = landing.land(&[])?;

        // then
        assert!(!succeeded(&output)?.contains("JUDGES"));
        Ok(())
    }

    #[test]
    fn should_name_where_a_file_was_when_it_is_moved_to_the_product() -> TestResult {
        // given: a move with no other change, which `git diff` shows by its new name alone
        let mut landing = Landing::new("github-moved-file", &[("doc/b.md", "b\n")])?;
        let lab = &landing.lab;
        lab.git("work", &["checkout", "-q", "-b", "moves", "main"])?;
        fs::create_dir_all(lab.dir("work").join("crates/jfl-cli/src"))?;
        lab.git("work", &["mv", "gate.sh", "crates/jfl-cli/src/gate.rs"])?;
        lab.git("work", &["commit", "-q", "-s", "-m", "T2: move"])?;
        landing.sha = lab.git_out("work", &["rev-parse", "HEAD"])?;
        lab.git("work", &["checkout", "-q", "main"])?;

        // when
        let refused = landing.land(&[])?;
        let allowed = landing.land(&["--allow-gate-change"])?;

        // then
        landing.lab.git("work", &["fetch", "-q", "origin"])?;
        assert!(!refused.status.success());
        assert!(printed(&refused).contains("land:   gate.sh\n"));
        assert!(!printed(&refused).contains("land:   crates"));
        assert!(succeeded(&allowed)?.contains("MAY BE PART OF WHAT JUDGES"));
        Ok(())
    }

    #[test]
    fn should_start_main_s_runs_when_it_landed_with_the_gate_here() -> TestResult {
        // given: a token that may start a workflow, and one that may not
        for (case, may) in [("github-local", true), ("github-local-refused", false)] {
            let landing = Landing::new(case, &[("doc/b.md", "b\n")])?;
            if !may {
                landing.answer("no-dispatch", "")?;
            }

            // when
            let output = landing.land(&["--local"])?;

            // then
            let text = succeeded(&output)?;
            let said = if may { "started" } else { "start it by hand" };
            assert_eq!(text.matches(said).count(), 4, "{text}");
            let calls = landing.calls()?;
            for call in [
                "workflows/ci.yml/dispatches -f ref=main",
                "workflows/jdk-names.yml/dispatches -f ref=main",
                "workflows/bench.yml/dispatches -f ref=main -f inputs[job]=gate",
                "workflows/bench.yml/dispatches -f ref=main -f inputs[job]=precision",
            ] {
                assert!(calls.contains(call), "{call}:\n{calls}");
                assert!(may || text.contains(call), "{call}:\n{text}");
            }
            assert!(!calls.contains("head_sha"), "{calls}");
        }
        Ok(())
    }
}
