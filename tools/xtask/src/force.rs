//! `force-conditions RANGE [PATH] [FROM | beyond=NUMBERS]`: which conditions on the lines a range of commits changed no test
//! needs. Each ([`crate::conditions`]) is made `true`, then `false`, in turn, and the tests are run: a change
//! that they all pass is a *survivor*, a check that somebody could take out without a test that fails.
//!
//! **For who reviews a product commit; it judges nothing.** Survivors are read, not counted: one may only
//! save work, or be the same in every case that there is. It exits 0 with survivors.
//!
//! - It works in a checkout of its own, at the range's last commit, under the target directory, and never
//!   writes to the caller's. A lock keeps a second run out of it.
//! - The tests that are asked are those of the crate that holds the condition, and they take seconds. What they
//!   leave is named with the command that puts it, by its numbers, to the tests of the other crates that the
//!   range changes and that rest on this one, which may take minutes each.
//! - It begins no case after [`TIME`], but for its first: it then ends with the command that goes on, and
//!   fails, for it is not done.
//! - It fails when the tests are red before anything is forced, when nothing was forced (no condition, or
//!   none that compiles), and when a run of the tests ends in a way that says neither.
//!
//! Pinned by tools/xtask/tests/force_conditions.rs.

use std::collections::{BTreeMap, BTreeSet};
use std::fs::{self, File};
use std::ops::RangeInclusive;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use crate::catalog;
use crate::conditions::{Forced, forced};
use crate::process::{Call, Context};

/// The most a run of the tests may take of the address space, where `prlimit` is there to say so: a loop
/// whose condition is always true may do nothing but allocate.
const MOST_MEMORY: &str = "--as=8589934592";

/// The exit codes of `cargo nextest run` that say what became of a forced condition.
const PASSED: i32 = 0;
const TESTS_FAILED: i32 = 100;
const BUILD_FAILED: i32 = 101;

/// How long a run begins new cases: the last of them may take as long as a test that hangs, and the whole
/// has to fit where other runs of cargo wait for it.
const TIME: Duration = Duration::from_secs(12 * 60);

/// The highest number that a condition is asked for by: a range of commits has far fewer.
const MOST: usize = 99_999;

/// Which of the forced conditions of a range a run takes, and whose tests it asks.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Asked {
    /// Only those of this file, or of the files below this directory.
    path: Option<String>,
    these: These,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum These {
    /// All from this number on, counted from 1: the tests of the crate that holds the condition are asked.
    From(usize),
    /// These numbers: the tests of the other crates are asked.
    Beyond(BTreeSet<usize>),
}

impl Default for These {
    fn default() -> Self {
        Self::From(1)
    }
}

impl These {
    /// `7`, `beyond=2,7` or `beyond=2,7-9`.
    fn parse(text: &str) -> Option<Self> {
        let number = |text: &str| {
            let number = text.parse().ok()?;
            (1..=MOST).contains(&number).then_some(number)
        };
        let Some(list) = text.strip_prefix("beyond=") else {
            return number(text).map(Self::From);
        };
        let mut these = BTreeSet::new();
        for one in list.split(',') {
            let (first, last) = one.split_once('-').unwrap_or((one, one));
            these.extend(number(first)?..=number(last)?);
        }
        (!these.is_empty()).then_some(Self::Beyond(these))
    }

    fn takes(&self, number: usize) -> bool {
        match self {
            Self::From(from) => number >= *from,
            Self::Beyond(these) => these.contains(&number),
        }
    }

    /// What is left of these when `next` was not judged.
    fn rest(&self, next: usize) -> Self {
        match self {
            Self::From(_) => Self::From(next),
            Self::Beyond(these) => Self::Beyond(these.range(next..).copied().collect()),
        }
    }
}

