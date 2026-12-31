//! `properties [SEEDS] [FROM]`: every property test of the workspace once for each of SEEDS seeds (FND-25, ver §3).
//!
//! The gate asks the same tests at one fixed seed ([`catalog::SEED`]), so that a landing is red only for what it
//! changes. This draws new ones: FROM is the first, and each next one follows it. It takes many seeds and not more
//! cases of one, since a test may set its number of cases itself, which no variable changes.
//!
//! - The property tests are the functions inside a `proptest!` of a crate, read from its syntax tree: a new one is
//!   asked without being listed anywhere. It fails when it finds none, and when fewer ran than it found.
//! - It ends at the first seed with a failure, after all tests of that seed: proptest keeps what failed in
//!   `proptest-regressions/`, and each later seed would begin with that case and fail again.
//! - It says which tests failed, at which seed, and the command that repeats it: on stdout, and in the job's summary
//!   on GitHub ([`summarise`]).
//!
//! Pinned by tools/xtask/tests/properties.rs.

use std::collections::BTreeMap;
use std::fs;
use std::io::Write as _;
use std::path::Path;
use std::time::Instant;

use proc_macro2::{TokenStream, TokenTree};
use regex::Regex;
use syn::visit::Visit;

use crate::catalog;
use crate::conformance;
use crate::process::Context;

/// The most seeds of one run.
const MOST: u32 = 10_000;

/// Nextest's exit code when a test failed.
const TESTS_FAILED: i32 = 100;

/// Which seeds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Seeds {
    /// How many.
    count: u32,
    /// The first; a new one when `None`.
    from: Option<u64>,
}

impl Seeds {
    /// `[SEEDS] [FROM]`, both decimal, as proptest reads a seed.
    pub(crate) fn parse(words: &[String]) -> Option<Self> {
        let count = |word: &String| word.parse().ok().filter(|n| (1..=MOST).contains(n));
        match words {
            [] => Some(Self {
                count: 1,
                from: None,
            }),
            [n] => Some(Self {
                count: count(n)?,
                from: None,
            }),
            [n, from] => Some(Self {
                count: count(n)?,
                from: Some(from.parse().ok()?),
            }),
            _ => None,
        }
    }
}

/// By package, the names of its property tests.
type Tests = BTreeMap<String, Vec<String>>;

/// Runs the command. Returns the exit code.
pub(crate) fn run(context: &Context, seeds: &Seeds) -> i32 {
    match all(context, seeds) {
        Ok(code) => code,
        Err(why) => {
            eprintln!("properties: {why}");
            1
        }
    }
}

fn all(context: &Context, seeds: &Seeds) -> Result<i32, String> {
    let tests = tests(&context.root.join("crates"))?;
    let count: usize = tests.values().map(Vec::len).sum();
    if count == 0 {
        return Err("no `proptest!` in any crate: nothing was asked".to_owned());
    }
    let from = seeds.from.unwrap_or_else(conformance::random);
    println!(
        "properties: {count} tests of {} crates, {} seeds from {from}",
        tests.len(),
        seeds.count
    );
    for number in 0..seeds.count {
        let seed = from.wrapping_add(u64::from(number));
        println!("properties: seed {seed}; repeat with: just properties 1 {seed}");
        let begun = Instant::now();
        let (code, said) = ask(&tests, seed).captured(context)?;
        let failed = failed(&said)?;
        if code == TESTS_FAILED && !failed.is_empty() {
            println!("{said}");
            summarise(&red(seed, &failed));
            return Ok(1);
        }
        let ran = ran(&said)?;
        if code != 0 || ran < count {
            return Err(format!(
                "seed {seed}: the tests ended with {code} after {ran} of {count}, which judges nothing:\n{said}"
            ));
        }
        println!(
            "properties: seed {seed}: {ran} passed, {:.0} s",
            begun.elapsed().as_secs_f64()
        );
    }
    summarise(&format!(
        "### Property tests\n\n{count} tests passed at each of {} seeds from {from}.\n",
        seeds.count
    ));
    Ok(0)
}

/// The nextest call that asks `tests` at `seed`.
fn ask(tests: &Tests, seed: u64) -> crate::process::Call {
    let named: Vec<String> = tests
        .iter()
        .map(|(package, names)| {
            let names = names.join("|");
            format!("(package(={package}) & test(/(^|::)({names})$/))")
        })
        .collect();
    let filter = named.join(" | ");
    let mut args = vec!["nextest", "run", "--locked", "--retries", "0"];
    args.extend(["--no-tests", "fail", "--no-fail-fast", "--color", "never"]);
    args.extend(["--status-level", "fail", "--final-status-level", "fail"]);
    args.extend(tests.keys().flat_map(|name| ["-p", name.as_str()]));
    args.extend(["-E", &filter]);
    // After the gate's own, and so in its place.
    catalog::cargo(&args).env("PROPTEST_RNG_SEED", &seed.to_string())
}

/// The tests that nextest says failed, each once.
fn failed(said: &str) -> Result<Vec<String>, String> {
    let line =
        Regex::new(r"(?m)^ +(?:FAIL|TIMEOUT|SIG[A-Z]+|ABORT) \[[^\]]*\] (?:\([^)]*\) )?(.+)$");
    let line = line.map_err(|err| err.to_string())?;
    let mut found: Vec<String> = line
        .captures_iter(said)
        .filter_map(|line| Some(line.get(1)?.as_str().trim().to_owned()))
        .collect();
    found.sort();
    found.dedup();
    Ok(found)
}

