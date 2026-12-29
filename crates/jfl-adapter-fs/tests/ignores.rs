//! A tree is listed as the installed Git lists it: with a `.gitignore` that is a symbolic link (IDX-41:
//! Git from 2.32, which reads no rules from the link) and whatever a line of one says (IDX-42).

use std::fs;
use std::os::unix::fs::symlink;
use std::path::Path;
use std::sync::Barrier;
use std::sync::atomic::{AtomicUsize, Ordering};

use jfl_adapter_fs::walk::list_on;
use jfl_adapter_fs::{FsConfig, FsSourceTree};
use jfl_application::names::nfc;
use jfl_application::source_tree::{ListMode, NameCase};
use jfl_application::{NameForm, NameRules};
use jfl_testkit::exec::InlinePool;
use jfl_testkit::fixtures::{fifo, git::Repo};

#[cfg(test)]
mod support;
use support::{Scratch, uri, write};

/// Every rule file but the links, and each file one of them may decide.
const TREE: [(&str, &[u8]); 21] = [
    (
        ".gitignore",
        b"*.gen.java\n!Keep.gen.java\n/top/\nall/**\ndeep/x/\n",
    ),
    ("b/.gitignore", b"!Ex.java\n!exdir/\n"),
    ("b/c/.gitignore", b"Ex.java\n"),
    ("a/A.java", b""),
    ("a/B.gen.java", b""),
    ("a/Keep.gen.java", b""),
    ("a/sub/A.java", b""),
    ("top/T.java", b""),
    ("q/top/T.java", b""),
    ("all/O.java", b""),
    ("deep/x/D.java", b""),
    ("q/deep/x/D.java", b""),
    ("b/Ex.java", b""),
    ("b/exdir/E.java", b""),
    ("b/c/Ex.java", b""),
    ("b/c/d/Ex.java", b""),
    ("c/Ex.java", b""),
    ("c/exdir/E.java", b""),
    ("c/C.java", b""),
    ("f/F.java", b""),
    ("f/Keep.gen.java", b""),
];

/// Git's list of `root`'s `.java` files, tracked and not, and the walk's, each sorted.
fn lists(root: &Path) -> Result<(Vec<String>, Vec<String>), String> {
    lists_matching(root, NameCase::Exact)
}

/// [`lists`], both comparing names as `case` says.
fn lists_matching(root: &Path, case: NameCase) -> Result<(Vec<String>, Vec<String>), String> {
    let ignored = match case {
        NameCase::Exact => "core.ignoreCase=false",
        NameCase::Ignored => "core.ignoreCase=true",
    };
    let args = [
        "-c",
        ignored,
        "ls-files",
        "-z",
        "--cached",
        "--others",
        "--exclude-standard",
        "--",
        "*.java",
    ];
    let printed = Repo::open(root).git(&args)?;
    let names = printed.split(char::from(0)).map(str::trim);
    let mut git: Vec<String> = names
        .filter(|name| !name.is_empty())
        .map(str::to_owned)
        .collect();
    git.sort_unstable();
    Ok((git, walked_matching(root, case.into())?))
}

#[test]
fn should_list_what_git_lists_when_a_gitignore_is_a_link() {
    // given: a main worktree and one linked to it; `info/exclude` is a link, which Git does follow
    let scratch = Scratch::new("linked-ignores");
    let outside = scratch.path().join("outside");
    write(&outside, "all", b"*.java\nsub/\n").unwrap();
    write(&outside, "exclude", b"Ex.java\nexdir/\n").unwrap();
    let main = Repo::init(&scratch.path().join("main"), &[("README", b"")]).unwrap();
    let linked = main
        .add_worktree(&scratch.path().join("linked"), "other")
        .unwrap();
    let exclude = main.root().join(".git/info/exclude");
    let _ = fs::remove_file(&exclude);
    fs::create_dir_all(exclude.parent().unwrap()).unwrap();
    symlink(outside.join("exclude"), exclude).unwrap();
    for (n, root) in [main.root(), linked.root()].into_iter().enumerate() {
        for (path, bytes) in TREE {
            write(root, path, bytes).unwrap();
        }

        // when
        let (git, plain) = lists(root).unwrap();
        symlink(outside.join("all"), root.join("a/.gitignore")).unwrap();
        symlink(outside.join("nowhere"), root.join("f/.gitignore")).unwrap();
        let (git_linked, with_links) = lists(root).unwrap();

        // then: the links hide nothing, and every other rule counts as it did
        assert_eq!(plain, git, "worktree {n}");
        assert_eq!(with_links, git_linked, "worktree {n}");
        assert_eq!(with_links, plain, "worktree {n}");
        assert_eq!(plain.len(), 10, "worktree {n}: {plain:?}");
    }
}

