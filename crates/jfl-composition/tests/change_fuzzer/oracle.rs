//! What an answer has to hold, read off the disk by rules written here a second time (ver §1 rule 1:
//! an oracle must not share the product's assumptions): nothing of a product crate is imported.
//!
//! **What it models** (plan §4.2, §4.3), for the worktree at a root:
//! - every regular `.java` file below the root, links never followed, hidden directories included;
//! - left out: `.git`; `.claude/worktrees/`; a directory below the root with an entry named `.git` of
//!   any kind; `build` beside a `pom.xml`; what an ignore file names;
//! - ignore files: `.gitignore` in any directory, one that is a link counting for nothing (Git 2.32),
//!   and the repository's `info/exclude`. Two kinds of line: `name/`, a directory of that name, and `name`, anything of
//!   that name, each at any depth below;
//! - a tracked file is in however it is ignored or built over, unless it lies in another worktree,
//!   below `.claude/worktrees/` or behind a link;
//! - a `.kt` file by the same rules: an answer about symbols counts every one, and one about a method
//!   names each whole word that is its name and counts the files that are not UTF-8 (IDX-34).
//!
//! **What it leaves out**, so the fuzzer never makes it: every other ignore pattern (`!`, `/`, `*`,
//! comments), the other build files and output directories, `.gradle`, names that are not plain
//! ASCII, unreadable files, every other language and Kotlin's other ways to name a method (`jfl-composition`'s
//! `tests/definitions/other_languages.rs`), mounts (`just mount-tests`), and Java's scoping: every spelling of a word asked about is one site.

use std::collections::BTreeSet;
use std::path::Path;

/// A place in a file: its path below the worktree's root, line, start and end column, 0-based.
pub(crate) type Site = (String, u32, u32, u32);

/// `dir` and `name` joined, `dir` being empty for the root.
pub(crate) fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_owned()
    } else {
        format!("{dir}/{name}")
    }
}

/// The names directly in `dir`, in order; none when it cannot be read.
pub(crate) fn names(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    names.sort();
    names
}

fn is_dir(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|m| m.is_dir())
}

fn is_file(path: &Path) -> bool {
    path.symlink_metadata().is_ok_and(|m| m.is_file())
}

/// Whether `dir`, below a root, is a worktree of its own.
fn another_root(dir: &Path) -> bool {
    dir.join(".git").symlink_metadata().is_ok()
}

/// The files with extension `ends` the worktree at `root` owns, with `tracked` the paths of its index and `exclude`
/// the text of its repository's `info/exclude`.
pub(crate) fn owned(
    root: &Path,
    ends: &str,
    tracked: &[String],
    exclude: &str,
) -> BTreeSet<String> {
    let rules = |text: &str| -> Vec<String> { text.lines().map(str::to_owned).collect() };
    let mut files = BTreeSet::new();
    let mut todo = vec![(String::new(), rules(exclude))];
    while let Some((dir, mut ignored)) = todo.pop() {
        let at = root.join(&dir);
        let own = at.join(".gitignore");
        if is_file(&own) {
            ignored.extend(rules(&std::fs::read_to_string(own).unwrap()));
        }
        let named = |name: &str| ignored.iter().any(|line| line == name);
        for name in names(&at) {
            let (path, below) = (at.join(&name), join(&dir, &name));
            if is_dir(&path) {
                let out = name == ".git"
                    || agents(&below)
                    || another_root(&path)
                    || (name == "build" && at.join("pom.xml").symlink_metadata().is_ok())
                    || named(&name)
                    || named(&format!("{name}/"));
                if !out {
                    todo.push((below, ignored.clone()));
                }
            } else if is_file(&path) && name.ends_with(ends) && !named(&name) {
                files.insert(below);
            }
        }
    }
    files.extend(
        tracked
            .iter()
            .filter(|path| path.ends_with(ends) && is_file(&root.join(path)))
            .filter(|path| {
                parents(path).all(|dir| {
                    !agents(dir) && is_dir(&root.join(dir)) && !another_root(&root.join(dir))
                })
            })
            .cloned(),
    );
    files
}

/// Whether `dir` is where agents keep their worktrees.
fn agents(dir: &str) -> bool {
    dir == ".claude/worktrees" || dir.ends_with("/.claude/worktrees")
}

/// The directories above `path`, below the root, innermost first.
fn parents(path: &str) -> impl Iterator<Item = &str> {
    std::iter::successors(path.rsplit_once('/'), |(dir, _)| dir.rsplit_once('/'))
        .map(|(dir, _)| dir)
}

/// The directories below `root` that are worktrees of their own, wherever they lie; links not
/// followed.
pub(crate) fn other_roots(root: &Path) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    let mut todo = vec![String::new()];
    while let Some(dir) = todo.pop() {
        for name in names(&root.join(&dir)) {
            let below = join(&dir, &name);
            let path = root.join(&below);
            if name == ".git" || !is_dir(&path) {
                continue;
            }
            if another_root(&path) {
                found.insert(below.clone());
            }
            todo.push(below);
        }
    }
    found
}

/// Whether `path` lies in one of `roots`.
pub(crate) fn lies_in(path: &str, roots: &BTreeSet<String>) -> bool {
    parents(path).any(|dir| roots.contains(dir))
}

/// What `files` of `root`, in another language, add to an answer about the method `word`: every place
/// where it is a whole word, and how many of the files are no UTF-8 text, so may use it unseen.
pub(crate) fn naming(root: &Path, files: &BTreeSet<String>, word: &str) -> (BTreeSet<Site>, usize) {
    let part = |c: Option<char>| c.is_some_and(|c| c == '_' || c.is_ascii_alphanumeric());
    let (text, unread): (BTreeSet<String>, BTreeSet<String>) = files
        .iter()
        .cloned()
        .partition(|file| std::fs::read_to_string(root.join(file)).is_ok());
    let mut found = sites(root, &text, word);
    found.retain(|(file, line, start, end)| {
        let text = std::fs::read_to_string(root.join(file)).unwrap();
        let line = text.lines().nth(usize::try_from(*line).unwrap()).unwrap();
        let (before, after) = (
            line.get(..usize::try_from(*start).unwrap()).unwrap(),
            line.get(usize::try_from(*end).unwrap()..).unwrap(),
        );
        !part(before.chars().next_back()) && !part(after.chars().next())
    });
    (found, unread.len())
}

/// Every `word` in `files` of `root`.
pub(crate) fn sites(root: &Path, files: &BTreeSet<String>, word: &str) -> BTreeSet<Site> {
    let number = |n: usize| u32::try_from(n).unwrap();
    let mut out = BTreeSet::new();
    for file in files {
        let text = std::fs::read_to_string(root.join(file)).unwrap();
        for (n, line) in text.lines().enumerate() {
            for (at, _) in line.match_indices(word) {
                let end = at.saturating_add(word.len());
                out.insert((file.clone(), number(n), number(at), number(end)));
            }
        }
    }
    out
}