impl Asked {
    /// What follows the range on the command line: a path, which conditions, or both in this order.
    pub(crate) fn parse(args: &[String]) -> Option<Self> {
        let path = |text: &String| {
            let named = !text.is_empty() && !text.starts_with('-') && !text.contains('=');
            (named && text.parse::<usize>().is_err()).then(|| text.clone())
        };
        let (named, these) = match args {
            [] => (None, These::default()),
            [one] => match These::parse(one) {
                Some(these) => (None, these),
                None => (Some(one), These::default()),
            },
            [one, these] => (Some(one), These::parse(these)?),
            _ => return None,
        };
        let path = match named {
            Some(named) => Some(path(named)?),
            None => None,
        };
        Some(Self { path, these })
    }

    fn takes(&self, file: &str) -> bool {
        self.path.as_deref().is_none_or(|path| {
            let below = file.strip_prefix(path.trim_end_matches('/'));
            below.is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        })
    }

    /// The command line that asks for `these` of the same files.
    fn command(&self, range: &str, these: &These) -> String {
        let path = self.path.iter().map(|path| format!(" {path}"));
        let path: String = path.collect();
        let these = match these {
            These::From(from) => from.to_string(),
            These::Beyond(these) => {
                let these: Vec<_> = these.iter().map(usize::to_string).collect();
                format!("beyond={}", these.join(","))
            }
        };
        format!("just force-conditions {range}{path} {these}")
    }
}

/// A package of the workspace.
struct Package {
    name: String,
    /// Its directory, from the root of the repository, with a `/` at its end.
    dir: String,
    /// The packages of the workspace that it names, those of its tests included.
    needs: BTreeSet<String>,
}

/// One forced condition, where it is and whose tests are asked.
struct Case {
    file: String,
    source: String,
    forced: Forced,
    package: String,
}

/// Runs the command and returns its exit code.
pub(crate) fn run(context: &Context, range: &str, asked: &Asked) -> i32 {
    match judge(context, range, asked) {
        Ok(()) => 0,
        Err(why) => {
            eprintln!("force-conditions: {why}");
            1
        }
    }
}

fn judge(context: &Context, range: &str, asked: &Asked) -> Result<(), String> {
    let start = Instant::now();
    let git = Git { context };
    let (base, tip) = git.ends(range)?;
    let area = area(context)?;
    let lock = File::create(area.join("lock")).map_err(|err| format!("no lock: {err}"))?;
    lock.try_lock()
        .map_err(|err| format!("another run has {}: {err}", area.display()))?;
    let tree = area.join("tree");
    // One that was killed leaves its checkout behind.
    let there = tree.to_string_lossy();
    if tree.exists() {
        git.say(&["worktree", "remove", "--force", &there])?;
    }
    git.say(&["worktree", "add", "--quiet", "--detach", &there, &tip])?;
    let judged = in_tree(context, &area, (&base, &tip), asked);
    git.say(&["worktree", "remove", "--force", &there])?;
    let left = judged?;
    if !left.beyond.is_empty() {
        let beyond = asked.command(range, &These::Beyond(left.beyond));
        println!("put them to the tests of the other crates with: {beyond}");
    }
    left.next.map_or(Ok(()), |next| {
        let go_on = asked.command(range, &asked.these.rest(next));
        Err(format!(
            "not done after {} s, go on with: {go_on}",
            start.elapsed().as_secs()
        ))
    })
}

/// The directory that the runs of this checkout work in, below the target directory.
fn area(context: &Context) -> Result<PathBuf, String> {
    let target = std::env::var_os("CARGO_TARGET_DIR").filter(|dir| !dir.is_empty());
    let target = target.map_or_else(|| context.root.join("target"), PathBuf::from);
    let area = target.join("force-conditions");
    fs::create_dir_all(&area)
        .and_then(|()| area.canonicalize())
        .map_err(|err| format!("cannot make {}: {err}", area.display()))
}

/// What a run leaves to be asked.
#[derive(Default)]
struct Left {
    /// The survivors that the tests of other crates may still catch.
    beyond: BTreeSet<usize>,
    /// The case to go on with, when there was no time for all.
    next: Option<usize>,
}