/// How many tests nextest says it ran.
fn ran(said: &str) -> Result<usize, String> {
    let line = Regex::new(r"(?m)^ +Summary \[[^\]]*\] ([0-9]+) tests? run:");
    let line = line.map_err(|err| err.to_string())?;
    let count = line.captures(said).and_then(|line| line.get(1));
    Ok(count.map_or(0, |count| count.as_str().parse().unwrap_or(0)))
}

/// What the job's summary says of a seed with failures.
fn red(seed: u64, failed: &[String]) -> String {
    let rows: String = failed
        .iter()
        .map(|test| format!("| `{test}` | `{seed}` | `just properties 1 {seed}` |\n"))
        .collect();
    format!(
        "### Property tests failed at seed {seed}\n\n| Test | Seed | Repeat with |\n|:--|:--|:--|\n{rows}\nThe log has the smallest input that fails. It becomes a named test of its own, in the commit that mends it (ver §3).\n"
    )
}

/// Prints `text` and, in a job on GitHub, adds it to the job's summary, so that nobody has to read a log for it.
pub(crate) fn summarise(text: &str) {
    println!("{text}");
    let Some(file) = std::env::var_os("GITHUB_STEP_SUMMARY").filter(|file| !file.is_empty()) else {
        return;
    };
    let opened = fs::OpenOptions::new().append(true).create(true).open(&file);
    if let Err(err) = opened.and_then(|mut file| writeln!(file, "{text}")) {
        eprintln!("xtask: cannot write the job's summary: {err}");
    }
}

/// The property tests of every crate below `crates`.
fn tests(crates: &Path) -> Result<Tests, String> {
    let mut found = Tests::new();
    for package in entries(crates)? {
        let mut names = Vec::new();
        for part in ["src", "tests"] {
            let dir = package.join(part);
            if dir.is_dir() {
                read(&dir, &mut names)?;
            }
        }
        names.sort();
        names.dedup();
        if let (false, Some(name)) = (names.is_empty(), package.file_name()) {
            found.insert(name.to_string_lossy().into_owned(), names);
        }
    }
    Ok(found)
}

fn entries(dir: &Path) -> Result<Vec<std::path::PathBuf>, String> {
    let read = fs::read_dir(dir).and_then(|all| all.map(|one| Ok(one?.path())).collect());
    read.map_err(|err: std::io::Error| format!("{}: {err}", dir.display()))
}

/// Adds the property tests of the Rust files below `dir` to `names`.
fn read(dir: &Path, names: &mut Vec<String>) -> Result<(), String> {
    for path in entries(dir)? {
        if path.is_dir() {
            read(&path, names)?;
        } else if path.extension().is_some_and(|end| end == "rs") {
            let text =
                fs::read_to_string(&path).map_err(|err| format!("{}: {err}", path.display()))?;
            if text.contains("proptest!") {
                let file = syn::parse_file(&text);
                let file = file.map_err(|err| format!("{}: {err}", path.display()))?;
                Found(names).visit_file(&file);
            }
        }
    }
    Ok(())
}

/// Collects the functions of each `proptest!`.
struct Found<'n>(&'n mut Vec<String>);

impl<'ast> Visit<'ast> for Found<'_> {
    fn visit_macro(&mut self, one: &'ast syn::Macro) {
        let named = one.path.segments.last();
        if named.is_some_and(|name| name.ident == "proptest") {
            functions(one.tokens.clone(), self.0);
        }
    }
}

/// The name after each `fn` of `tokens`, bodies left out.
fn functions(tokens: TokenStream, names: &mut Vec<String>) {
    let mut before = false;
    for token in tokens {
        let word = match token {
            TokenTree::Ident(word) => word.to_string(),
            _ => String::new(),
        };
        if before && !word.is_empty() {
            names.push(word.clone());
        }
        before = word == "fn";
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_find_the_property_tests_when_other_tests_stand_beside_them() {
        // given
        let source = "#[test]\nfn plain() {}\nmod m {\n proptest::proptest! {\n #![proptest_config(c())]\n #[test]\n fn one(a in 0..2) { fn inner() {} }\n #[test]\n fn two(b in s()) {}\n }\n}\n";

        // when
        let mut names = Vec::new();
        Found(&mut names).visit_file(&syn::parse_file(source).unwrap());

        // then
        assert_eq!(names, ["one", "two"]);
    }

    #[test]
    fn should_take_only_counts_and_decimal_seeds_when_the_words_are_read() {
        // given
        let read = |words: &[&str]| {
            let words: Vec<String> = words.iter().map(|w| (*w).to_owned()).collect();
            Seeds::parse(&words).map(|seeds| (seeds.count, seeds.from))
        };

        // when
        let good = [
            read(&[]),
            read(&["20"]),
            read(&["1", "18446744073709551615"]),
        ];
        let bad = [
            read(&["0"]),
            read(&["1", "0x2a"]),
            read(&["10001"]),
            read(&["1", "2", "3"]),
        ];

        // then
        assert_eq!(
            good,
            [Some((1, None)), Some((20, None)), Some((1, Some(u64::MAX)))]
        );
        assert_eq!(bad, [None; 4]);
    }
}