/// The `.java` files the walk lists below `root`.
fn walked(root: &Path) -> Result<Vec<String>, String> {
    walked_matching(root, NameRules::BYTES)
}

/// [`walked`], names compared as `names` says.
fn walked_matching(root: &Path, names: NameRules) -> Result<Vec<String>, String> {
    let tree = FsSourceTree::new(InlinePool, FsConfig::default());
    let listing = tree
        .list_matching_blocking(&uri(root), ListMode::Paths, names)
        .map_err(|e| e.to_string())?;
    let files = listing.files.iter();
    Ok(files.map(|file| file.path.as_str().to_owned()).collect())
}

#[test]
fn should_open_nothing_behind_a_link_and_block_on_nothing_when_a_gitignore_is_no_file() {
    // given: a read of the FIFO never returns and one of `/dev/zero` never ends
    let scratch = Scratch::new("odd-ignores");
    let pipe = scratch.path().join("pipe");
    fifo(&pipe).unwrap();
    let root = scratch.path().join("main");
    write(&root, ".gitignore", b"X.java\n").unwrap();
    for dir in ["link", "endless", "pipe", "dir"] {
        write(&root, &format!("{dir}/A.java"), b"").unwrap();
        write(&root, &format!("{dir}/X.java"), b"").unwrap();
    }
    symlink(&pipe, root.join("link/.gitignore")).unwrap();
    symlink("/dev/zero", root.join("endless/.gitignore")).unwrap();
    fifo(&root.join("pipe/.gitignore")).unwrap();
    fs::create_dir(root.join("dir/.gitignore")).unwrap();
    fs::create_dir_all(root.join(".git/info")).unwrap();
    fifo(&root.join(".git/info/exclude")).unwrap();

    // when
    let below = walked(&root).unwrap();
    fs::remove_file(root.join(".gitignore")).unwrap();
    symlink(&pipe, root.join(".gitignore")).unwrap();
    let at_the_root = walked(&root).unwrap();

    // then: they have no rules, and the root's count until it is such a link too
    let named = ["dir/A.java", "endless/A.java", "link/A.java", "pipe/A.java"];
    assert_eq!(below, named);
    assert_eq!(at_the_root.len(), 8, "{at_the_root:?}");
}

#[test]
fn should_apply_the_rules_of_every_directory_when_together_they_are_more_than_is_held_at_once() {
    // given: 2.5 MB of rules in all, a few KB of them needed at any time
    let scratch = Scratch::new("many-ignores");
    let mut rules = b"X.java\n".to_vec();
    rules.resize(12 * 1024, b'#');
    for n in 0..200 {
        let dir = format!("{}/{n}", n % 20);
        write(scratch.path(), &format!("{dir}/.gitignore"), &rules).unwrap();
        write(scratch.path(), &format!("{dir}/A.java"), b"").unwrap();
        write(scratch.path(), &format!("{dir}/below/X.java"), b"").unwrap();
    }

    // when
    let files = walked(scratch.path()).unwrap();

    // then
    assert_eq!(files.len(), 200);
    assert!(files.iter().all(|file| file.ends_with("/A.java")));
}

#[test]
fn should_hide_nothing_below_when_nested_gitignores_are_together_more_than_is_held_at_once() {
    // given: each directory needs its own rules and those of every one above it that fitted. Of 512 KiB
    //   d            200 KiB                  fits
    //   d/d          200 + 200 = 400 KiB      fits
    //   d/d/d        400 + 200 = 600 KiB      does not: nothing is hidden there
    //   d/d/d/d      400 + 200 = 600 KiB      does not, whatever is still held of the two that fitted
    //   d/d/d/d/d    400 KiB + 7 bytes        fits
    let scratch = Scratch::new("deep-ignores");
    let mut rules = b"X.java\n".to_vec();
    rules.resize(200 * 1024, b'#');
    let mut dir = String::new();
    for _ in 0..4 {
        dir.push_str("d/");
        write(scratch.path(), &format!("{dir}.gitignore"), &rules).unwrap();
        write(scratch.path(), &format!("{dir}X.java"), b"").unwrap();
    }
    write(scratch.path(), &format!("{dir}d/.gitignore"), b"X.java\n").unwrap();
    write(scratch.path(), &format!("{dir}d/X.java"), b"").unwrap();

    // when
    let listing = FsSourceTree::new(InlinePool, FsConfig::default())
        .list_blocking(&uri(scratch.path()), ListMode::Paths)
        .unwrap();

    // then: listed where the sum is past 512 KiB, and nowhere else
    let files: Vec<&str> = listing.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(files, ["d/d/d/X.java", "d/d/d/d/X.java"]);
    assert_eq!(listing.unknown_ignores, 2);
}