/// Judges the range in its checkout.
fn in_tree(
    context: &Context,
    area: &Path,
    (base, tip): (&str, &str),
    asked: &Asked,
) -> Result<Left, String> {
    let start = Instant::now();
    let git = Git { context };
    let tree = area.join("tree");
    let tests = Tests {
        context,
        tree: &tree,
        build: area.join("build").to_string_lossy().into_owned(),
    };
    let packages = tests.packages()?;
    let changed = git.changed(base, tip)?;
    let touched: BTreeSet<&str> = (changed.iter())
        .filter_map(|file| holder(&packages, file))
        .collect();
    let resting = |owner: &str| -> Vec<&str> {
        let rest = |one: &&&str| **one != owner && rests_on(&packages, one, owner);
        touched.iter().filter(rest).copied().collect()
    };
    let all = cases(&git, &tree, (base, tip), &packages, asked)?;
    let count = all.len();
    let cases: Vec<(usize, Case)> = (1..)
        .zip(all)
        .filter(|(number, _)| asked.these.takes(*number))
        .collect();
    if cases.is_empty() {
        return Err("no condition on the lines that were asked about: nothing was forced".into());
    }
    println!("{} of {count} conditions to force", cases.len());

    let beyond = matches!(asked.these, These::Beyond(_));
    // By the crate that holds a condition, those whose tests are asked.
    let judges_of: BTreeMap<&str, Vec<&str>> = (cases.iter())
        .map(|(_, case)| {
            let own = case.package.as_str();
            (own, if beyond { resting(own) } else { vec![own] })
        })
        .collect();
    let judges: BTreeSet<&str> = judges_of.values().flatten().copied().collect();
    if judges.is_empty() {
        return Err("no other crate that the range changes rests on these".into());
    }
    let judges: Vec<&str> = judges.into_iter().collect();
    let unchanged = Instant::now();
    let (code, said) = tests.ask(&judges)?;
    if code != PASSED {
        return Err(format!(
            "the tests of {} are red before anything is forced:\n{said}",
            judges.join(", ")
        ));
    }
    println!(
        "the tests of {} pass unchanged, {:.0} s",
        judges.join(", "),
        unchanged.elapsed().as_secs_f64()
    );

    let mut left = Left::default();
    let mut survivors = Vec::new();
    let (mut forced, mut not_compiled) = (0_usize, 0_usize);
    for (number, case) in &cases {
        if forced.saturating_add(not_compiled) > 0 && start.elapsed() > TIME {
            left.next = Some(*number);
            break;
        }
        let begun = Instant::now();
        let judges = judges_of.get(case.package.as_str());
        let end = tests.force(case, judges.map_or(&[][..], Vec::as_slice))?;
        let what = case.forced.describe(&case.file, &case.source);
        let word = match end {
            BUILD_FAILED => "does not compile",
            TESTS_FAILED => "caught",
            _ => "SURVIVED",
        };
        let took = begun.elapsed().as_secs_f64();
        println!("{number}: {word}, {took:.0} s: {what}");
        if end == BUILD_FAILED {
            not_compiled = not_compiled.saturating_add(1);
            continue;
        }
        forced = forced.saturating_add(1);
        if end != TESTS_FAILED {
            survivors.push(what);
            if !beyond && !resting(&case.package).is_empty() {
                left.beyond.insert(*number);
            }
        }
    }
    println!(
        "\n{forced} forced, {} survived; {not_compiled} more did not compile",
        survivors.len()
    );
    for what in &survivors {
        println!("  {what}");
    }
    println!("conditions only: a statement that is left out is not tried");
    if forced == 0 && left.next.is_none() {
        return Err("none of them compiles: nothing was forced".into());
    }
    Ok(left)
}