/// The root and the directories `a` and `b`, each with rules of which two fit. They hide every `X.java`.
fn two_beside(root: &Path) -> Result<(), String> {
    let mut rules = b"X.java\n".to_vec();
    rules.resize(200 * 1024, b'#');
    for dir in ["", "a/", "b/"] {
        write(root, &format!("{dir}.gitignore"), &rules)?;
        write(root, &format!("{dir}in/A.java"), b"")?;
        write(root, &format!("{dir}in/X.java"), b"")?;
    }
    Ok(())
}

#[test]
fn should_apply_the_rules_of_two_directories_when_one_thread_goes_from_one_to_the_other() {
    // given
    let scratch = Scratch::new("beside-ignores");
    two_beside(scratch.path()).unwrap();
    let config = FsConfig {
        walk_threads: 1,
        ..FsConfig::default()
    };

    // when
    let listing = FsSourceTree::new(InlinePool, config)
        .list_blocking(&uri(scratch.path()), ListMode::Paths)
        .unwrap();

    // then: those of the first are no longer held when the second's are read
    let files: Vec<&str> = listing.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(files, ["a/in/A.java", "b/in/A.java", "in/A.java"]);
    assert_eq!(listing.unknown_ignores, 0);
}

/// Where the walk asks for a directory's device, the threads in `a` and in `b` wait for each other, once
/// each, so that both hold their directory's rules.
static BOTH: Barrier = Barrier::new(2);
static MET: AtomicUsize = AtomicUsize::new(0);

fn meet(path: &Path) -> Option<u64> {
    let beside = path.ends_with("a/in") || path.ends_with("b/in");
    if beside && MET.fetch_add(1, Ordering::SeqCst) < 2 {
        BOTH.wait();
    }
    Some(1)
}

#[test]
fn should_apply_the_rules_of_two_directories_when_threads_hold_both_at_once() {
    // given
    let scratch = Scratch::new("crowded-ignores");
    two_beside(scratch.path()).unwrap();
    let config = FsConfig {
        walk_threads: 2,
        ..FsConfig::default()
    };

    // when
    let listing = list_on(
        scratch.path(),
        ListMode::Paths,
        NameRules::BYTES,
        &config,
        meet,
    );

    // then: what one thread finds, once, and it was walked again for that
    let files: Vec<&str> = listing.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(files, ["a/in/A.java", "b/in/A.java", "in/A.java"]);
    assert_eq!((listing.unknown_ignores, listing.unlisted_count), (0, 0));
    assert_eq!(MET.load(Ordering::SeqCst), 4);
}

#[test]
fn should_hide_nothing_below_when_a_gitignore_is_too_long_or_a_line_of_it_is_unknown() {
    // given: Git reads `!X.java` in each, which shows what the root's file hides
    let scratch = Scratch::new("unread-ignores");
    let root = scratch.path();
    write(root, ".gitignore", b"X.java\n").unwrap();
    let mut long = b"!X.java\n".to_vec();
    long.resize(256 * 1024 + 1, b'#');
    write(root, "long/.gitignore", &long).unwrap();
    write(root, "unknown/.gitignore", "![éX].java\n".as_bytes()).unwrap();
    for file in ["X.java", "long/X.java", "long/sub/X.java", "unknown/X.java"] {
        write(root, file, b"").unwrap();
    }

    // when
    let files = walked(root).unwrap();
    let listing = FsSourceTree::new(InlinePool, FsConfig::default())
        .list_blocking(&uri(root), ListMode::Paths)
        .unwrap();

    // then: and both are counted, though neither is a gap
    assert_eq!(files, ["long/X.java", "long/sub/X.java", "unknown/X.java"]);
    assert_eq!((listing.unknown_ignores, listing.unlisted_count), (2, 0));
}

/// Lines whose meaning differs between Git and other readers of globs, or once did here.
const LINES: [&[u8]; 50] = [
    b"{A,B}.java",
    b"*.{java,class}",
    b"/{A,B}.java",
    b"\\{A,B\\}.java",
    b"a{b",
    b"a{b*",
    b"a}b,.java",
    b"***",
    b"***.java",
    b"d/***/A.java",
    b"/***/A.java",
    b"***/A.java",
    b"d/***",
    b"d**/A.java",
    b"d**/**/A.java",
    b"d**\\/A.java",
    b"d**",
    b"/d**",
    b"d/A**",
    b"d/e**/A.java",
    b"d**e/A.java",
    b"d/**\\/A.java",
    b"d\\/A.java",
    b"**/e/**/A.java",
    b"[AB].java",
    b"[!A].java",
    b"d[!x]A.java",
    b"d/[^A]*",
    b"[AB.java",
    b"[ab",
    b"[]A].java",
    b"[]-a].java",
    b"[z-aA].java",
    b"[\\]A].java",
    b"[A\\-B].java",
    b"[A-\\B].java",
    b"[[:upper:]].java",
    b"[[:nope:]A].java",
    b"[[:].java",
    b"[!-~].java",
    b"[!^].java",
    b"A.java\\",
    b"\\A.java",
    b"A.java  ",
    b"a\\ b.java",
    b"?.java",
    b"??.java",
    b"d//A.java",
    b"d/",
    b"A.java\r",
];

/// A line, and the files on which two Gits differ where it hides and where it shows again.
type TwoWays = (
    &'static [u8],
    &'static [&'static str],
    &'static [&'static str],
);

/// The lines of [`LINES`] that Git reads in two ways, and the files on which the ways differ, where the
/// line hides and where it shows again: a run of stars right after a plain name crosses directories
/// before Git 2.52 and is one star since. The walk lists such a file whichever Git is installed.
const READ_IN_TWO_WAYS: [TwoWays; 5] = [
    // Once `d`, then `**/A.java`; now `d*/A.java`.
    (
        b"d**/A.java",
        &["d/e/A.java", "d/e/f/A.java", "dA.java"],
        &["d/e/A.java", "d/e/f/A.java", "dA.java"],
    ),
    // The second run still crosses directories, but there has to be a slash before it now.
    (b"d**/**/A.java", &["dA.java"], &["dA.java"]),
    // As the first, but a slash that is escaped had to be there before too.
    (
        b"d**\\/A.java",
        &["d/e/A.java", "d/e/f/A.java"],
        &["d/e/A.java", "d/e/f/A.java"],
    ),
    // Once all that starts with `d`, at any depth; now the names `d*` alone. Where it hides that is the
    // same: a hidden directory hides what is in it.
    (
        b"/d**",
        &[],
        &[
            "d/A.java",
            "d/B.java",
            "d/e/A.java",
            "d/e/f/A.java",
            "de/A.java",
        ],
    ),
    // Once `d/e`, then `**/A.java`; now `d/e*/A.java`.
    (b"d/e**/A.java", &["d/e/f/A.java"], &["d/e/f/A.java"]),
];

/// What is below the directory each line is tried in.
const NAMES: [&str; 19] = [
    "A.java",
    "B.java",
    "C.java",
    "-.java",
    "].java",
    "^.java",
    "é.java",
    "a b.java",
    "a{b/A.java",
    "a}b,.java",
    "[ab/A.java",
    "[AB.java",
    "{A,B}.java",
    "d/A.java",
    "d/B.java",
    "d/e/A.java",
    "d/e/f/A.java",
    "de/A.java",
    "dA.java",
];

/// Lines whose meaning differs with `core.ignoreCase`.
const CASED_LINES: [&[u8]; 34] = [
    b"a.java",
    b"A.JAVA",
    b"*.Java",
    b"/a.java",
    b"D/",
    b"D/a.java",
    b"/D/E/**",
    b"**/F/a.java",
    b"D**/A.java",
    b"D/**/a.java",
    b"\\A.java",
    b"\\a.java",
    b"[A].java",
    b"[a].java",
    b"[!A].java",
    b"[!a].java",
    b"[AB].java",
    b"[A-C].java",
    b"[a-c].java",
    b"[!A-C].java",
    b"[Y-b].java",
    b"[\\A-B].java",
    b"[\\A].java",
    b"[[:upper:]].java",
    b"[[:lower:]].java",
    b"[![:upper:]].java",
    b"[[:alpha:]]*",
    b"[[:UPPER:]].java",
    b"[Ab].java",
    b"*[V]a",
    b"?.JAVA",
    b"\xc3\x89.java",
    b"\xc3\xa9.JAVA",
    b"DE/*",
];