/// Every forced condition of the files that are asked about, in the order that numbers them.
fn cases(
    git: &Git<'_>,
    tree: &Path,
    (base, tip): (&str, &str),
    packages: &[Package],
    asked: &Asked,
) -> Result<Vec<Case>, String> {
    let policy = fs::read_to_string(tree.join("architecture.toml")).unwrap_or_default();
    let of_tests = test_crates(&policy);
    let mut cases = Vec::new();
    for file in git.changed(base, tip)? {
        if !of_the_product(&file) || !asked.takes(&file) {
            continue;
        }
        let Some(package) = holder(packages, &file) else {
            println!("not asked: {file} is in no package of the workspace");
            continue;
        };
        if of_tests.iter().any(|name| name == package) {
            println!("not asked: {file} is in a crate that only tests use");
            continue;
        }
        let source =
            fs::read_to_string(tree.join(&file)).map_err(|err| format!("{file}: {err}"))?;
        let lines = git.lines(base, tip, &file)?;
        for forced in forced(&source, &lines).map_err(|why| format!("{file}, {why}"))? {
            cases.push(Case {
                file: file.clone(),
                source: source.clone(),
                forced,
                package: package.to_owned(),
            });
        }
    }
    Ok(cases)
}

/// The crates that only tests use, as the architecture policy `policy` has them in one line.
fn test_crates(policy: &str) -> Vec<String> {
    let list = (policy.lines()).find_map(|line| line.strip_prefix("test_only = ["));
    let names = list.unwrap_or("").split('"').skip(1).step_by(2);
    names.map(str::to_owned).collect()
}

/// Whether `file` is source that is built into what is tested, and no test itself.
fn of_the_product(file: &str) -> bool {
    let test = |part: &str| matches!(part, "tests" | "tests.rs" | "benches" | "examples");
    file.ends_with(".rs") && file.split('/').any(|part| part == "src") && !file.split('/').any(test)
}

/// The package whose directory holds `file`: the innermost.
fn holder<'p>(packages: &'p [Package], file: &str) -> Option<&'p str> {
    let holds = packages
        .iter()
        .filter(|package| file.starts_with(&package.dir));
    let inner = holds.max_by_key(|package| package.dir.len())?;
    Some(&inner.name)
}

/// Whether the package `one` needs `other`, itself or by way of others.
fn rests_on(packages: &[Package], one: &str, other: &str) -> bool {
    let mut seen = BTreeSet::from([one]);
    let mut waiting = vec![one];
    while let Some(name) = waiting.pop() {
        let needs = packages.iter().find(|package| package.name == name);
        for need in needs.iter().flat_map(|package| &package.needs) {
            if need == other {
                return true;
            }
            if seen.insert(need) {
                waiting.push(need);
            }
        }
    }
    false
}

/// The checkout that the forced conditions are written to, and its tests.
struct Tests<'c> {
    context: &'c Context,
    tree: &'c Path,
    /// Its target directory, which stays for the next run.
    build: String,
}