/// The line of [`CASED_LINES`] that is read in two ways, as the first of [`READ_IN_TWO_WAYS`] is. On a
/// disk that takes `e` and `E` for one name (macOS's), `d/E/f/A.java` is in the `d/e/` made before it.
const CASED_IN_TWO_WAYS: [TwoWays; 1] = [(
    b"D**/A.java",
    &["d/e/A.java", "d/E/f/A.java", "d/e/f/A.java"],
    &["d/e/A.java", "d/E/f/A.java", "d/e/f/A.java"],
)];

/// What is below the directory each of [`CASED_LINES`] is tried in.
const CASED_NAMES: [&str; 12] = [
    "A.java",
    "a.java",
    "B.java",
    "b.java",
    "z.java",
    "_.java",
    "\u{e9}.java",
    "d/A.java",
    "D/a.java",
    "d/e/A.java",
    "d/E/f/A.java",
    "de/A.java",
];

/// Writes each of `lines` as a directory's only rule, and as the one that shows again what the line
/// before it hides, over `NAMES`; the directories are `<n>/hides` and `<n>/shows`.
fn try_lines<'l>(root: &Path, lines: impl Iterator<Item = &'l [u8]>) -> Result<(), String> {
    try_lines_over(root, lines, &NAMES)
}

/// [`try_lines`] over `names`.
fn try_lines_over<'l>(
    root: &Path,
    lines: impl Iterator<Item = &'l [u8]>,
    names: &[&str],
) -> Result<(), String> {
    for (n, line) in lines.enumerate() {
        for (dir, before) in [("hides", b"".as_slice()), ("shows", b"*.java\n!")] {
            let dir = format!("{n}/{dir}");
            write(root, &format!("{dir}/.gitignore"), &[before, line].concat())
                .map_err(|e| e.to_string())?;
            for name in names {
                write(root, &format!("{dir}/{name}"), b"").map_err(|e| e.to_string())?;
            }
        }
    }
    Ok(())
}

#[test]
fn should_list_what_git_lists_when_a_line_is_read_otherwise_by_other_globs() {
    // given
    let scratch = Scratch::new("odd-lines");
    let repo = Repo::init(&scratch.path().join("main"), &[("README", b"")]).unwrap();
    try_lines(repo.root(), LINES.into_iter()).unwrap();

    // when
    let (git, walked) = lists(repo.root()).unwrap();

    // then
    assert_same(&git, &walked);
}

/// Asserts that `walked` is Git's list, naming what is only in one; the walk may have the files on
/// which two Gits differ too. [`CASED_LINES`] are tried in `cased`, [`LINES`] at the root.
fn assert_same(git: &[String], walked: &[String]) {
    let differs = |of: &[String], from: &[String]| -> Vec<String> {
        let missing = of.iter().filter(|path| !from.contains(path));
        missing.cloned().collect()
    };
    assert_eq!(differs(git, walked), [""; 0], "hidden, and Git shows them");
    let mut more = differs(walked, git);
    more.retain(|path| match path.strip_prefix("cased/") {
        Some(path) => !read_in_two_ways(path, &CASED_LINES, &CASED_IN_TWO_WAYS),
        None => !read_in_two_ways(path, &LINES, &READ_IN_TWO_WAYS),
    });
    assert_eq!(more, [""; 0], "shown, and Git hides them");
}

/// Whether `path`, a file of [`try_lines_over`] over `lines`, is one of those named for its line in
/// `two_ways`.
fn read_in_two_ways(path: &str, lines: &[&[u8]], two_ways: &[TwoWays]) -> bool {
    let mut parts = path.splitn(3, '/');
    let (Some(n), Some(dir), Some(file)) = (parts.next(), parts.next(), parts.next()) else {
        return false;
    };
    let line = n.parse::<usize>().ok().and_then(|n| lines.get(n));
    two_ways.iter().any(|(of, hides, shows)| {
        let files = if dir == "hides" { hides } else { shows };
        line == Some(of) && files.contains(&file)
    })
}

#[test]
fn should_hide_only_what_every_git_hides_when_stars_follow_a_name() {
    // given: whatever Git is installed, none is asked
    let scratch = Scratch::new("two-ways");
    let root = scratch.path();
    try_lines(root, READ_IN_TWO_WAYS.into_iter().map(|(line, ..)| line)).unwrap();

    // when
    let files = walked(root).unwrap();

    // then: a file on which the ways differ is there, and what both of them match is decided
    let there = |n: usize, dir: &str, name: &str| files.contains(&format!("{n}/{dir}/{name}"));
    let both = [
        "d/A.java",
        "d/e/f/A.java",
        "de/A.java",
        "dA.java",
        "d/e/A.java",
    ];
    for ((n, (_, hides, shows)), both) in READ_IN_TWO_WAYS.iter().enumerate().zip(both) {
        for (dir, names) in [("hides", hides), ("shows", shows)] {
            for name in *names {
                assert!(there(n, dir, name), "{n}/{dir}: {name}");
            }
        }
        assert!(!there(n, "hides", both), "{n} does not hide {both}");
        assert!(there(n, "shows", both), "{n} hides {both}");
    }
}

#[test]
fn should_list_what_git_lists_when_the_repository_ignores_case() {
    // given: names that differ in case alone are different files on Linux, and one on a disk that
    // ignores case (macOS's), under the name written first
    let scratch = Scratch::new("cased-lines");
    let repo = Repo::init(&scratch.path().join("main"), &[("README", b"")]).unwrap();
    let root = repo.root();
    try_lines(root, LINES.into_iter()).unwrap();
    try_lines_over(&root.join("cased"), CASED_LINES.into_iter(), &CASED_NAMES).unwrap();
    write(root, ".gitignore", b"build/\nkeep.java\n").unwrap();
    write(root, "own/.gitignore", b"*.java\n!keep.java\n").unwrap();
    for file in [
        "Build/B.java",
        "own/Keep.java",
        "own/Other.java",
        "x/.GIT/G.java",
    ] {
        write(root, file, b"").unwrap();
    }

    // when
    let (git, walked) = lists_matching(root, NameCase::Ignored).unwrap();
    let (mut git_exact, walked_exact) = lists_matching(root, NameCase::Exact).unwrap();
    // Where the disk ignores case and Git was told it does not, `x/.GIT` is found as `x/.git`: the walk
    // takes `x` for a nested worktree, and Git, which finds no repository in it, lists its file.
    if fs::symlink_metadata(root.join("x/.git")).is_ok() {
        git_exact.retain(|path| path != "x/.GIT/G.java");
    }

    // then
    assert_same(&git, &walked);
    assert_same(&git_exact, &walked_exact);
    let differs =
        |file: &str| [&walked, &walked_exact].map(|files| files.iter().any(|f| f == file));
    assert_eq!(differs("Build/B.java"), [false, true]);
    assert_eq!(differs("own/Keep.java"), [true, false]);
    assert_eq!(differs("own/Other.java"), [false, false]);
}

/// Files whose names have each accent by itself, as a Mac's disk may keep them.
const NAMES_IN_PARTS: [&str; 8] = [
    "E\u{301}.java",
    "e\u{301}.java",
    "A.java",
    "de\u{301}/A.java",
    "de\u{301}/E\u{301}.java",
    "de\u{301}/e\u{301}/e\u{302}\u{301}.java",
    "d/e\u{301}/B.java",
    "d/B.java",
];

/// Lines in either spelling, and some that both match.
const LINES_IN_EITHER_FORM: [&str; 18] = [
    "\u{c9}.java",
    "E\u{301}.java",
    "\u{e9}/",
    "e\u{301}/",
    "d\u{e9}/A.java",
    "de\u{301}/A.java",
    "/d\u{e9}/\u{c9}.java",
    "**/\u{e9}/B.java",
    "**/e\u{301}/B.java",
    "d\u{e9}/\u{e9}/\u{1ebf}.java",
    "\u{e9}*",
    "e*",
    "d?/",
    "d??/",
    "?.java",
    "??.java",
    "*\u{e9}.java",
    "d*/A.java",
];