impl Tests<'_> {
    fn cargo(&self, args: &[&str]) -> Call {
        // A forced condition leaves code that nothing reaches and names that nothing uses.
        catalog::cargo(args)
            .env("RUSTFLAGS", "--cap-lints=allow")
            // Every case links the tests again, and nobody debugs them.
            .env("CARGO_PROFILE_DEV_DEBUG", "0")
            .env("CARGO_TARGET_DIR", &self.build)
            .in_dir(self.tree)
    }

    fn packages(&self) -> Result<Vec<Package>, String> {
        let call = self.cargo(&["metadata", "--no-deps", "--format-version", "1", "--locked"]);
        let (code, out) = call.output(self.context)?;
        let read: Option<serde_json::Value> = serde_json::from_slice(&out).ok();
        let text = |value: &serde_json::Value| value.as_str().map(str::to_owned);
        let root = self.tree.to_string_lossy();
        let package = |one: &serde_json::Value| {
            let manifest = text(one.get("manifest_path")?)?;
            let inside = manifest.strip_prefix(&*root)?.strip_prefix('/')?;
            let needs = one.get("dependencies")?.as_array()?;
            Some(Package {
                name: text(one.get("name")?)?,
                dir: inside.strip_suffix("Cargo.toml")?.to_owned(),
                needs: needs
                    .iter()
                    .filter_map(|need| text(need.get("name")?))
                    .collect(),
            })
        };
        read.filter(|_| code == 0)
            .and_then(|read| {
                read.get("packages")?
                    .as_array()?
                    .iter()
                    .map(package)
                    .collect()
            })
            .ok_or_else(|| format!("cargo metadata does not say what the packages are ({code})"))
    }

    /// Runs the tests of `packages` until one fails: the exit code and what was said.
    fn ask(&self, packages: &[&str]) -> Result<(i32, String), String> {
        let mut args = vec!["nextest", "run", "--locked", "--retries", "0"];
        args.extend(["--no-tests", "pass", "--max-fail", "1:immediate"]);
        args.extend(packages.iter().flat_map(|name| ["-p", *name]));
        let mut call = self.cargo(&args);
        if crate::process::on_path("prlimit", self.context.path.as_deref()) {
            let program = std::mem::replace(&mut call.program, "prlimit".to_owned());
            call.args.splice(0..0, [MOST_MEMORY.to_owned(), program]);
        }
        call.captured(self.context)
    }

    /// Asks the tests of `judges` with the case's condition forced, for the exit code. The file is as it was
    /// afterwards.
    fn force(&self, case: &Case, judges: &[&str]) -> Result<i32, String> {
        if judges.is_empty() {
            return Ok(PASSED);
        }
        let file = self.tree.join(&case.file);
        let write =
            |text: &str| fs::write(&file, text).map_err(|err| format!("{}: {err}", case.file));
        let applied = case.forced.applied(&case.source);
        write(&applied.ok_or("a condition is not where it was read")?)?;
        let asked = self.ask(judges);
        write(&case.source)?;
        match asked? {
            (code @ (PASSED | TESTS_FAILED | BUILD_FAILED), _) => Ok(code),
            (code, said) => Err(format!(
                "the tests ended with {code}, which says nothing:\n{said}"
            )),
        }
    }
}

/// The repository that the range is of.
struct Git<'c> {
    context: &'c Context,
}