#[test]
fn should_list_what_git_lists_of_the_composed_names_when_a_mac_s_git_composes_them() {
    // given: the same files twice, with each name in parts, and composed as that Git would read it. The Git
    // here reads names as they are, so it is asked about the second tree.
    let scratch = Scratch::new("two-forms");
    let own = "own/de\u{301}";
    let made = |dir: &str, form: fn(&str) -> String| {
        let repo = Repo::init(&scratch.path().join(dir), &[("README", b"")]).unwrap();
        let names = NAMES_IN_PARTS.map(form);
        let names: Vec<&str> = names.iter().map(String::as_str).collect();
        let lines = LINES_IN_EITHER_FORM.iter().map(|line| line.as_bytes());
        try_lines_over(repo.root(), lines, &names).unwrap();
        let own = form(own);
        let rules = "*.java\n!\u{c9}.java\n!o\u{301}.java\n".as_bytes();
        write(repo.root(), &format!("{own}/.gitignore"), rules).unwrap();
        for name in ["E\u{301}.java", "o\u{301}.java", "in/E\u{301}.java"] {
            write(repo.root(), &format!("{own}/{}", form(name)), b"").unwrap();
        }
        repo
    };
    let parts = made("parts", str::to_owned);
    let composed = made("composed", |name| nfc(name).into_owned());

    for case in [NameCase::Exact, NameCase::Ignored] {
        // when
        let (git, walked_composed) = lists_matching(composed.root(), case).unwrap();
        let of = |form| walked_matching(parts.root(), NameRules { case, form }).unwrap();
        let (walked, as_is) = (of(NameForm::Composed), of(NameForm::AsIs));

        // then: the same files, each as its disk has it
        let mut seen: Vec<String> = walked.iter().map(|path| nfc(path).into_owned()).collect();
        seen.sort_unstable();
        assert_eq!(seen, git, "{case:?}");
        assert_eq!(walked_composed, git, "{case:?}");
        let on_disk = |path: &String| parts.root().join(path).is_file() && *path != nfc(path);
        assert!(walked.iter().any(on_disk));
        assert_ne!(walked, as_is, "{case:?}");
        let kept = |files: &[String]| files.contains(&format!("{own}/E\u{301}.java"));
        assert_eq!((kept(&walked), kept(&as_is)), (true, false), "{case:?}");
    }
}

#[test]
fn should_be_sure_of_a_name_when_its_language_is_one_the_composing_is_known_for() {
    // given: a name in each language, as the disk may have it, and whether what Git makes of it is known
    let names = [
        ("Vietnamese", "Tie\u{302}\u{301}ngVie\u{323}\u{302}t", true),
        ("Vietnamese, composed", "Ti\u{1ebf}ngVi\u{1ec7}t", true),
        (
            "Korean",
            "\u{1112}\u{1161}\u{11ab}\u{1100}\u{116e}\u{11a8}\u{110b}\u{1165}",
            true,
        ),
        ("Korean, composed", "\u{d55c}\u{ad6d}\u{c5b4}", true),
        ("Japanese", "\u{30c6}\u{3099}\u{30fc}\u{30bf}", true),
        ("Japanese, composed", "\u{30c7}\u{30fc}\u{30bf}", true),
        (
            "Greek",
            "\u{395}\u{3bb}\u{3bb}\u{3b7}\u{3bd}\u{3b9}\u{3ba}\u{3b1}\u{301}",
            true,
        ),
        (
            "Greek, composed",
            "\u{395}\u{3bb}\u{3bb}\u{3b7}\u{3bd}\u{3b9}\u{3ba}\u{3ac}",
            true,
        ),
        ("Arabic, composed", "\u{623}\u{62d}\u{645}\u{62f}", true),
        ("Arabic", "\u{627}\u{654}\u{62d}\u{645}\u{62f}", false),
        ("Hindi", "\u{939}\u{93f}\u{928}\u{94d}\u{926}\u{940}", false),
    ];
    let scratch = Scratch::new("languages");
    let rules = NameRules {
        case: NameCase::Exact,
        form: NameForm::Composed,
    };
    for (n, (language, name, known)) in names.into_iter().enumerate() {
        let root = scratch.path().join(n.to_string());
        write(&root, &format!("shown/{name}.java"), b"").unwrap();
        write(&root, &format!("hidden/{name}.java"), b"").unwrap();
        let line = format!("{}.java\n", nfc(name));
        write(&root, "hidden/.gitignore", line.as_bytes()).unwrap();

        // when
        let listing = FsSourceTree::new(InlinePool, FsConfig::default())
            .list_matching_blocking(&uri(&root), ListMode::Paths, rules)
            .unwrap();

        // then: a known one is hidden by its line and no gap, any other is listed and one
        let want = if known { (1, 0) } else { (2, 2) };
        let got = (listing.files.len(), listing.unlisted_count);
        assert_eq!(got, want, "{language}: {:?}", listing.unlisted);
    }
}

#[test]
fn should_hide_nothing_below_a_directory_when_what_git_makes_of_its_name_is_not_known() {
    // given: a directory whose marks are in the other order, and one named as a Mac's Git sees that one: the
    // first mark composed, the second left. A rule shows a file in it again by that name. Each has a tree of its own,
    // with a plain name: a Mac's disk takes the two spellings for one directory.
    let scratch = Scratch::new("unsure-directory");
    let made = |tree: &str, dir: &str| {
        let repo = Repo::init(&scratch.path().join(tree), &[("README", b"")]).unwrap();
        let rules = "*.java\n!/\u{e2}\u{323}/A.java\n!/\u{e2}\u{323}/in/A.java\n";
        write(repo.root(), ".gitignore", rules.as_bytes()).unwrap();
        for file in ["A.java", "in/A.java", "in/B.java"] {
            write(repo.root(), &format!("{dir}/{file}"), b"").unwrap();
        }
        // No source below it, so it is no gap.
        write(repo.root(), &format!("docs/{dir}/notes.txt"), b"").unwrap();
        repo
    };
    let on_disk = made("on-disk", "a\u{302}\u{323}");
    let as_seen = made("as-seen", "\u{e2}\u{323}");
    let rules = NameRules {
        case: NameCase::Exact,
        form: NameForm::Composed,
    };

    // when
    let (git, _) = lists(as_seen.root()).unwrap();
    let listing = FsSourceTree::new(InlinePool, FsConfig::default())
        .list_matching_blocking(&uri(on_disk.root()), ListMode::Paths, rules)
        .unwrap();

    // then: all that Git shows is listed, here with one file it hides, and each is a gap
    assert_eq!(git, ["\u{e2}\u{323}/A.java", "\u{e2}\u{323}/in/A.java"]);
    let listed: Vec<&str> = listing.files.iter().map(|f| f.path.as_str()).collect();
    let below = ["A.java", "in/A.java", "in/B.java"].map(|f| format!("a\u{302}\u{323}/{f}"));
    assert_eq!(listed, below);
    assert_eq!((listing.unlisted_count, listing.unsure_count), (3, 3));
}

#[test]
fn should_hide_nothing_git_shows_when_a_class_holds_some_bytes_outside_ascii() {
    // given: Git compares bytes, and the last one of `é` is in the class, that of `ł` is not
    let scratch = Scratch::new("bytes-in-a-class");
    let repo = Repo::init(&scratch.path().join("main"), &[("README", b"")]).unwrap();
    let root = repo.root();
    write(root, ".gitignore", "*[é].java\n".as_bytes()).unwrap();
    for name in ["é.java", "ł.java", "A.java"] {
        write(root, name, b"").unwrap();
    }

    // when
    let (git, walked) = lists(root).unwrap();

    // then: no glob says so, so the line hides nothing
    assert_eq!(git.len(), 2, "{git:?}");
    assert_eq!(walked, ["A.java", "é.java", "ł.java"]);
}

#[test]
fn should_hide_nothing_git_shows_when_a_line_is_any_three_pieces_of_a_pattern() {
    // given: some of these no glob is known for, which may only show more
    let pieces: [&[u8]; 13] = [
        b"A",
        b"d",
        b"*",
        b"**",
        b"***",
        b"/",
        b"?",
        b"{A,B}",
        b"[!A]",
        b"[A",
        b"\\",
        b".java",
        b"[\xc3\xa9]",
    ];
    let mut lines = Vec::new();
    for first in pieces {
        for second in pieces {
            lines.extend(pieces.map(|third| [first, second, third].concat()));
        }
    }
    let scratch = Scratch::new("any-lines");
    let repo = Repo::init(&scratch.path().join("main"), &[("README", b"")]).unwrap();
    // One in five, so that a run stays short; every pair of pieces is among them.
    let tried = lines.iter().step_by(5).map(Vec::as_slice);
    try_lines(repo.root(), tried).unwrap();

    // when
    let (git, walked) = lists(repo.root()).unwrap();

    // then
    let walked: std::collections::HashSet<String> = walked.into_iter().collect();
    let hidden: Vec<&String> = git.iter().filter(|path| !walked.contains(*path)).collect();
    assert!(git.len() > 1_000, "{} files", git.len());
    assert!(hidden.is_empty(), "{hidden:?}");
}