impl Git<'_> {
    fn say(&self, args: &[&str]) -> Result<String, String> {
        let fixed = [
            "-c",
            "core.quotePath=false",
            "-c",
            "core.hooksPath=/dev/null",
        ];
        let all: Vec<&str> = fixed.iter().chain(args).copied().collect();
        let call = Call::new("git", &all).in_dir(&self.context.root);
        let (code, out) = call.output(self.context)?;
        if code != 0 {
            return Err(format!("git {} ended with {code}", args.join(" ")));
        }
        String::from_utf8(out).map_err(|_| format!("git {} said no UTF-8", args.join(" ")))
    }

    /// The commits before and at the end of `range`: `A..B`, or one commit.
    fn ends(&self, range: &str) -> Result<(String, String), String> {
        let (base, tip) = match range.split_once("..") {
            Some((base, tip)) => (base.to_owned(), tip),
            None => (format!("{range}^"), range),
        };
        let commit = |name: &str| {
            let name = format!("{name}^{{commit}}");
            let id = self.say(&["rev-parse", "--verify", "--end-of-options", &name])?;
            Ok::<_, String>(id.trim().to_owned())
        };
        Ok((commit(&base)?, commit(tip)?))
    }

    /// The files that the range adds or changes.
    fn changed(&self, base: &str, tip: &str) -> Result<Vec<String>, String> {
        let named = [
            "diff",
            "--name-only",
            "--no-renames",
            "--diff-filter=AM",
            "-z",
        ];
        let files = self.say(&[&named[..], &[base, tip]].concat())?;
        Ok((files.split('\0').filter(|file| !file.is_empty()))
            .map(str::to_owned)
            .collect())
    }

    /// The lines of `file` at `tip` that are not as they were.
    fn lines(
        &self,
        base: &str,
        tip: &str,
        file: &str,
    ) -> Result<Vec<RangeInclusive<usize>>, String> {
        let shown = [
            "diff",
            "--unified=0",
            "--no-color",
            "--no-ext-diff",
            "--no-renames",
        ];
        let hunks = self.say(&[&shown[..], &[base, tip, "--", file]].concat())?;
        // `@@ -1,2 +3,4 @@`; no line of the file itself begins with an `@` here.
        let hunk = |line: &str| {
            let place = line
                .strip_prefix("@@ ")?
                .split(' ')
                .nth(1)?
                .strip_prefix('+')?;
            let (first, count) = place.split_once(',').unwrap_or((place, "1"));
            let (first, count): (usize, usize) = (first.parse().ok()?, count.parse().ok()?);
            Some(first..=first.checked_add(count.checked_sub(1)?)?)
        };
        Ok(hunks.lines().filter_map(hunk).collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn asked(args: &[&str]) -> Option<Asked> {
        let args: Vec<String> = args.iter().map(|&arg| arg.to_owned()).collect();
        Asked::parse(&args)
    }

    #[test]
    fn should_take_the_files_of_a_path_when_one_is_named() {
        // given
        let files = ["a/src/b.rs", "a/src/b/c.rs", "a/src/bc.rs"];
        let taken = |args: &[&str]| {
            let asked = asked(args).expect("asked");
            files.map(|file| asked.takes(file))
        };
        // when
        let taken = [&[][..], &["7"], &["a/src/b/", "7"], &["a/src/b.rs"]].map(taken);
        // then
        let file = [true, false, false];
        assert_eq!(taken, [[true; 3], [true; 3], [false, true, false], file]);
    }

    #[test]
    fn should_name_the_command_that_goes_on_when_a_run_is_not_done() {
        // given
        let runs = [&["7"][..], &["a/src/b.rs"], &["a", "beyond=2,8-10,12"]];
        // when
        let go_on = runs.map(|args| {
            let asked = asked(args).expect("asked");
            asked.command("a..b", &asked.these.rest(9))
        });
        // then
        let named = [
            "just force-conditions a..b 9",
            "just force-conditions a..b a/src/b.rs 9",
            "just force-conditions a..b a beyond=9,10,12",
        ];
        assert_eq!(go_on, named);
    }

    #[test]
    fn should_refuse_what_follows_the_range_when_it_names_no_condition() {
        // given
        let wrong = [
            &["0"][..],
            &["a", "b"],
            &["a", "0"],
            &["--all"],
            &["beyond="],
            &["beyond=1,0"],
            &["beyond=3-2"],
            &["beyond=1-100000"],
            &["a", "1", "2"],
        ];
        // when
        let parsed: Vec<_> = wrong.iter().map(|args| asked(args)).collect();
        // then
        assert_eq!(parsed, vec![None; wrong.len()]);
    }

    #[test]
    fn should_know_the_crates_that_only_tests_use_when_the_policy_is_this_repositorys() {
        // given
        let policy = include_str!("../../../architecture.toml");
        // when
        let found = test_crates(policy);
        // then
        assert_eq!(
            found,
            ["jfl-testkit", "jfl-conformance", "jfl-architecture"]
        );
    }

    #[test]
    fn should_ask_only_of_the_product_when_a_range_changes_tests_too() {
        // given
        let files = [
            ("crates/a/src/lib.rs", true),
            ("crates/a/src/b/tests.rs", false),
            ("crates/a/tests/b.rs", false),
            ("crates/a/build.rs", false),
            ("crates/a/src/b.toml", false),
        ];
        for (file, wanted) in files {
            // when
            let asked = of_the_product(file);
            // then
            assert_eq!(asked, wanted, "{file}");
        }
    }
}
