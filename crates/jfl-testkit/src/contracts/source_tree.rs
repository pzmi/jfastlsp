//! The `source_tree` contract (ver §5, plan §6.4): listing honours the exclusions of plan §4.2
//! and never follows a link (plan §11), a gap is reported and never dropped, stat reflects writes,
//! reads are bounded, a prefetch is only a hint, and a watch hints changes and reports overflow.
//! Checked the same way against [`crate::fakes::source_tree::FakeSourceTree`]
//! (`contracts::source_tree::tests` here) and against `jfl-adapter-fs` in
//! `crates/jfl-adapter-fs/tests/contract.rs`.
//!
//! Each case asks the [`Factory`] for a fresh, empty tree ([`Fixture`]), builds what it needs
//! through the fixture's own vocabulary (paths are `/`-separated, under the root), and drives the
//! port. A watch is read under [`crate::poll::wait_until`], never with a sleep, and every case that
//! reads one runs twice: with the blocking `try_next` and with the async `next_ready`.
//!
//! The suite's own tests run it against deliberately broken implementations and assert each fails
//! the case it should (`source_tree::tests`).

use std::collections::BTreeSet;
use std::time::Duration;

use jfl_application::source_tree::{
    Exclusion, FileStat, FsKind, Hint, Hints, Links, ListMode, Listing, NameCase, RescanReason,
    Skipped, SourceTree, SourceTreeError, UnlistedReason, cookie_name,
};
use jfl_application::{NameForm, NameRules, RootFate};
use jfl_domain::{FileUri, RelPath};

use crate::contracts::{NonUtf8Name, non_utf8_names};
use crate::exec::block_on;
use crate::poll::wait_until;

/// How long a case waits for a hint from a real watcher: generous, since a loaded machine delays
/// inotify delivery; a passing case returns as soon as the hint arrives.
pub const HINT_DEADLINE: Duration = Duration::from_secs(20);

/// How long the rest wait once a case that reads a watch has failed: a deaf watch fails nearly
/// every one of them, and 20 s each is more than the test runner gives a test, which then kills it
/// and names no case. The run is red already, so what a loaded machine adds to the list costs
/// nothing.
const AFTER_A_FAILURE: Duration = Duration::from_millis(500);

/// A fresh tree under test, with the means to change it.
pub trait Fixture {
    /// The implementation under test.
    type Tree: SourceTree;

    /// The implementation, answering for [`Fixture::root`].
    fn tree(&self) -> &Self::Tree;

    /// The root: an empty directory when the fixture is made.
    fn root(&self) -> &FileUri;

    /// Writes a file, creating its parents.
    fn write(&self, path: &str, bytes: &[u8]) -> Result<(), String>;

    /// Creates a directory and its parents.
    fn mkdir(&self, path: &str) -> Result<(), String>;

    /// Removes a file or a directory tree.
    fn remove(&self, path: &str) -> Result<(), String>;

    /// Renames a file or a directory, as `mv` within one filesystem does.
    fn rename(&self, from: &str, to: &str) -> Result<(), String>;

    /// A symbolic link at `path` to a directory outside the root that holds `Outside.java`.
    fn link_outside(&self, path: &str) -> Result<(), String>;

    /// A symbolic link at `path` to `target`, a path under the root.
    fn link_inside(&self, path: &str, target: &str) -> Result<(), String>;

    /// A `.java` file in `dir` whose name is not UTF-8, or the platform's refusal of the name
    /// ([`NonUtf8Name`]).
    fn non_utf8_java(&self, dir: &str) -> Result<NonUtf8Name, String>;

    /// Makes the directory `dir` unreadable (no effect for a superuser on a real filesystem).
    fn unreadable(&self, dir: &str) -> Result<(), String>;
}

/// Makes fresh fixtures.
pub trait Factory {
    /// The fixture it makes.
    type Fixture: Fixture;

    /// A fresh, empty tree whose watches queue at most `hint_capacity` paths.
    fn fixture(&self, hint_capacity: usize) -> Result<Self::Fixture, String>;
}

/// A case the implementation failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    /// The case's name.
    pub case: &'static str,
    /// What was wrong.
    pub detail: String,
}

/// The hint queue capacity of every case but the overflow one.
const ROOMY: usize = 1024;

/// How a hint case takes its hints: each runs once each way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Take {
    /// [`Hints::try_next`], the blocking take.
    Blocking,
    /// [`Hints::next_ready`], the async take the view service uses.
    Ready,
}

/// A case, and whether it reads a watch (then it runs once per [`Take`]).
enum Run<F> {
    Plain(fn(&F, Duration) -> Result<(), String>),
    Hints(fn(&F, Duration, Take) -> Result<(), String>),
}

/// Runs every case with [`HINT_DEADLINE`]; an empty list is a pass. After the first failure of a
/// case that reads a watch, the later ones wait only [`AFTER_A_FAILURE`], and their details say so.
pub fn check<F: Factory>(factory: &F) -> Vec<Violation> {
    check_waiting(factory, HINT_DEADLINE, AFTER_A_FAILURE)
}

/// Runs every case, waiting at most `hint_deadline` for each awaited hint.
pub fn check_with<F: Factory>(factory: &F, hint_deadline: Duration) -> Vec<Violation> {
    check_waiting(factory, hint_deadline, hint_deadline)
}

/// Runs every case, waiting at most `hint_deadline` for each awaited hint until a case that reads
/// a watch fails, and `after_a_failure` from then on.
///
/// Pinned by: `tests::should_wait_the_whole_deadline_once_when_every_watch_is_deaf`.
fn check_waiting<F: Factory>(
    factory: &F,
    mut hint_deadline: Duration,
    after_a_failure: Duration,
) -> Vec<Violation> {
    let whole_deadline = hint_deadline;
    let cases: [(&'static str, Run<F>); 39] = [
        ("lists_java_files_once", Run::Plain(lists_java_files_once)),
        (
            "counts_other_jvm_sources",
            Run::Plain(counts_other_jvm_sources),
        ),
        ("lists_every_config", Run::Plain(lists_every_config)),
        (
            "reads_what_is_above_the_root",
            Run::Plain(reads_what_is_above_the_root),
        ),
        ("lists_with_stat", Run::Plain(lists_with_stat)),
        ("skips_nested_worktree", Run::Plain(skips_nested_worktree)),
        (
            "skips_nested_repository",
            Run::Plain(skips_nested_repository),
        ),
        ("skips_agent_worktrees", Run::Plain(skips_agent_worktrees)),
        ("skips_build_output", Run::Plain(skips_build_output)),
        ("honours_gitignore", Run::Plain(honours_gitignore)),
        (
            "honours_gitignore_without_case",
            Run::Plain(honours_gitignore_without_case),
        ),
        (
            "honours_gitignore_by_the_composed_name",
            Run::Plain(honours_gitignore_by_the_composed_name),
        ),
        ("never_follows_a_link", Run::Plain(never_follows_a_link)),
        (
            "reports_a_non_utf8_name",
            Run::Plain(reports_a_non_utf8_name),
        ),
        (
            "reports_an_unreadable_directory",
            Run::Plain(reports_an_unreadable_directory),
        ),
        ("refuses_a_bad_root", Run::Plain(refuses_a_bad_root)),
        ("stat_reflects_writes", Run::Plain(stat_reflects_writes)),
        ("read_bounded", Run::Plain(read_bounded)),
        (
            "read_refuses_what_is_not_a_file",
            Run::Plain(read_refuses_what_is_not_a_file),
        ),
        (
            "prefetch_is_only_a_hint",
            Run::Plain(prefetch_is_only_a_hint),
        ),
        (
            "misses_no_file_that_may_write_a_name",
            Run::Plain(misses_no_file_that_may_write_a_name),
        ),
        ("watch_hints_a_write", Run::Hints(watch_hints_a_write)),
        (
            "watch_tells_of_a_file_no_view_reads",
            Run::Hints(watch_tells_of_a_file_no_view_reads),
        ),
        (
            "watch_reports_queue_full",
            Run::Hints(watch_reports_queue_full),
        ),
        (
            "watch_leaves_out_agent_worktrees",
            Run::Hints(watch_leaves_out_agent_worktrees),
        ),
        (
            "watch_hints_a_dotted_directory_move",
            Run::Hints(watch_hints_a_dotted_directory_move),
        ),
        (
            "watch_hints_a_directory_made_a_repository",
            Run::Hints(watch_hints_a_directory_made_a_repository),
        ),
        (
            "watch_hears_what_it_covers",
            Run::Hints(watch_hears_what_it_covers),
        ),
        ("stats_a_batch", Run::Plain(stats_a_batch)),
        (
            "reaches_nothing_through_a_link",
            Run::Plain(reaches_nothing_through_a_link),
        ),
        (
            "tells_a_root_from_the_next_at_its_path",
            Run::Plain(tells_a_root_from_the_next_at_its_path),
        ),
        (
            "lists_the_directories_it_reads",
            Run::Plain(lists_the_directories_it_reads),
        ),
        (
            "takes_no_rule_from_a_linked_gitignore",
            Run::Plain(takes_no_rule_from_a_linked_gitignore),
        ),
        (
            "watch_hints_a_new_dotted_directory",
            Run::Hints(watch_hints_a_new_dotted_directory),
        ),
        (
            "watch_watches_a_new_directory_before_its_hint",
            Run::Hints(watch_watches_a_new_directory_before_its_hint),
        ),
        (
            "reports_a_local_filesystem",
            Run::Plain(reports_a_local_filesystem),
        ),
        (
            "cookie_follows_earlier_changes",
            Run::Hints(cookie_follows_earlier_changes),
        ),
        (
            "writes_no_cookie_without_a_git_entry",
            Run::Plain(writes_no_cookie_without_a_git_entry),
        ),
        (
            "cookie_follows_earlier_changes_when_settled",
            Run::Hints(cookie_follows_earlier_changes_when_settled),
        ),
    ];
    cases
        .into_iter()
        .filter_map(|(case, run)| {
            let failed = match run {
                Run::Plain(run) => run(factory, hint_deadline).err(),
                Run::Hints(run) => {
                    let failures: Vec<String> = [Take::Blocking, Take::Ready]
                        .into_iter()
                        .filter_map(|take| {
                            let detail = run(factory, hint_deadline, take).err()?;
                            let short = if hint_deadline < whole_deadline {
                                " (a short wait after an earlier failure: possibly false)"
                            } else {
                                ""
                            };
                            hint_deadline = after_a_failure;
                            Some(format!("{take:?}: {detail}{short}"))
                        })
                        .collect();
                    (!failures.is_empty()).then(|| failures.join("; "))
                }
            };
            failed.map(|detail| Violation { case, detail })
        })
        .collect()
}

fn rel(path: &str) -> Result<RelPath, String> {
    RelPath::new(path).map_err(|e| format!("{path:?}: {e}"))
}

fn list(fixture: &impl Fixture, mode: ListMode) -> Result<Listing, String> {
    block_on(fixture.tree().list(fixture.root(), mode)).map_err(|e| format!("list failed: {e}"))
}

fn paths(listing: &Listing) -> Vec<&str> {
    listing.files.iter().map(|f| f.path.as_str()).collect()
}

fn skipped(listing: &Listing) -> Vec<(&str, Exclusion)> {
    listing
        .skipped
        .iter()
        .map(|Skipped { path, why }| (path.as_str(), *why))
        .collect()
}

fn expect_files(listing: &Listing, want: &[&str]) -> Result<(), String> {
    let got = paths(listing);
    if got != want {
        return Err(format!("listed {got:?}, want {want:?}"));
    }
    if !listing.is_complete() {
        return Err(format!("unexpected gaps: {:?}", listing.unlisted));
    }
    Ok(())
}

fn expect_skipped(listing: &Listing, want: &[(&str, Exclusion)]) -> Result<(), String> {
    let got = skipped(listing);
    if got != want {
        return Err(format!("skipped {got:?}, want {want:?}"));
    }
    Ok(())
}

fn lists_java_files_once<F: Factory>(factory: &F, _: Duration) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    fx.write("a/A.java", b"class A {}")?;
    fx.write("a/b/B.java", b"class B {}")?;
    fx.write("C.java", b"class C {}")?;
    fx.write("a/notes.txt", b"not java")?;
    fx.write("a/D.javax", b"not java")?;
    fx.write("a/.java", b"class Nameless {}")?;
    let listing = list(&fx, ListMode::Paths)?;
    expect_files(&listing, &["C.java", "a/.java", "a/A.java", "a/b/B.java"])?;
    if listing.files.iter().any(|f| f.stat.is_some()) {
        return Err("a Paths listing carried a stat".to_owned());
    }
    expect_skipped(&listing, &[])
}

/// Other JVM languages' sources and build scripts are counted under the `.java` files' exclusion
/// rules, and never listed as files (IDX-16).
fn counts_other_jvm_sources<F: Factory>(factory: &F, _: Duration) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    fx.write("build.gradle", b"")?;
    fx.write("src/main/java/a/A.java", b"class A {}")?;
    fx.write("src/main/kotlin/a/Ledger.kt", b"fun f() {}")?;
    fx.write("src/test/groovy/a/Spec.groovy", b"class Spec {}")?;
    fx.write("web/index.JSP", b"<% %>")?;
    fx.write("web/.kt", b"fun n() {}")?;
    fx.write(".gradle/8.0/state.bin", b"a directory, not a script")?;
    fx.write("notes.txt", b"not a source")?;
    fx.write("build/generated/G.kt", b"fun g() {}")?;
    fx.write(".gitignore", b"gen/\n")?;
    fx.write("gen/H.kt", b"fun h() {}")?;
    fx.write("linked/.git", b"gitdir: /elsewhere/.git/worktrees/linked\n")?;
    fx.write("linked/W.kt", b"fun w() {}")?;
    let listing = list(&fx, ListMode::Paths)?;
    expect_files(&listing, &["src/main/java/a/A.java"])?;
    let other: Vec<&str> = listing.other.iter().map(|f| f.path.as_str()).collect();
    let want = [
        "build.gradle",
        "src/main/kotlin/a/Ledger.kt",
        "src/test/groovy/a/Spec.groovy",
        "web/.kt",
        "web/index.JSP",
    ];
    if other != want || listing.other_count != 5 {
        return Err(format!(
            "counted {other:?} ({} in all), want {want:?}",
            listing.other_count
        ));
    }
    // Stat'ed as a `.java` file is, by the same read of the disk a later stat is held against (IDX-34).
    let stated = list(&fx, ListMode::PathsAndStat)?;
    for file in &stated.other {
        let now = block_on(fx.tree().stat(fx.root(), &file.path)).map_err(|e| e.to_string())?;
        if file.stat != Some(now) {
            return Err(format!(
                "listed {:?} with {:?}, not {now:?}",
                file.path, file.stat
            ));
        }
    }
    if listing.other.iter().any(|f| f.stat.is_some()) || stated.other.len() != 5 {
        return Err("the stats of other languages' files do not follow the mode".to_owned());
    }
    Ok(())
}

/// A `lombok.config` is listed whether Git ignores it or not, since Lombok reads it (IDX-68), but for one that a rule
/// keeps out with its directory; one that is a link is named and not followed, as a Gradle settings file is (PREC-23).
fn lists_every_config<F: Factory>(factory: &F, _: Duration) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    fx.write("a/A.java", b"class A {}")?;
    fx.write(".gitignore", b"lombok.config\ngen/\n")?;
    fx.write("lombok.config", b"")?;
    fx.write("a/Lombok.Config", b"")?;
    fx.write("b/my-lombok.config", b"")?;
    fx.write("gen/lombok.config", b"")?;
    fx.link_inside("b/lombok.config", "lombok.config")?;
    fx.link_inside("b/settings.gradle", "a/A.java")?;
    let listing = list(&fx, ListMode::Paths)?;
    expect_files(&listing, &["a/A.java"])?;
    let other: Vec<&str> = listing.other.iter().map(|f| f.path.as_str()).collect();
    if other != ["a/Lombok.Config", "lombok.config"] {
        return Err(format!("listed the configs {other:?}"));
    }
    let links = ["b/lombok.config", "b/settings.gradle"].map(|path| (path, Exclusion::Symlink));
    expect_skipped(&listing, &links)
}

/// A file above the root is read in each directory, the nearest first, and one that cannot be read whole, or that is a link,
/// is said to be there. The root's own is not among them.
fn reads_what_is_above_the_root<F: Factory>(factory: &F, _: Duration) -> Result<(), String> {
    const NAME: &str = "lombok.config";
    let fx = factory.fixture(ROOMY)?;
    fx.write("a/b/c/lombok.config", b"own")?;
    fx.write("a/lombok.config", b"12345")?;
    fx.write("d/e/E.java", b"class E {}")?;
    fx.write("lombok.config", b"1234")?;
    fx.link_inside("d/lombok.config", "lombok.config")?;
    let whole = |text: &str| Some(text.as_bytes().to_vec());
    let cases = [
        ("a/b/c", 4, [None, whole("1234")]),
        ("a/b/c", 5, [whole("12345"), whole("1234")]),
        ("d/e", 5, [None, whole("1234")]),
    ];
    for (dir, limit, want) in cases {
        let root = fx.root().join(&rel(dir)?).map_err(|e| e.to_string())?;
        let found = block_on(fx.tree().read_above(&root, NAME, limit));
        let look = fx.tree().look_above(&root, NAME, limit);
        if look() != found {
            return Err(format!("above {dir}, looked at here: not {found:?}"));
        }
        // A real fixture has directories above it.
        if !found.as_ref().is_ok_and(|found| found.starts_with(&want)) {
            return Err(format!(
                "above {dir}, to {limit} bytes: {found:?}, want {want:?}"
            ));
        }
    }
    Ok(())
}

fn lists_with_stat<F: Factory>(factory: &F, _: Duration) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    fx.write("A.java", b"12345")?;
    fx.write("p/B.java", b"123")?;
    let listing = list(&fx, ListMode::PathsAndStat)?;
    expect_files(&listing, &["A.java", "p/B.java"])?;
    let sizes: Vec<Option<u64>> = listing
        .files
        .iter()
        .map(|f| f.stat.map(|s| s.size))
        .collect();
    if sizes != [Some(5), Some(3)] {
        return Err(format!("sizes {sizes:?}, want [Some(5), Some(3)]"));
    }
    let a = block_on(fx.tree().stat(fx.root(), &rel("A.java")?)).map_err(|e| e.to_string())?;
    if listing.files.first().and_then(|f| f.stat) != Some(a) {
        return Err(format!("listed stat differs from stat(): {a:?}"));
    }
    Ok(())
}

fn skips_nested_worktree<F: Factory>(factory: &F, _: Duration) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    fx.write("main/M.java", b"class M {}")?;
    fx.write("linked/.git", b"gitdir: /elsewhere/.git/worktrees/linked\n")?;
    fx.write("linked/src/W.java", b"class W {}")?;
    let listing = list(&fx, ListMode::Paths)?;
    expect_files(&listing, &["main/M.java"])?;
    expect_skipped(&listing, &[("linked", Exclusion::NestedWorktree)])
}

fn skips_nested_repository<F: Factory>(factory: &F, _: Duration) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    fx.write("M.java", b"class M {}")?;
    fx.mkdir("vendor/lib/.git")?;
    fx.write("vendor/lib/R.java", b"class R {}")?;
    fx.write("vendor/V.java", b"class V {}")?;
    let listing = list(&fx, ListMode::Paths)?;
    expect_files(&listing, &["M.java", "vendor/V.java"])?;
    expect_skipped(&listing, &[("vendor/lib", Exclusion::NestedRepository)])
}

fn skips_agent_worktrees<F: Factory>(factory: &F, _: Duration) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    fx.write(".claude/worktrees/agent-a/src/A.java", b"class A {}")?;
    fx.write(".claude/notes/N.java", b"class N {}")?;
    fx.write("docs/worktrees/D.java", b"class D {}")?;
    let listing = list(&fx, ListMode::Paths)?;
    expect_files(&listing, &[".claude/notes/N.java", "docs/worktrees/D.java"])?;
    expect_skipped(
        &listing,
        &[(".claude/worktrees", Exclusion::AgentWorktrees)],
    )
}

fn skips_build_output<F: Factory>(factory: &F, _: Duration) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    fx.write("build.gradle", b"")?;
    fx.write("build/generated/G.java", b"class G {}")?;
    fx.write(".gradle/cache/C.java", b"class C {}")?;
    fx.write("lib/pom.xml", b"<project/>")?;
    fx.write("lib/target/T.java", b"class T {}")?;
    fx.write("src/main/java/org/x/build/B.java", b"class B {}")?;
    fx.write("tools/out/O.java", b"class O {}")?;
    let listing = list(&fx, ListMode::Paths)?;
    expect_files(
        &listing,
        &["src/main/java/org/x/build/B.java", "tools/out/O.java"],
    )?;
    expect_skipped(
        &listing,
        &[
            (".gradle", Exclusion::BuildOutput),
            ("build", Exclusion::BuildOutput),
            ("lib/target", Exclusion::BuildOutput),
        ],
    )
}

fn honours_gitignore<F: Factory>(factory: &F, _: Duration) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    fx.write(".gitignore", b"generated/\nSkip.java\n")?;
    fx.write("generated/G.java", b"class G {}")?;
    fx.write("a/generated/H.java", b"class H {}")?;
    fx.write("a/Skip.java", b"class Skip {}")?;
    fx.write("a/Keep.java", b"class Keep {}")?;
    fx.write("b/.gitignore", b"Local.java\n")?;
    fx.write("b/Local.java", b"class Local {}")?;
    fx.write("c/Local.java", b"class Local {}")?;
    let listing = list(&fx, ListMode::Paths)?;
    expect_files(&listing, &["a/Keep.java", "c/Local.java"])
}

fn honours_gitignore_without_case<F: Factory>(factory: &F, _: Duration) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    fx.write(".gitignore", b"build/\nskip.java\n")?;
    fx.write("Build/B.java", b"class B {}")?;
    fx.write("a/Skip.java", b"class Skip {}")?;
    fx.write("a/Keep.java", b"class Keep {}")?;
    for (case, want) in [
        (
            NameCase::Exact,
            &["Build/B.java", "a/Keep.java", "a/Skip.java"][..],
        ),
        (NameCase::Ignored, &["a/Keep.java"]),
    ] {
        let listing = block_on(
            fx.tree()
                .list_matching(fx.root(), ListMode::Paths, case.into()),
        );
        let listing = listing.map_err(|e| format!("list failed: {e}"))?;
        expect_files(&listing, want).map_err(|e| format!("{case:?}: {e}"))?;
        if listing.unlisted_count != 0 {
            return Err(format!("{case:?}: a gap: {:?}", listing.unlisted));
        }
    }
    Ok(())
}

/// A Mac's Git composes each name before a rule sees it, and no rule (IDX-46). The files are listed as the
/// disk has them. Where a composed name is not known, no rule hides it or what is below it, and each file so
/// listed is a gap: a directory without one is none.
fn honours_gitignore_by_the_composed_name<F: Factory>(
    factory: &F,
    _: Duration,
) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    fx.write(
        ".gitignore",
        "\u{e9}t\u{e9}/\n\u{c9}.java\nA\u{301}.java\n".as_bytes(),
    )?;
    fx.write("e\u{301}te\u{301}/B.java", b"class B {}")?;
    fx.write("a/E\u{301}.java", b"class E {}")?;
    fx.write("a/A\u{301}.java", b"class A {}")?;
    fx.write("a/Keep.java", b"class Keep {}")?;
    let compared = |form| {
        let names = NameRules {
            form,
            ..NameRules::BYTES
        };
        let listing = block_on(fx.tree().list_matching(fx.root(), ListMode::Paths, names));
        listing.map_err(|e| format!("list failed: {e}"))
    };
    let shown = |listing: &Listing, want: &[&str], gaps: u64| {
        let got = paths(listing);
        if got != want || listing.unlisted_count != gaps {
            let found = &listing.unlisted;
            return Err(format!(
                "listed {got:?} with {found:?}, want {want:?} and {gaps} gaps"
            ));
        }
        Ok(())
    };
    let as_is = ["a/E\u{301}.java", "a/Keep.java", "e\u{301}te\u{301}/B.java"];
    shown(&compared(NameForm::AsIs)?, &as_is, 0)?;
    let composed = ["a/A\u{301}.java", "a/Keep.java"];
    shown(&compared(NameForm::Composed)?, &composed, 0)?;
    // The ohm sign: Unicode's composed form has a Greek letter in its place, macOS's leaves it.
    fx.write("a/\u{2126}.java", b"class Ohm {}")?;
    fx.write("b/.gitignore", b"*.java\n")?;
    fx.write("b/\u{2126}.java", b"class Ohm {}")?;
    fx.write("b/\u{2126}/c/C.java", b"class C {}")?;
    fx.write("b/\u{2126}/c/.gitignore", b"C.java\n")?;
    fx.write("d/\u{2126}/c/notes.txt", b"")?;
    let unsure = compared(NameForm::Composed)?;
    let with_both = [
        "a/A\u{301}.java",
        "a/Keep.java",
        "a/\u{2126}.java",
        "b/\u{2126}.java",
        "b/\u{2126}/c/C.java",
    ];
    shown(&unsure, &with_both, 3)?;
    if unsure.unsure_count != 3 {
        return Err(format!("{} of 3 gaps last", unsure.unsure_count));
    }
    if unsure
        .unlisted
        .iter()
        .any(|gap| gap.why != UnlistedReason::UnsureSpelling)
    {
        return Err(format!("another gap: {:?}", unsure.unlisted));
    }
    Ok(())
}

fn never_follows_a_link<F: Factory>(factory: &F, _: Duration) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    fx.write("a/A.java", b"class A {}")?;
    fx.link_outside("escape")?;
    fx.link_inside("alias", "a")?;
    fx.link_inside("Alias.java", "a/A.java")?;
    fx.write("readme.txt", b"text")?;
    fx.link_inside("readme-link", "readme.txt")?;
    let listing = list(&fx, ListMode::Paths)?;
    expect_files(&listing, &["a/A.java"])?;
    expect_skipped(
        &listing,
        &[
            ("Alias.java", Exclusion::Symlink),
            ("alias", Exclusion::Symlink),
            ("escape", Exclusion::Symlink),
        ],
    )
}

fn reports_a_non_utf8_name<F: Factory>(factory: &F, _: Duration) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    fx.write("a/A.java", b"class A {}")?;
    let names = non_utf8_names(fx.non_utf8_java("a")?)?;
    let listing = list(&fx, ListMode::Paths)?;
    let gaps: Vec<(Option<&str>, UnlistedReason)> = listing
        .unlisted
        .iter()
        .map(|u| (u.path.as_ref().map(RelPath::as_str), u.why))
        .collect();
    let want: &[(Option<&str>, UnlistedReason)] = if names == 0 {
        &[]
    } else {
        &[(Some("a"), UnlistedReason::NonUtf8Name)]
    };
    if paths(&listing) != ["a/A.java"] || gaps != want || listing.unlisted_count != names {
        return Err(format!(
            "listed {:?} with gaps {gaps:?}, want a/A.java and the gaps {want:?}",
            paths(&listing)
        ));
    }
    Ok(())
}

/// A superuser reads a `chmod 000` directory, so the file may be listed; what must never happen
/// is that it is neither listed nor reported.
fn reports_an_unreadable_directory<F: Factory>(factory: &F, _: Duration) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    fx.write("open/O.java", b"class O {}")?;
    fx.write("locked/L.java", b"class L {}")?;
    fx.unreadable("locked")?;
    let listing = list(&fx, ListMode::Paths)?;
    let listed = paths(&listing).contains(&"locked/L.java");
    let reported = listing.unlisted.iter().any(|u| {
        u.why == UnlistedReason::Unreadable
            && u.path.as_ref().map(RelPath::as_str) == Some("locked")
    });
    if !paths(&listing).contains(&"open/O.java") || listed == reported {
        return Err(format!(
            "listed {:?}, gaps {:?}: locked/L.java must be listed or its directory reported, \
             not both, not neither",
            paths(&listing),
            listing.unlisted
        ));
    }
    if reported == listing.is_complete() {
        return Err("is_complete() disagrees with the gaps".to_owned());
    }
    Ok(())
}

fn refuses_a_bad_root<F: Factory>(factory: &F, _: Duration) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    fx.write("file.txt", b"text")?;
    let missing = fx
        .root()
        .join(&rel("missing")?)
        .map_err(|e| e.to_string())?;
    let file = fx
        .root()
        .join(&rel("file.txt")?)
        .map_err(|e| e.to_string())?;
    let got = [
        block_on(fx.tree().list(&missing, ListMode::Paths)).err(),
        block_on(fx.tree().list(&file, ListMode::Paths)).err(),
        block_on(fx.tree().watch(&missing)).err(),
        block_on(fx.tree().stat(&missing, &rel("A.java")?)).err(),
    ];
    let want = [
        Some(SourceTreeError::RootNotFound),
        Some(SourceTreeError::RootNotADirectory),
        Some(SourceTreeError::RootNotFound),
        Some(SourceTreeError::RootNotFound),
    ];
    if got != want {
        return Err(format!("refusals {got:?}, want {want:?}"));
    }
    Ok(())
}

fn stat_reflects_writes<F: Factory>(factory: &F, _: Duration) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    let path = rel("p/A.java")?;
    let stat = |fx: &F::Fixture| block_on(fx.tree().stat(fx.root(), &path));
    fx.write("p/A.java", b"x")?;
    let first = stat(&fx).map_err(|e| format!("first stat: {e}"))?;
    fx.write("p/A.java", b"xyz")?;
    let second = stat(&fx).map_err(|e| format!("second stat: {e}"))?;
    fx.remove("p/A.java")?;
    let gone = stat(&fx);
    let dir = block_on(fx.tree().stat(fx.root(), &rel("p")?));
    if first.size != 1 || second.size != 3 {
        return Err(format!(
            "sizes {} then {}, want 1 then 3",
            first.size, second.size
        ));
    }
    if second.mtime < first.mtime {
        return Err(format!("mtime went back: {first:?} then {second:?}"));
    }
    if gone != Err(SourceTreeError::NotFound) || dir != Err(SourceTreeError::NotAFile) {
        return Err(format!("after removal {gone:?}, of a directory {dir:?}"));
    }
    Ok(())
}

fn read_bounded<F: Factory>(factory: &F, _: Duration) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    let body: Vec<u8> = (0..100_u8).collect();
    fx.write("A.java", &body)?;
    let path = rel("A.java")?;
    let read = |limit| {
        block_on(fx.tree().read(fx.root(), &path, limit))
            .map(|r| (r.bytes, r.truncated))
            .map_err(|e| format!("read with limit {limit}: {e}"))
    };
    let cut = read(10)?;
    let exact = read(100)?;
    let roomy = read(1000)?;
    let none = read(0)?;
    let want_cut = (body.get(..10).unwrap_or_default().to_vec(), true);
    if cut != want_cut || exact != (body.clone(), false) || roomy != (body, false) {
        return Err(format!(
            "limit 10 gave {cut:?}, 100 {exact:?}, 1000 {roomy:?}"
        ));
    }
    if none != (Vec::new(), true) {
        return Err(format!("limit 0 gave {none:?}, want no bytes, truncated"));
    }
    Ok(())
}

fn read_refuses_what_is_not_a_file<F: Factory>(factory: &F, _: Duration) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    fx.mkdir("dir")?;
    let got = [
        block_on(fx.tree().read(fx.root(), &rel("dir")?, 10)).err(),
        block_on(fx.tree().read(fx.root(), &rel("missing.java")?, 10)).err(),
    ];
    let want = [
        Some(SourceTreeError::NotAFile),
        Some(SourceTreeError::NotFound),
    ];
    if got != want {
        return Err(format!("refusals {got:?}, want {want:?}"));
    }
    Ok(())
}

/// A prefetch (IDX-19) changes nothing a stat, a read or a listing shows, and passes over what is
/// missing or not a regular file.
fn prefetch_is_only_a_hint<F: Factory>(factory: &F, _: Duration) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    fx.write("p/A.java", b"class A {}")?;
    fx.write("B.java", b"class B {}")?;
    fx.mkdir("dir")?;
    let a = rel("p/A.java")?;
    let before = block_on(fx.tree().stat(fx.root(), &a)).map_err(|e| format!("stat: {e}"))?;
    let listed = list(&fx, ListMode::PathsAndStat)?;
    let asked = [
        a.clone(),
        rel("missing.java")?,
        rel("dir")?,
        rel("B.java")?,
        a.clone(),
    ];
    block_on(fx.tree().prefetch(fx.root(), &asked, ROOMY));
    let after = block_on(fx.tree().stat(fx.root(), &a)).map_err(|e| format!("stat: {e}"))?;
    let read = block_on(fx.tree().read(fx.root(), &a, ROOMY)).map_err(|e| format!("read: {e}"))?;
    let missing = block_on(fx.tree().stat(fx.root(), &rel("missing.java")?));
    let relisted = list(&fx, ListMode::PathsAndStat)?;
    if after != before || read.bytes != b"class A {}" || read.truncated {
        return Err(format!(
            "after a prefetch: stat {after:?} (was {before:?}), read {read:?}"
        ));
    }
    if missing != Err(SourceTreeError::NotFound) || relisted.files != listed.files {
        return Err(format!(
            "after a prefetch: missing.java {missing:?}, listing {:?} (was {:?})",
            relisted.files, listed.files
        ));
    }
    Ok(())
}

/// A look for a name (LSP-09) passes over no file that may write it, those it cannot tell of included.
/// What it leaves out besides is the implementation's: the default leaves out nothing.
fn misses_no_file_that_may_write_a_name<F: Factory>(
    factory: &F,
    _: Duration,
) -> Result<(), String> {
    const LIMIT: usize = 64;
    let long = format!("class Long {{}}{}Money", " ".repeat(LIMIT));
    let files: [(&str, &[u8]); 5] = [
        ("Money.java", b"class Money {}"),
        ("Uses.java", b"class Uses { int a = Money.s; }"),
        ("End.java", b"class End {} // Money"),
        ("Escaped.java", b"class Escaped { Mon\\u0065y m; }"),
        ("Long.java", long.as_bytes()),
    ];
    let fx = factory.fixture(ROOMY)?;
    let mut asked = vec![rel("Missing.java")?];
    for (path, bytes) in files {
        fx.write(path, bytes)?;
        asked.push(rel(path)?);
    }
    let got = block_on(
        fx.tree()
            .may_write(fx.root(), asked.clone(), "Money", LIMIT),
    );
    if got != vec![true; asked.len()] {
        return Err(format!("`Money` may be in each of {asked:?}: {got:?}"));
    }
    Ok(())
}

/// Takes hints until `stop` says so or the deadline passes; returns every hint taken.
fn hints_until(
    watch: &mut impl Hints,
    take: Take,
    deadline: Duration,
    reason: &str,
    mut stop: impl FnMut(&Hint) -> bool,
) -> (Vec<Hint>, bool) {
    let mut seen = Vec::new();
    let waited = wait_until(deadline, reason, || {
        while let Some(hint) = match take {
            Take::Blocking => watch.try_next(),
            Take::Ready => block_on(watch.next_ready()),
        } {
            let done = stop(&hint);
            seen.push(hint);
            if done {
                return true;
            }
        }
        false
    });
    (seen, waited.is_ok())
}

/// A write and a removal are each hinted, or covered by a rescan taken after them; never neither.
/// A rescan already waiting when the change is made (FSEvents' event on the root) folds the path
/// into it, and the path is then never hinted on its own.
fn watch_hints_a_write<F: Factory>(
    factory: &F,
    deadline: Duration,
    take: Take,
) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    fx.write("w/Old.java", b"class Old {}")?;
    let mut watch = block_on(fx.tree().watch(fx.root())).map_err(|e| format!("watch: {e}"))?;
    fx.write("w/A.java", b"class A {}")?;
    let (seen, ok) = hints_until(
        &mut watch,
        take,
        deadline,
        "a hint for w/A.java or a rescan",
        |h| names_or_rescans(h, "w/A.java"),
    );
    if !ok {
        return Err(format!(
            "no hint for a write to w/A.java and no rescan; saw {seen:?}"
        ));
    }
    fx.remove("w/Old.java")?;
    let (seen, ok) = hints_until(
        &mut watch,
        take,
        deadline,
        "a hint for w/Old.java or a rescan",
        |h| names_or_rescans(h, "w/Old.java"),
    );
    if !ok {
        return Err(format!(
            "no hint for removing w/Old.java and no rescan; saw {seen:?}"
        ));
    }
    Ok(())
}

/// A write, and a removal, of a file that no view lists: told as one beside the view, or by its path, or covered by a rescan,
/// and before a later change of a file that a view does list.
fn watch_tells_of_a_file_no_view_reads<F: Factory>(
    factory: &F,
    deadline: Duration,
    take: Take,
) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    fx.write("w/Old.txt", b"old")?;
    let mut watch = block_on(fx.tree().watch(fx.root())).map_err(|e| format!("watch: {e}"))?;
    for (path, then) in [("w/new.txt", "w/A.java"), ("w/Old.txt", "w/B.java")] {
        if path == "w/Old.txt" {
            fx.remove(path)?;
        } else {
            fx.write(path, b"new")?;
        }
        fx.write(then, b"class A {}")?;
        let mut told = false;
        let (seen, ok) = hints_until(&mut watch, take, deadline, "a later change's hint", |h| {
            told |= match h {
                Hint::Beside(beside) => beside.paths.iter().any(|p| p.as_str() == path),
                hint => names_or_rescans(hint, path),
            };
            names_or_rescans(h, then)
        });
        if !(ok && told) {
            return Err(format!(
                "nothing told of {path} before {then}; saw {seen:?}"
            ));
        }
    }
    Ok(())
}

/// More paths change than the hint queue holds, and none is lost silently: each is hinted by name,
/// or a `QueueFull` rescan stands in for those that are not. A rescan for another reason (FSEvents'
/// event on the root) covers at most a queue's worth of them, since one more folded into it adds
/// `QueueFull`.
///
/// How many paths are named before the overflow is not bounded here: a backend's thread pushes
/// while the case takes, each take frees a slot, and a reader that keeps up may be handed every
/// path (`tests::Interleaved`). The bound on what waits at once is the queue's own
/// (`jfl_application::hints::tests::should_hold_exactly_its_capacity_of_paths_when_nothing_is_taken`,
/// and on the fake, which delivers inside the write,
/// `tests::should_replace_every_path_by_one_rescan_when_the_fake_overflows_before_a_take`).
///
/// The backend's overflow (inotify `IN_Q_OVERFLOW`) cannot be forced through the port; the
/// adapter's own tests force it (`jfl_adapter_fs::watch::tests`).
fn watch_reports_queue_full<F: Factory>(
    factory: &F,
    deadline: Duration,
    take: Take,
) -> Result<(), String> {
    let capacity = 4;
    let fx = factory.fixture(capacity)?;
    fx.mkdir("d")?;
    let mut watch = block_on(fx.tree().watch(fx.root())).map_err(|e| format!("watch: {e}"))?;
    let mut unnamed = BTreeSet::new();
    for n in 0..capacity.saturating_mul(4) {
        let path = format!("d/F{n}.java");
        fx.write(&path, b"class F {}")?;
        unnamed.insert(path);
    }
    let mut folded_at_most = 0_usize;
    let (seen, ok) = hints_until(
        &mut watch,
        take,
        deadline,
        "every path's hint or a QueueFull rescan",
        |h| match h {
            Hint::Rescan(r) if r.reasons.contains(RescanReason::QueueFull) => true,
            Hint::Rescan(_) => {
                folded_at_most = folded_at_most.saturating_add(capacity);
                unnamed.len() <= folded_at_most
            }
            Hint::Changed(path) => {
                unnamed.remove(path.as_str());
                unnamed.len() <= folded_at_most
            }
            Hint::Beside(_) => false,
        },
    );
    if !ok {
        return Err(format!(
            "{unnamed:?} changed past a queue of {capacity} with no hint and no QueueFull rescan; \
             saw {seen:?}"
        ));
    }
    Ok(())
}

fn watch_leaves_out_agent_worktrees<F: Factory>(
    factory: &F,
    deadline: Duration,
    take: Take,
) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    fx.mkdir(".claude/worktrees/agent/src")?;
    fx.mkdir("w")?;
    let mut watch = block_on(fx.tree().watch(fx.root())).map_err(|e| format!("watch: {e}"))?;
    fx.write(".claude/worktrees/agent/src/A.java", b"class A {}")?;
    fx.write("w/B.java", b"class B {}")?;
    // A rescan covers w/B.java: a recursive watch (FSEvents) may fold the path into one, for an
    // event on a path with no name under the root, such as the root itself.
    let (seen, ok) = hints_until(
        &mut watch,
        take,
        deadline,
        "a hint for w/B.java or a rescan",
        |h| names_or_rescans(h, "w/B.java"),
    );
    if !ok {
        return Err(format!("no hint for w/B.java and no rescan; saw {seen:?}"));
    }
    let leaked: Vec<&Hint> = seen
        .iter()
        .filter(|h| matches!(h, Hint::Changed(p) if p.as_str().starts_with(".claude/worktrees")))
        .collect();
    if !leaked.is_empty() {
        return Err(format!("hinted inside .claude/worktrees: {leaked:?}"));
    }
    Ok(())
}

/// `git init` in a directory changes only its `.git`, and makes its files another view's: the
/// directory is hinted (LSP-10).
fn watch_hints_a_directory_made_a_repository<F: Factory>(
    factory: &F,
    deadline: Duration,
    take: Take,
) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    fx.write("sub/X.java", b"class X {}")?;
    let mut watch = block_on(fx.tree().watch(fx.root())).map_err(|e| format!("watch: {e}"))?;
    fx.mkdir("sub/.git")?;
    let (seen, ok) = hints_until(
        &mut watch,
        take,
        deadline,
        "a hint for sub or a rescan",
        |h| names_or_rescans(h, "sub"),
    );
    if !ok {
        return Err(format!("no hint for sub and no rescan; saw {seen:?}"));
    }
    Ok(())
}

/// A directory the watch says it covers hints a write in it: an ordinary one, one made since, and a
/// build's output or a nested root if it is covered at all. The first two have to be covered, or
/// no answer would ever be complete (LSP-10).
fn watch_hears_what_it_covers<F: Factory>(
    factory: &F,
    deadline: Duration,
    take: Take,
) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    fx.write("pom.xml", b"<project/>")?;
    fx.write(".gitignore", b"ignored/\n")?;
    for dir in ["w", "ignored", "build/gen", "nested/.git", "gone/below"] {
        fx.mkdir(dir)?;
    }
    let mut watch = block_on(fx.tree().watch(fx.root())).map_err(|e| format!("watch: {e}"))?;
    // A directory made anew where one was: what the old one's coverage said is nothing of it.
    fx.remove("gone")?;
    fx.write("gone/.git", b"gitdir: /elsewhere")?;
    fx.mkdir("gone/below")?;
    fx.mkdir("new/deep")?;
    fx.write("w/Seen.java", b"class Seen {}")?;
    let (seen, ok) = hints_until(&mut watch, take, deadline, "a hint for w/Seen.java", |h| {
        names_or_rescans(h, "w/Seen.java")
    });
    if !ok {
        return Err(format!("no hint for w/Seen.java; saw {seen:?}"));
    }
    let dirs = [
        "w",
        "ignored",
        "new/deep",
        "build/gen",
        "nested",
        "gone/below",
    ];
    let asked = dirs.iter().map(|d| rel(d)).collect::<Result<Vec<_>, _>>()?;
    let uncovered = watch.uncovered(&asked);
    for (n, dir) in asked.iter().enumerate() {
        if uncovered.contains(dir) {
            if n < 3 {
                return Err(format!("{dir} is not covered: {uncovered:?}"));
            }
            continue;
        }
        let file = format!("{dir}/New.java");
        fx.write(&file, b"class New {}")?;
        let (seen, ok) = hints_until(&mut watch, take, deadline, "a hint in it", |h| {
            names_or_rescans(h, &file)
        });
        if !ok {
            return Err(format!(
                "{dir} is covered and {file} was not hinted; saw {seen:?}"
            ));
        }
    }
    Ok(())
}

/// Whatever is there is stat'ed, in the order asked: a file, a directory, a link itself where links
/// are kept, and nothing for what is missing.
fn stats_a_batch<F: Factory>(factory: &F, _: Duration) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    fx.write("d/A.java", b"class A {}")?;
    fx.link_inside("L.java", "d/A.java")?;
    fx.link_inside("Dangling.java", "d/Missing.java")?;
    fx.link_inside("Loop.java", "Loop.java")?;
    let names = [
        "d/A.java",
        "d",
        "L.java",
        "Dangling.java",
        "Loop.java",
        "d/None.java",
    ];
    let paths = names
        .iter()
        .map(|p| rel(p))
        .collect::<Result<Vec<_>, _>>()?;
    let file = block_on(fx.tree().stat(fx.root(), &rel("d/A.java")?)).map_err(|e| e.to_string())?;
    let mut found = Vec::new();
    for links in [Links::Keep, Links::Refuse] {
        let stats = block_on(fx.tree().stat_batch(fx.root(), paths.clone(), links));
        let stats: Vec<Option<FileStat>> = stats
            .into_iter()
            .collect::<Result<_, _>>()
            .map_err(|e| format!("{links:?}: {e}"))?;
        found.push(stats);
    }
    let there = |stats: &[Option<FileStat>]| stats.iter().map(Option::is_some).collect::<Vec<_>>();
    let is_file = |stats: &[Option<FileStat>], n: usize| stats.get(n) == Some(&Some(file));
    let [keep, refuse] = found.as_slice() else {
        return Err("two batches".to_owned());
    };
    if there(keep) != [true, true, true, true, true, false]
        || there(refuse) != [true, true, false, false, false, false]
    {
        return Err(format!("kept {keep:?}, refused {refuse:?}"));
    }
    if !is_file(keep, 0) || !is_file(refuse, 0) || is_file(keep, 2) {
        return Err(format!(
            "not the file's stat {file:?}: {keep:?}, {refuse:?}"
        ));
    }
    Ok(())
}

/// No read or stat goes through a link, at the file or at a directory above it, inside the root or
/// out of it, whoever named the path (IDX-39); a real file in the link's place is read.
fn reaches_nothing_through_a_link<F: Factory>(factory: &F, _: Duration) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    fx.write("d/e/A.java", b"class A {}")?;
    fx.mkdir("p")?;
    fx.link_inside("alias", "d")?;
    fx.link_inside("Alias.java", "d/e/A.java")?;
    fx.link_outside("p/escape")?;
    let links = [
        rel("alias/e/A.java")?,
        rel("Alias.java")?,
        rel("p/escape/Outside.java")?,
    ];
    let nothing = Some(SourceTreeError::NotFound);
    block_on(fx.tree().prefetch(fx.root(), &links, ROOMY));
    for path in &links {
        let read = block_on(fx.tree().read(fx.root(), path, ROOMY));
        let stat = block_on(fx.tree().stat(fx.root(), path));
        if read.as_ref().err() != nothing.as_ref() || stat.err() != nothing {
            return Err(format!("{path}: read {read:?}, stat {stat:?}"));
        }
    }
    let there = |links_as| {
        let stats = block_on(fx.tree().stat_batch(fx.root(), links.to_vec(), links_as));
        stats
            .into_iter()
            .map(|stat| stat.map(|stat| stat.is_some()))
            .collect::<Result<Vec<_>, _>>()
            .map_err(|e| format!("{links_as:?}: {e}"))
    };
    let (refused, kept) = (there(Links::Refuse)?, there(Links::Keep)?);
    if refused != [false; 3] || kept != [false, true, false] {
        return Err(format!("refused {refused:?}, kept {kept:?}"));
    }
    fx.remove("alias")?;
    fx.write("alias/e/A.java", b"class Real {}")?;
    let [real, ..] = &links;
    match block_on(fx.tree().read(fx.root(), real, ROOMY)) {
        Ok(read) if read.bytes == b"class Real {}" => Ok(()),
        read => Err(format!("a real file in the link's place: {read:?}")),
    }
}

/// A root is the same while it stands, whatever changes in it, and moved away and back; it is gone
/// once deleted, moved, made again at once (when its inode may be the old one), replaced by a link,
/// or left without its `.git`.
fn tells_a_root_from_the_next_at_its_path<F: Factory>(
    factory: &F,
    _: Duration,
) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    let make = || {
        fx.write("w/.git", b"gitdir: x")
            .and_then(|()| fx.write("w/A.java", b"class A {}"))
    };
    let root = fx.root().join(&rel("w")?).map_err(|e| format!("{e:?}"))?;
    let look = |when: &str| {
        let seen = block_on(fx.tree().root_seen(&root))
            .map_err(|e| format!("{when}: {e}, want an answer"))?;
        let both = block_on(fx.tree().roots_seen(vec![root.clone(), root.clone()]));
        if both == [Ok(seen), Ok(seen)] {
            Ok(seen)
        } else {
            Err(format!("{when}: together {both:?}, alone {seen:?}"))
        }
    };
    make()?;
    let was = look("made")?;
    let expect = |when: &str, want: RootFate| match was.fate(&look(when)?) {
        fate if fate == want => Ok(()),
        fate => Err(format!("{when}: {fate:?}, want {want:?}")),
    };
    fx.write("w/B.java", b"class B {}")?;
    fx.remove("w/A.java")?;
    expect("files changed", RootFate::Same)?;
    fx.rename("w", "elsewhere")?;
    expect("moved away", RootFate::Gone)?;
    fx.rename("elsewhere", "w")?;
    expect("moved back", RootFate::Same)?;
    fx.remove("w/.git")?;
    expect("its .git removed", RootFate::Gone)?;
    fx.remove("w")?;
    expect("deleted", RootFate::Gone)?;
    make()?;
    expect("made again", RootFate::Gone)?;
    fx.rename("w", "elsewhere")?;
    fx.link_inside("w", "elsewhere")?;
    expect("replaced by a link", RootFate::Gone)
}

/// Every directory read, an empty one too, and none the rules or an ignore file leave out.
fn lists_the_directories_it_reads<F: Factory>(factory: &F, _: Duration) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    fx.write("pom.xml", b"<project/>")?;
    fx.write(".gitignore", b"ignored/\n")?;
    fx.write("a/b/A.java", b"class A {}")?;
    for dir in [
        "empty",
        "ignored/x",
        "build/gen",
        "nested/.git",
        ".claude/worktrees/w",
    ] {
        fx.mkdir(dir)?;
    }
    let listing = list(&fx, ListMode::Paths)?;
    let dirs: Vec<&str> = listing.dirs.iter().map(RelPath::as_str).collect();
    if dirs != [".claude", "a", "a/b", "empty"] {
        return Err(format!("directories {dirs:?}"));
    }
    Ok(())
}

/// A `.gitignore` that is a link is named and hides nothing, as Git from 2.32 has it (IDX-41); every
/// other one beside it still does, the one that takes its place too.
fn takes_no_rule_from_a_linked_gitignore<F: Factory>(
    factory: &F,
    _: Duration,
) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    fx.write("rules.txt", b"Skip.java\nsub/\n")?;
    fx.write(".gitignore", b"gen/\n")?;
    fx.write("plain/.gitignore", b"Other.java\n")?;
    for path in [
        "gen/G.java",
        "linked/Skip.java",
        "linked/gen/G.java",
        "linked/sub/S.java",
        "plain/Other.java",
    ] {
        fx.write(path, b"class X {}")?;
    }
    fx.link_inside("linked/.gitignore", "rules.txt")?;
    let named = |listing: &Listing| {
        let linked = listing.linked_ignores.iter();
        linked
            .map(|path| path.as_str().to_owned())
            .collect::<Vec<_>>()
    };
    let listing = list(&fx, ListMode::Paths)?;
    if named(&listing) != ["linked/.gitignore"] || !listing.indirect_ignores.is_empty() {
        return Err(format!("linked ignore files {listing:?}"));
    }
    expect_files(&listing, &["linked/Skip.java", "linked/sub/S.java"])?;
    fx.remove("linked/.gitignore")?;
    fx.write("linked/.gitignore", b"Skip.java\n")?;
    let listing = list(&fx, ListMode::Paths)?;
    if !named(&listing).is_empty() {
        return Err(format!("no link left: {listing:?}"));
    }
    expect_files(&listing, &["linked/sub/S.java"])
}

/// Whether `hint` names `path` or asks for a rescan.
fn names_or_rescans(hint: &Hint, path: &str) -> bool {
    match hint {
        Hint::Changed(p) => p.as_str() == path,
        Hint::Rescan(_) => true,
        Hint::Beside(_) => false,
    }
}

/// A directory renamed with its files in it: inotify reports the rename on the directory only,
/// never on the files, so a hint must name the directory (either name) or ask for a rescan. A
/// dotted name (`java.base`, `org.eclipse.core`) is a directory like any other.
fn watch_hints_a_dotted_directory_move<F: Factory>(
    factory: &F,
    deadline: Duration,
    take: Take,
) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    fx.write("mod.a/src/A.java", b"class A {}")?;
    let mut watch = block_on(fx.tree().watch(fx.root())).map_err(|e| format!("watch: {e}"))?;
    fx.rename("mod.a", "mod.b")?;
    let (seen, ok) = hints_until(
        &mut watch,
        take,
        deadline,
        "a hint for mod.a or mod.b",
        |h| names_or_rescans(h, "mod.a") || names_or_rescans(h, "mod.b"),
    );
    if !ok {
        return Err(format!("no hint for renaming mod.a to mod.b; saw {seen:?}"));
    }
    Ok(())
}

/// A new directory with a dotted name, written into at once: its own hint is what makes the
/// consumer scan it, since the write may land before any watch on it exists.
fn watch_hints_a_new_dotted_directory<F: Factory>(
    factory: &F,
    deadline: Duration,
    take: Take,
) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    let mut watch = block_on(fx.tree().watch(fx.root())).map_err(|e| format!("watch: {e}"))?;
    fx.mkdir("x.y")?;
    fx.write("x.y/B.java", b"class B {}")?;
    let (seen, ok) = hints_until(&mut watch, take, deadline, "a hint for x.y", |h| {
        names_or_rescans(h, "x.y")
    });
    if !ok {
        return Err(format!("no hint for the new directory x.y; saw {seen:?}"));
    }
    Ok(())
}

/// Watch, then hint: once the hint for a new directory is taken, the directory is watched, so a
/// file written into it afterwards is hinted (the consumer scans the directory on its hint and
/// relies on the watch for what follows).
fn watch_watches_a_new_directory_before_its_hint<F: Factory>(
    factory: &F,
    deadline: Duration,
    take: Take,
) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    let mut watch = block_on(fx.tree().watch(fx.root())).map_err(|e| format!("watch: {e}"))?;
    for round in 0..20 {
        let dir = format!("n{round}");
        fx.mkdir(&format!("{dir}/deep"))?;
        let (seen, ok) = hints_until(
            &mut watch,
            take,
            deadline,
            "a hint for the new directory",
            |h| names_or_rescans(h, &dir),
        );
        if !ok {
            return Err(format!("no hint for the new directory {dir}; saw {seen:?}"));
        }
        let file = format!("{dir}/deep/C.java");
        fx.write(&file, b"class C {}")?;
        let (seen, ok) = hints_until(&mut watch, take, deadline, "a hint for the file", |h| {
            names_or_rescans(h, &file)
        });
        if !ok {
            return Err(format!(
                "{file}, written after {dir}'s hint was taken, was not hinted; saw {seen:?}"
            ));
        }
    }
    Ok(())
}

/// The fixture's root is on a local filesystem (the adapter's under `CARGO_TARGET_TMPDIR`), which
/// `filesystem` names as such, so a view there is watched; a root that does not exist is refused.
fn reports_a_local_filesystem<F: Factory>(factory: &F, _: Duration) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    let kind = block_on(fx.tree().filesystem(fx.root()));
    if kind != Ok(FsKind::Local) {
        return Err(format!(
            "the fixture root's filesystem: {kind:?}, not Local"
        ));
    }
    let missing = fx
        .root()
        .join(&rel("missing")?)
        .map_err(|e| e.to_string())?;
    if block_on(fx.tree().filesystem(&missing)).is_ok() {
        return Err("a root that does not exist was given a filesystem".to_owned());
    }
    Ok(())
}

/// A cookie (ADR 0037): written into the root, its hint comes through the watch after the hint of
/// every change made before it, or a rescan taken after it was written covers it; never neither,
/// and it leaves no file behind.
///
/// The rescan is a legitimate outcome, not a tolerated flake: a rescan already waiting when the
/// cookie is written (FSEvents' event on the root itself, an overflow, a watch error) folds the
/// cookie's events into it, as it folds every path, and the cookie is then never hinted on its
/// own. The view service takes such a rescan as a loss and the cookie as lost, so the answer is
/// incomplete, never wrong (`jfl-application`'s `tests/view_service.rs`,
/// `should_answer_incomplete_when_a_rescan_comes_in_place_of_the_cookie`). What stays forbidden
/// is a silent miss: no cookie hint and no rescan (`tests::DropsCookies`); that cookies come back
/// at all is [`cookie_follows_earlier_changes_when_settled`]'s.
fn cookie_follows_earlier_changes<F: Factory>(
    factory: &F,
    deadline: Duration,
    take: Take,
) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    fx.write(".git", b"gitdir: x")?;
    let mut watch = block_on(fx.tree().watch(fx.root())).map_err(|e| format!("watch: {e}"))?;
    fx.write("w/A.java", b"class A {}")?;
    let name = cookie_name("contract", 7, 0).ok_or("no cookie name")?;
    block_on(fx.tree().write_cookie(fx.root(), &name)).map_err(|e| format!("cookie: {e}"))?;
    let cookie = Hint::Changed(name.clone());
    let (seen, ok) = hints_until(
        &mut watch,
        take,
        deadline,
        "the cookie's hint or a rescan",
        |h| *h == cookie || matches!(h, Hint::Rescan(_)),
    );
    if !ok {
        return Err(format!(
            "no hint for the cookie and no rescan; saw {seen:?}"
        ));
    }
    let before = seen.iter().take(seen.len().saturating_sub(1));
    if seen.last() == Some(&cookie)
        && !before
            .clone()
            .any(|h| names_or_rescans(h, "w/A.java") || names_or_rescans(h, "w"))
    {
        return Err(format!(
            "the cookie's hint came before w/A.java's; saw {seen:?}"
        ));
    }
    match block_on(fx.tree().stat(fx.root(), &name)) {
        Err(SourceTreeError::NotFound) => Ok(()),
        other => Err(format!("the cookie file is left behind: {other:?}")),
    }
}

/// No cookie is written into a root whose `.git` is gone: a worktree being deleted, whose last
/// `rmdir` a file made then would fail.
fn writes_no_cookie_without_a_git_entry<F: Factory>(
    factory: &F,
    _: Duration,
) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    fx.write("w/A.java", b"class A {}")?;
    let name = cookie_name("contract", 9, 0).ok_or("no cookie name")?;
    match block_on(fx.tree().write_cookie(fx.root(), &name)) {
        Err(SourceTreeError::NotFound) => {}
        written => return Err(format!("no .git: {written:?}")),
    }
    fx.write(".git", b"gitdir: x")?;
    block_on(fx.tree().write_cookie(fx.root(), &name)).map_err(|e| format!("a .git: {e}"))
}

/// The strict form of [`cookie_follows_earlier_changes`], the one case an always-rescan watch
/// fails: once the watch has settled, a change and then a cookie are each hinted by name, the
/// cookie after the change, and no rescan comes.
///
/// Settled means a sentinel written after the watch started has been hinted, or a rescan it
/// folded into has been taken. A backend delivers in order (inotify within one instance, FSEvents
/// within one stream by event id), so an event from before the sentinel, such as FSEvents' event
/// on the root the fixture created just before the watch, has reached the queue by then and been
/// taken with it. Nothing after it may rescan: a handful of paths cannot overflow a queue of
/// [`ROOMY`] or a backend's own queue on a healthy machine, so no reason is excused; excusing one
/// would let a watch that only ever reports that reason pass (`tests::RescansEverything`).
fn cookie_follows_earlier_changes_when_settled<F: Factory>(
    factory: &F,
    deadline: Duration,
    take: Take,
) -> Result<(), String> {
    let fx = factory.fixture(ROOMY)?;
    fx.write(".git", b"gitdir: x")?;
    let mut watch = block_on(fx.tree().watch(fx.root())).map_err(|e| format!("watch: {e}"))?;
    fx.write("Settle.java", b"class Settle {}")?;
    let (seen, ok) = hints_until(
        &mut watch,
        take,
        deadline,
        "the sentinel's hint or a rescan",
        |h| names_or_rescans(h, "Settle.java"),
    );
    if !ok {
        return Err(format!(
            "no hint for the sentinel Settle.java and no rescan; saw {seen:?}"
        ));
    }
    fx.write("w/A.java", b"class A {}")?;
    let name = cookie_name("contract", 8, 0).ok_or("no cookie name")?;
    block_on(fx.tree().write_cookie(fx.root(), &name)).map_err(|e| format!("cookie: {e}"))?;
    let cookie = Hint::Changed(name.clone());
    let (seen, ok) = hints_until(
        &mut watch,
        take,
        deadline,
        "the cookie's hint or a rescan",
        |h| *h == cookie || matches!(h, Hint::Rescan(_)),
    );
    if !ok || seen.last() != Some(&cookie) {
        return Err(format!(
            "after the watch settled, no hint for the cookie, or a rescan; saw {seen:?}"
        ));
    }
    let named = |path: &str| {
        seen.iter()
            .any(|h| matches!(h, Hint::Changed(p) if p.as_str() == path))
    };
    if !named("w/A.java") && !named("w") {
        return Err(format!(
            "the cookie's hint came without w/A.java's before it; saw {seen:?}"
        ));
    }
    match block_on(fx.tree().stat(fx.root(), &name)) {
        Err(SourceTreeError::NotFound) => Ok(()),
        other => Err(format!("the cookie file is left behind: {other:?}")),
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::collections::HashMap;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    use super::*;
    use crate::fakes::source_tree::{FakeSourceTree, FakeWatch};
    use jfl_application::RootSeen;
    use jfl_application::source_tree::{
        LookAbove, ReadBytes, Rescan, RescanReasons, RootsSeen, is_cookie,
    };

    const FAST: Duration = Duration::from_millis(50);

    /// A tree under test: the fake, or a broken wrapper around it.
    trait Wrap: SourceTree + Sized {
        fn wrap(fake: FakeSourceTree) -> Self;
    }

    struct FakeFixture<T> {
        fake: FakeSourceTree,
        tree: T,
    }

    impl<T: SourceTree> Fixture for FakeFixture<T> {
        type Tree = T;

        fn tree(&self) -> &T {
            &self.tree
        }
        fn root(&self) -> &FileUri {
            self.fake.root()
        }
        fn write(&self, path: &str, bytes: &[u8]) -> Result<(), String> {
            self.fake.write(path, bytes)
        }
        fn mkdir(&self, path: &str) -> Result<(), String> {
            self.fake.mkdir(path)
        }
        fn remove(&self, path: &str) -> Result<(), String> {
            self.fake.remove(path)
        }
        fn rename(&self, from: &str, to: &str) -> Result<(), String> {
            self.fake.rename(from, to)
        }
        fn link_outside(&self, path: &str) -> Result<(), String> {
            self.fake.link(path, true)
        }
        fn link_inside(&self, path: &str, target: &str) -> Result<(), String> {
            self.fake.link_to(path, target)
        }
        fn non_utf8_java(&self, dir: &str) -> Result<NonUtf8Name, String> {
            self.fake.non_utf8_java(dir).map(|()| NonUtf8Name::Written)
        }
        fn unreadable(&self, dir: &str) -> Result<(), String> {
            self.fake.unreadable(dir)
        }
    }

    struct Fakes<T>(core::marker::PhantomData<T>);

    impl<T: Wrap> Factory for Fakes<T> {
        type Fixture = FakeFixture<T>;

        fn fixture(&self, hint_capacity: usize) -> Result<FakeFixture<T>, String> {
            let root = FileUri::from_path("/fake/root").map_err(|e| e.to_string())?;
            let fake = FakeSourceTree::new(root, hint_capacity);
            Ok(FakeFixture {
                tree: T::wrap(fake.clone()),
                fake,
            })
        }
    }

    fn run<T: Wrap>() -> Vec<&'static str> {
        check_with(&Fakes::<T>(core::marker::PhantomData), FAST)
            .into_iter()
            .map(|v| v.case)
            .collect()
    }

    impl Wrap for FakeSourceTree {
        fn wrap(fake: FakeSourceTree) -> Self {
            fake
        }
    }

    /// Delegates every call but those a broken implementation overrides.
    macro_rules! broken {
        ($name:ident { $($body:tt)* }) => {
            struct $name(FakeSourceTree);
            impl Wrap for $name {
                fn wrap(fake: FakeSourceTree) -> Self {
                    Self(fake)
                }
            }
            impl SourceTree for $name {
                $($body)*
                delegate!(cookie);
            }
        };
    }

    macro_rules! delegate {
        (list) => {
            async fn list(
                &self,
                root: &FileUri,
                mode: ListMode,
            ) -> Result<Listing, SourceTreeError> {
                self.0.list(root, mode).await
            }
            async fn list_matching(
                &self,
                root: &FileUri,
                mode: ListMode,
                names: NameRules,
            ) -> Result<Listing, SourceTreeError> {
                self.0.list_matching(root, mode, names).await
            }
        };
        // `list`, for one whose `list_matching` is its own.
        (exact) => {
            async fn list(
                &self,
                root: &FileUri,
                mode: ListMode,
            ) -> Result<Listing, SourceTreeError> {
                self.list_matching(root, mode, NameRules::BYTES).await
            }
        };
        (read) => {
            async fn read(
                &self,
                root: &FileUri,
                path: &RelPath,
                limit: usize,
            ) -> Result<ReadBytes, SourceTreeError> {
                self.0.read(root, path, limit).await
            }
        };
        (stat) => {
            async fn stat(
                &self,
                root: &FileUri,
                path: &RelPath,
            ) -> Result<FileStat, SourceTreeError> {
                self.0.stat(root, path).await
            }
            async fn stat_batch(
                &self,
                root: &FileUri,
                paths: Vec<RelPath>,
                links: Links,
            ) -> Vec<Result<Option<FileStat>, SourceTreeError>> {
                self.0.stat_batch(root, paths, links).await
            }
        };
        (watch) => {
            type Watch = FakeWatch;
            async fn watch(&self, root: &FileUri) -> Result<FakeWatch, SourceTreeError> {
                self.0.watch(root).await
            }
        };
        (cookie) => {
            fn look_above(&self, root: &FileUri, name: &'static str, limit: usize) -> LookAbove {
                self.0.look_above(root, name, limit)
            }
            async fn root_seen(&self, root: &FileUri) -> Result<RootSeen, SourceTreeError> {
                self.0.root_seen(root).await
            }
            fn roots_seen(&self, roots: Vec<FileUri>) -> RootsSeen {
                self.0.roots_seen(roots)
            }
            async fn filesystem(&self, root: &FileUri) -> Result<FsKind, SourceTreeError> {
                self.0.filesystem(root).await
            }
            async fn write_cookie(
                &self,
                root: &FileUri,
                name: &RelPath,
            ) -> Result<(), SourceTreeError> {
                self.0.write_cookie(root, name).await
            }
        };
    }

    // Lists what the rules skip: each skipped directory is listed again as a root of its own.
    broken!(ListsNested {
        delegate!(read);
        delegate!(stat);
        delegate!(watch);
        delegate!(exact);
        async fn list_matching(&self, root: &FileUri, mode: ListMode, names: NameRules)
            -> Result<Listing, SourceTreeError> {
            let mut listing = self.0.list_matching(root, mode, names).await?;
            for skip in core::mem::take(&mut listing.skipped) {
                let Ok(sub) = root.join(&skip.path) else { continue };
                if let Ok(inner) = self.0.list_matching(&sub, mode, names).await {
                    for mut file in inner.files {
                        if let Ok(path) = skip.path.join(&file.path) {
                            file.path = path;
                            listing.files.push(file);
                        }
                    }
                }
            }
            listing.sort();
            Ok(listing)
        }
    });

    // Drops the gaps: an incomplete listing that says it is complete.
    broken!(HidesGaps {
        delegate!(read);
        delegate!(stat);
        delegate!(watch);
        delegate!(exact);
        async fn list_matching(&self, root: &FileUri, mode: ListMode, names: NameRules)
            -> Result<Listing, SourceTreeError> {
            let mut listing = self.0.list_matching(root, mode, names).await?;
            listing.unlisted.clear();
            listing.unlisted_count = 0;
            listing.unsure_count = 0;
            Ok(listing)
        }
    });

    // Takes no rule from a linked `.gitignore` and does not say that there is one.
    broken!(HidesLinkedIgnores {
        delegate!(read);
        delegate!(stat);
        delegate!(watch);
        delegate!(exact);
        async fn list_matching(&self, root: &FileUri, mode: ListMode, names: NameRules)
            -> Result<Listing, SourceTreeError> {
            let mut listing = self.0.list_matching(root, mode, names).await?;
            listing.linked_ignores.clear();
            Ok(listing)
        }
    });

    // Lists as if case always counted, without saying so.
    broken!(NeverIgnoresCase {
        delegate!(read);
        delegate!(stat);
        delegate!(watch);
        delegate!(exact);
        async fn list_matching(&self, root: &FileUri, mode: ListMode, names: NameRules)
            -> Result<Listing, SourceTreeError> {
            self.0.list_matching(root, mode, NameRules { case: NameCase::Exact, ..names }).await
        }
    });

    // Compares the disk's spelling whatever is asked, without saying so.
    broken!(NeverComposes {
        delegate!(read);
        delegate!(stat);
        delegate!(watch);
        delegate!(exact);
        async fn list_matching(&self, root: &FileUri, mode: ListMode, names: NameRules)
            -> Result<Listing, SourceTreeError> {
            self.0.list_matching(root, mode, names.case.into()).await
        }
    });

    // Counts no file of another language: a view with Kotlin callers that answers complete.
    broken!(HidesOtherSources {
        delegate!(read);
        delegate!(stat);
        delegate!(watch);
        delegate!(exact);
        async fn list_matching(&self, root: &FileUri, mode: ListMode, names: NameRules)
            -> Result<Listing, SourceTreeError> {
            let mut listing = self.0.list_matching(root, mode, names).await?;
            listing.other.clear();
            listing.other_count = 0;
            Ok(listing)
        }
    });

    // Lists a file of another language with no stat: an edit of one goes unseen by a rescan.
    broken!(ListsOtherSourcesUnstated {
        delegate!(read);
        delegate!(stat);
        delegate!(watch);
        delegate!(exact);
        async fn list_matching(&self, root: &FileUri, mode: ListMode, names: NameRules)
            -> Result<Listing, SourceTreeError> {
            let mut listing = self.0.list_matching(root, mode, names).await?;
            for file in &mut listing.other {
                file.stat = None;
            }
            Ok(listing)
        }
    });

    // Reads the whole file whatever the limit.
    broken!(UnboundedRead {
        delegate!(list);
        delegate!(stat);
        delegate!(watch);
        async fn read(&self, root: &FileUri, path: &RelPath, _limit: usize)
            -> Result<ReadBytes, SourceTreeError> {
            self.0.read(root, path, usize::MAX).await
        }
    });

    /// Where the links of `reaches_nothing_through_a_link` lead `path`.
    fn followed(path: &RelPath) -> RelPath {
        match path.as_str() {
            "alias/e/A.java" | "Alias.java" => RelPath::new("d/e/A.java").unwrap(),
            _ => path.clone(),
        }
    }

    // Reads through a link, as a plain `open` does.
    broken!(ReadFollows {
        delegate!(list);
        delegate!(stat);
        delegate!(watch);
        async fn read(&self, root: &FileUri, path: &RelPath, limit: usize)
            -> Result<ReadBytes, SourceTreeError> {
            self.0.read(root, &followed(path), limit).await
        }
    });

    // Stats one path through a link, as a plain `stat` does.
    broken!(StatFollows {
        delegate!(list);
        delegate!(read);
        delegate!(watch);
        async fn stat(&self, root: &FileUri, path: &RelPath) -> Result<FileStat, SourceTreeError> {
            self.0.stat(root, &followed(path)).await
        }
        async fn stat_batch(&self, root: &FileUri, paths: Vec<RelPath>, links: Links)
            -> Vec<Result<Option<FileStat>, SourceTreeError>> {
            self.0.stat_batch(root, paths, links).await
        }
    });

    // Prefetches by writing: each file asked for is rewritten empty.
    broken!(PrefetchWrites {
        delegate!(list);
        delegate!(read);
        delegate!(stat);
        delegate!(watch);
        async fn prefetch(&self, _root: &FileUri, paths: &[RelPath], _limit: usize) {
            for path in paths {
                let _ = self.0.write(path.as_str(), b"");
            }
        }
    });

    // Looks for a name as it is written alone, missing one spelled with an escape.
    broken!(LooksPastEscapes {
        delegate!(list);
        delegate!(read);
        delegate!(stat);
        delegate!(watch);
        async fn may_write(&self, root: &FileUri, paths: Vec<RelPath>, name: &str, limit: usize)
            -> Vec<bool> {
            let mut may = self.0.may_write(root, paths.clone(), name, limit).await;
            for (path, may) in paths.iter().zip(&mut may) {
                *may &= path.as_str() != "Escaped.java";
            }
            may
        }
    });

    /// Tells no directory from the next one at its path.
    struct RootByPath(FakeSourceTree);

    impl Wrap for RootByPath {
        fn wrap(fake: FakeSourceTree) -> Self {
            Self(fake)
        }
    }

    impl SourceTree for RootByPath {
        fn look_above(&self, root: &FileUri, name: &'static str, limit: usize) -> LookAbove {
            self.0.look_above(root, name, limit)
        }
        delegate!(list);
        delegate!(read);
        delegate!(stat);
        delegate!(watch);
        async fn root_seen(&self, root: &FileUri) -> Result<RootSeen, SourceTreeError> {
            let mut seen = self.0.root_seen(root).await?;
            if let Some(dir) = seen.dir.as_mut() {
                (dir.inode, dir.born) = (0, None);
            }
            Ok(seen)
        }
        fn roots_seen(&self, roots: Vec<FileUri>) -> RootsSeen {
            let tree = Self(self.0.clone());
            Box::pin(async move {
                let mut seen = Vec::new();
                for root in &roots {
                    seen.push(tree.root_seen(root).await);
                }
                seen
            })
        }
        async fn filesystem(&self, root: &FileUri) -> Result<FsKind, SourceTreeError> {
            self.0.filesystem(root).await
        }
        async fn write_cookie(
            &self,
            root: &FileUri,
            name: &RelPath,
        ) -> Result<(), SourceTreeError> {
            self.0.write_cookie(root, name).await
        }
    }

    /// Caches the first stat of each path.
    struct StaleStat(FakeSourceTree, Mutex<HashMap<String, FileStat>>);

    impl Wrap for StaleStat {
        fn wrap(fake: FakeSourceTree) -> Self {
            Self(fake, Mutex::default())
        }
    }

    impl SourceTree for StaleStat {
        delegate!(cookie);
        delegate!(list);
        delegate!(read);
        delegate!(watch);
        async fn stat(&self, root: &FileUri, path: &RelPath) -> Result<FileStat, SourceTreeError> {
            if let Some(stat) = self.1.lock().unwrap().get(path.as_str()) {
                return Ok(*stat);
            }
            let stat = self.0.stat(root, path).await?;
            self.1
                .lock()
                .unwrap()
                .insert(path.as_str().to_owned(), stat);
            Ok(stat)
        }
    }

    /// A watch that never hints.
    struct Deaf {
        queue: jfl_application::HintQueue,
        _sink: jfl_application::HintSink,
    }

    impl Hints for Deaf {
        /// Says it hears everything.
        fn uncovered(&self, _: &[RelPath]) -> Vec<RelPath> {
            Vec::new()
        }
        fn try_next(&mut self) -> Option<Hint> {
            self.queue.try_next()
        }
        fn next_ready(&mut self) -> impl Future<Output = Option<Hint>> + Send {
            core::future::ready(self.try_next())
        }
        fn next(&mut self) -> impl Future<Output = Option<Hint>> + Send {
            self.queue.next()
        }
    }

    broken!(DeafWatch {
        delegate!(list);
        delegate!(read);
        delegate!(stat);
        type Watch = Deaf;
        async fn watch(&self, root: &FileUri) -> Result<Deaf, SourceTreeError> {
            let _ = self.0.watch(root).await?;
            let (sink, queue) = jfl_application::hint_queue(8);
            Ok(Deaf {
                queue,
                _sink: sink,
            })
        }
    });

    /// A watch whose async take never hands a hint out: its blocking take works.
    struct ReadyDeaf(FakeWatch);

    impl Hints for ReadyDeaf {
        fn uncovered(&self, dirs: &[RelPath]) -> Vec<RelPath> {
            self.0.uncovered(dirs)
        }
        fn try_next(&mut self) -> Option<Hint> {
            self.0.try_next()
        }
        fn next_ready(&mut self) -> impl Future<Output = Option<Hint>> + Send {
            core::future::ready(None)
        }
        fn next(&mut self) -> impl Future<Output = Option<Hint>> + Send {
            self.0.next()
        }
    }

    broken!(DeafWhenReady {
        delegate!(list);
        delegate!(read);
        delegate!(stat);
        type Watch = ReadyDeaf;
        async fn watch(&self, root: &FileUri) -> Result<ReadyDeaf, SourceTreeError> {
            Ok(ReadyDeaf(self.0.watch(root).await?))
        }
    });

    /// A watch that swallows rescans.
    struct NoRescan(FakeWatch);

    impl Hints for NoRescan {
        fn uncovered(&self, dirs: &[RelPath]) -> Vec<RelPath> {
            self.0.uncovered(dirs)
        }
        fn try_next(&mut self) -> Option<Hint> {
            loop {
                match self.0.try_next()? {
                    Hint::Rescan(_) => {}
                    changed => return Some(changed),
                }
            }
        }
        fn next_ready(&mut self) -> impl Future<Output = Option<Hint>> + Send {
            core::future::ready(self.try_next())
        }
        fn next(&mut self) -> impl Future<Output = Option<Hint>> + Send {
            self.0.next()
        }
    }

    broken!(SilentOverflow {
        delegate!(list);
        delegate!(read);
        delegate!(stat);
        type Watch = NoRescan;
        async fn watch(&self, root: &FileUri) -> Result<NoRescan, SourceTreeError> {
            Ok(NoRescan(self.0.watch(root).await?))
        }
    });

    // Hints every change, `.claude/worktrees/` included.
    struct LeakyWatch(FakeSourceTree);

    impl Wrap for LeakyWatch {
        fn wrap(fake: FakeSourceTree) -> Self {
            Self(fake)
        }
    }

    /// Adds a hint for every agent-worktree write the fake left out, ahead of the real ones.
    struct Leaks(FakeWatch, bool);

    impl Hints for Leaks {
        fn uncovered(&self, dirs: &[RelPath]) -> Vec<RelPath> {
            self.0.uncovered(dirs)
        }
        fn try_next(&mut self) -> Option<Hint> {
            if !self.1 {
                self.1 = true;
                return RelPath::new(".claude/worktrees/agent/src/A.java")
                    .ok()
                    .map(Hint::Changed);
            }
            self.0.try_next()
        }
        fn next_ready(&mut self) -> impl Future<Output = Option<Hint>> + Send {
            core::future::ready(self.try_next())
        }
        fn next(&mut self) -> impl Future<Output = Option<Hint>> + Send {
            self.0.next()
        }
    }

    impl SourceTree for LeakyWatch {
        type Watch = Leaks;
        async fn stat_batch(
            &self,
            root: &FileUri,
            paths: Vec<RelPath>,
            links: Links,
        ) -> Vec<Result<Option<FileStat>, SourceTreeError>> {
            self.0.stat_batch(root, paths, links).await
        }
        delegate!(exact);
        async fn list_matching(
            &self,
            root: &FileUri,
            mode: ListMode,
            names: NameRules,
        ) -> Result<Listing, SourceTreeError> {
            self.0.list_matching(root, mode, names).await
        }
        async fn read(
            &self,
            root: &FileUri,
            path: &RelPath,
            limit: usize,
        ) -> Result<ReadBytes, SourceTreeError> {
            self.0.read(root, path, limit).await
        }
        async fn stat(&self, root: &FileUri, path: &RelPath) -> Result<FileStat, SourceTreeError> {
            self.0.stat(root, path).await
        }
        async fn watch(&self, root: &FileUri) -> Result<Leaks, SourceTreeError> {
            Ok(Leaks(self.0.watch(root).await?, false))
        }
        delegate!(cookie);
    }

    /// Takes the port's defaults: no filesystem type, no cookie.
    struct Defaults(FakeSourceTree);

    impl Wrap for Defaults {
        fn wrap(fake: FakeSourceTree) -> Self {
            Self(fake)
        }
    }

    impl SourceTree for Defaults {
        delegate!(list);
        delegate!(read);
        delegate!(stat);
        delegate!(watch);
    }

    /// Filters hints through a rule; `LateWatch` and `DottedDirsDropped` below.
    struct Filtered<R>(FakeWatch, R);

    trait Filter: Send {
        fn keep(&mut self, hint: &Hint) -> bool;
    }

    impl<R: Filter> Hints for Filtered<R> {
        fn uncovered(&self, dirs: &[RelPath]) -> Vec<RelPath> {
            self.0.uncovered(dirs)
        }
        fn try_next(&mut self) -> Option<Hint> {
            loop {
                let hint = self.0.try_next()?;
                if self.1.keep(&hint) {
                    return Some(hint);
                }
            }
        }
        fn next_ready(&mut self) -> impl Future<Output = Option<Hint>> + Send {
            core::future::ready(self.try_next())
        }
        fn next(&mut self) -> impl Future<Output = Option<Hint>> + Send {
            self.0.next()
        }
    }

    /// The extension rule applied to every path, as IDX-06's first version did: a dotted
    /// directory is never hinted.
    #[derive(Default)]
    struct DottedDirsDropped;

    impl Filter for DottedDirsDropped {
        fn keep(&mut self, hint: &Hint) -> bool {
            match hint {
                Hint::Changed(path) => {
                    let name = path.file_name();
                    name.ends_with(".java") || !name.get(1..).is_some_and(|r| r.contains('.'))
                }
                Hint::Rescan(_) | Hint::Beside(_) => true,
            }
        }
    }

    /// Tells nothing of the files that no view lists.
    #[derive(Default)]
    struct BesideHidden;

    impl Filter for BesideHidden {
        fn keep(&mut self, hint: &Hint) -> bool {
            !matches!(hint, Hint::Beside(_))
        }
    }

    /// Hands out a new directory's hint before watching it: the first file written into it is lost.
    #[derive(Default)]
    struct LateWatch(Vec<String>);

    impl Filter for LateWatch {
        fn keep(&mut self, hint: &Hint) -> bool {
            let Hint::Changed(path) = hint else {
                return true;
            };
            let path = path.as_str();
            if let Some(at) = self
                .0
                .iter()
                .position(|dir| path.starts_with(&format!("{dir}/")) && path.ends_with(".java"))
            {
                self.0.swap_remove(at);
                return false;
            }
            if !path.contains('/') && !path.ends_with(".java") {
                self.0.push(path.to_owned());
            }
            true
        }
    }

    macro_rules! filtered {
        ($name:ident, $filter:ty) => {
            struct $name(FakeSourceTree);
            impl Wrap for $name {
                fn wrap(fake: FakeSourceTree) -> Self {
                    Self(fake)
                }
            }
            impl SourceTree for $name {
                delegate!(cookie);
                delegate!(list);
                delegate!(read);
                delegate!(stat);
                type Watch = Filtered<$filter>;
                async fn watch(&self, root: &FileUri) -> Result<Self::Watch, SourceTreeError> {
                    Ok(Filtered(self.0.watch(root).await?, <$filter>::default()))
                }
            }
        };
    }

    /// Drops every cookie's hint and asks for no rescan in its place: a silent miss.
    #[derive(Default)]
    struct CookiesDropped;

    impl Filter for CookiesDropped {
        fn keep(&mut self, hint: &Hint) -> bool {
            !matches!(hint, Hint::Changed(path) if is_cookie(path))
        }
    }

    /// Turns every hint into a rescan for a full queue: honest, never complete, and hints nothing.
    struct AllRescans(FakeWatch);

    impl Hints for AllRescans {
        fn uncovered(&self, dirs: &[RelPath]) -> Vec<RelPath> {
            self.0.uncovered(dirs)
        }
        fn try_next(&mut self) -> Option<Hint> {
            self.0.try_next().map(|hint| match hint {
                Hint::Changed(_) => Hint::Rescan(Rescan {
                    reasons: RescanReasons::of(RescanReason::QueueFull),
                    dropped: 1,
                }),
                other @ (Hint::Rescan(_) | Hint::Beside(_)) => other,
            })
        }
        fn next_ready(&mut self) -> impl Future<Output = Option<Hint>> + Send {
            core::future::ready(self.try_next())
        }
        fn next(&mut self) -> impl Future<Output = Option<Hint>> + Send {
            self.0.next()
        }
    }

    broken!(RescansEverything {
        delegate!(list);
        delegate!(read);
        delegate!(stat);
        type Watch = AllRescans;
        async fn watch(&self, root: &FileUri) -> Result<AllRescans, SourceTreeError> {
            Ok(AllRescans(self.0.watch(root).await?))
        }
    });

    filtered!(DropsDottedDirs, DottedDirsDropped);
    filtered!(HintsBeforeWatching, LateWatch);
    filtered!(DropsCookies, CookiesDropped);
    filtered!(HidesFilesBeside, BesideHidden);

    /// Not broken: the fake as FSEvents' recursive watch may behave, with an event on the root
    /// itself in flight as the stream starts. Its `Unnamed` rescan waits from the first moment,
    /// so every change made before it is taken, the cookie's included, folds into it.
    struct RescanFirst(FakeSourceTree);

    impl Wrap for RescanFirst {
        fn wrap(fake: FakeSourceTree) -> Self {
            Self(fake)
        }
    }

    impl SourceTree for RescanFirst {
        delegate!(cookie);
        delegate!(list);
        delegate!(read);
        delegate!(stat);
        type Watch = FakeWatch;
        async fn watch(&self, root: &FileUri) -> Result<FakeWatch, SourceTreeError> {
            let watch = self.0.watch(root).await?;
            self.0.event_on_root();
            Ok(watch)
        }
    }

    /// How many of the backend's waiting events reach the queue just before the `n`th take.
    type Pace = fn(usize) -> usize;

    /// Not broken: the fake as a real backend delivers, its own thread pushing between the
    /// reader's takes, scripted by a [`Pace`]. Each take frees a slot, so more paths than the
    /// queue holds may be handed out by name before it overflows, if it ever does. The fake's own
    /// queue is roomy and stands for the backend's; the queue under test is the watch's.
    struct Interleaved {
        fake: FakeSourceTree,
        capacity: usize,
        pace: Pace,
        event_on_root: bool,
    }

    struct InterleavedWatch {
        backend: FakeWatch,
        sink: jfl_application::HintSink,
        queue: jfl_application::HintQueue,
        pace: Pace,
        takes: usize,
    }

    impl Hints for InterleavedWatch {
        fn uncovered(&self, dirs: &[RelPath]) -> Vec<RelPath> {
            self.backend.uncovered(dirs)
        }
        fn try_next(&mut self) -> Option<Hint> {
            for _ in 0..(self.pace)(self.takes) {
                match self.backend.try_next() {
                    Some(Hint::Changed(path)) => self.sink.changed(path),
                    Some(rescan @ Hint::Rescan(_)) => panic!("the roomy backend sent {rescan:?}"),
                    Some(Hint::Beside(beside)) => {
                        beside
                            .paths
                            .into_iter()
                            .for_each(|path| self.sink.beside(path));
                    }
                    None => break,
                }
            }
            self.takes = self.takes.saturating_add(1);
            self.queue.try_next()
        }
        fn next_ready(&mut self) -> impl Future<Output = Option<Hint>> + Send {
            core::future::ready(self.try_next())
        }
        fn next(&mut self) -> impl Future<Output = Option<Hint>> + Send {
            self.queue.next()
        }
    }

    impl SourceTree for Interleaved {
        type Watch = InterleavedWatch;
        async fn stat_batch(
            &self,
            root: &FileUri,
            paths: Vec<RelPath>,
            links: Links,
        ) -> Vec<Result<Option<FileStat>, SourceTreeError>> {
            self.fake.stat_batch(root, paths, links).await
        }
        delegate!(exact);
        async fn list_matching(
            &self,
            root: &FileUri,
            mode: ListMode,
            names: NameRules,
        ) -> Result<Listing, SourceTreeError> {
            self.fake.list_matching(root, mode, names).await
        }
        async fn read(
            &self,
            root: &FileUri,
            path: &RelPath,
            limit: usize,
        ) -> Result<ReadBytes, SourceTreeError> {
            self.fake.read(root, path, limit).await
        }
        async fn stat(&self, root: &FileUri, path: &RelPath) -> Result<FileStat, SourceTreeError> {
            self.fake.stat(root, path).await
        }
        async fn watch(&self, root: &FileUri) -> Result<InterleavedWatch, SourceTreeError> {
            let backend = self.fake.watch(root).await?;
            let (sink, queue) = jfl_application::hint_queue(self.capacity);
            if self.event_on_root {
                sink.rescan(RescanReason::Unnamed);
            }
            Ok(InterleavedWatch {
                backend,
                sink,
                queue,
                pace: self.pace,
                takes: 0,
            })
        }
        fn look_above(&self, root: &FileUri, name: &'static str, limit: usize) -> LookAbove {
            self.fake.look_above(root, name, limit)
        }
        async fn root_seen(&self, root: &FileUri) -> Result<RootSeen, SourceTreeError> {
            self.fake.root_seen(root).await
        }
        fn roots_seen(&self, roots: Vec<FileUri>) -> RootsSeen {
            self.fake.roots_seen(roots)
        }
        async fn filesystem(&self, root: &FileUri) -> Result<FsKind, SourceTreeError> {
            self.fake.filesystem(root).await
        }
        async fn write_cookie(
            &self,
            root: &FileUri,
            name: &RelPath,
        ) -> Result<(), SourceTreeError> {
            self.fake.write_cookie(root, name).await
        }
    }

    struct Interleaves {
        pace: Pace,
        event_on_root: bool,
    }

    impl Factory for Interleaves {
        type Fixture = FakeFixture<Interleaved>;
        fn fixture(&self, hint_capacity: usize) -> Result<Self::Fixture, String> {
            let root = FileUri::from_path("/fake/root").map_err(|e| e.to_string())?;
            let fake = FakeSourceTree::new(root, ROOMY);
            Ok(FakeFixture {
                tree: Interleaved {
                    fake: fake.clone(),
                    capacity: hint_capacity,
                    pace: self.pace,
                    event_on_root: self.event_on_root,
                },
                fake,
            })
        }
    }

    #[test]
    fn should_pass_the_source_tree_contract_when_the_queue_overflows_after_takes_freed_slots() {
        // given: five paths handed out by a queue of four, then the rest at once
        let factory = Interleaves {
            pace: |take| match take {
                0 => 4,
                1..=4 => 1,
                _ => usize::MAX,
            },
            event_on_root: false,
        };

        // when
        let violations = check_with(&factory, FAST);

        // then
        assert_eq!(violations, []);
    }

    #[test]
    fn should_pass_the_source_tree_contract_when_the_reader_keeps_up_with_the_backend() {
        // given: a slot freed for every path, so the queue never overflows
        let factory = Interleaves {
            pace: |_| 1,
            event_on_root: false,
        };

        // when
        let violations = check_with(&factory, FAST);

        // then
        assert_eq!(violations, []);
    }

    #[test]
    fn should_pass_the_source_tree_contract_when_a_first_rescan_folds_paths_and_the_rest_are_named()
    {
        // given: FSEvents' event on the root holds the first four paths, too few to overflow
        let factory = Interleaves {
            pace: |take| if take == 0 { 4 } else { 1 },
            event_on_root: true,
        };

        // when
        let violations = check_with(&factory, FAST);

        // then
        assert_eq!(violations, []);
    }

    /// A watch that reports an overflow as an event it could not name, whatever it lost.
    struct Misnames(FakeWatch);

    impl Hints for Misnames {
        fn uncovered(&self, dirs: &[RelPath]) -> Vec<RelPath> {
            self.0.uncovered(dirs)
        }
        fn try_next(&mut self) -> Option<Hint> {
            self.0.try_next().map(|hint| match hint {
                Hint::Rescan(rescan) => Hint::Rescan(Rescan {
                    reasons: RescanReasons::of(RescanReason::Unnamed),
                    dropped: rescan.dropped,
                }),
                other @ (Hint::Changed(_) | Hint::Beside(_)) => other,
            })
        }
        fn next_ready(&mut self) -> impl Future<Output = Option<Hint>> + Send {
            core::future::ready(self.try_next())
        }
        fn next(&mut self) -> impl Future<Output = Option<Hint>> + Send {
            self.0.next()
        }
    }

    broken!(MisnamedOverflow {
        delegate!(list);
        delegate!(read);
        delegate!(stat);
        type Watch = Misnames;
        async fn watch(&self, root: &FileUri) -> Result<Misnames, SourceTreeError> {
            Ok(Misnames(self.0.watch(root).await?))
        }
    });

    #[test]
    fn should_fail_watch_reports_queue_full_when_the_overflow_has_another_reason() {
        // given
        let suite_on_broken = || run::<MisnamedOverflow>();

        // when
        let failed = suite_on_broken();

        // then
        assert_eq!(failed, ["watch_reports_queue_full"]);
    }

    #[test]
    fn should_replace_every_path_by_one_rescan_when_the_fake_overflows_before_a_take() {
        for (written, named) in [(4, 4), (5, 0)] {
            // given: the fake delivers inside the write, so no take frees a slot
            let root = FileUri::from_path("/fake/root").unwrap();
            let fake = FakeSourceTree::new(root.clone(), 4);
            fake.mkdir("d").unwrap();
            let mut watch = block_on(fake.watch(&root)).unwrap();

            // when
            for n in 0..written {
                fake.write(&format!("d/F{n}.java"), b"class F {}").unwrap();
            }
            let hints: Vec<Hint> = std::iter::from_fn(|| watch.try_next()).collect();

            // then
            let changed = hints.iter().filter(|h| matches!(h, Hint::Changed(_)));
            assert_eq!(changed.count(), named, "{hints:?}");
            let rescans: Vec<&Hint> = hints
                .iter()
                .filter(|h| matches!(h, Hint::Rescan(_)))
                .collect();
            let want = Hint::Rescan(Rescan {
                reasons: RescanReasons::of(RescanReason::QueueFull),
                dropped: 5,
            });
            assert_eq!(rescans, if named == 0 { vec![&want] } else { vec![] });
        }
    }

    #[test]
    fn should_fail_the_dotted_directory_cases_when_dotted_names_are_dropped() {
        // given
        let suite_on_broken = || run::<DropsDottedDirs>();

        // when
        let failed = suite_on_broken();

        // then
        assert_eq!(
            failed,
            [
                "watch_tells_of_a_file_no_view_reads",
                "watch_hints_a_dotted_directory_move",
                "watch_hints_a_new_dotted_directory"
            ]
        );
    }

    #[test]
    fn should_fail_the_order_case_when_a_directory_is_hinted_before_it_is_watched() {
        // given
        let suite_on_broken = || run::<HintsBeforeWatching>();

        // when
        let failed = suite_on_broken();

        // then
        assert_eq!(
            failed,
            [
                "watch_hears_what_it_covers",
                "watch_watches_a_new_directory_before_its_hint"
            ]
        );
    }

    #[test]
    fn should_fail_the_filesystem_and_cookie_cases_when_the_defaults_are_kept() {
        // given
        let suite_on_broken = || run::<Defaults>();

        // when
        let failed = suite_on_broken();

        // then
        assert_eq!(
            failed,
            [
                "reads_what_is_above_the_root",
                "tells_a_root_from_the_next_at_its_path",
                "reports_a_local_filesystem",
                "cookie_follows_earlier_changes",
                "writes_no_cookie_without_a_git_entry",
                "cookie_follows_earlier_changes_when_settled"
            ]
        );
    }

    #[test]
    fn should_pass_the_source_tree_contract_when_a_rescan_waits_from_the_start_of_the_watch() {
        // given: the macOS nightly's shape, every time: the cookie folds into an Unnamed rescan
        let factory = Fakes::<RescanFirst>(core::marker::PhantomData);

        // when
        let violations = check_with(&factory, FAST);

        // then
        assert_eq!(violations, []);
    }

    #[test]
    fn should_fail_the_cookie_cases_when_a_cookie_is_dropped_without_a_rescan() {
        // given
        let suite_on_broken = || run::<DropsCookies>();

        // when
        let failed = suite_on_broken();

        // then
        assert_eq!(
            failed,
            [
                "cookie_follows_earlier_changes",
                "cookie_follows_earlier_changes_when_settled"
            ]
        );
    }

    #[test]
    fn should_fail_the_settled_cookie_case_when_every_hint_is_a_rescan() {
        // given
        let suite_on_broken = || run::<RescansEverything>();

        // when
        let failed = suite_on_broken();

        // then
        assert_eq!(failed, ["cookie_follows_earlier_changes_when_settled"]);
    }

    #[test]
    fn should_pass_the_source_tree_contract_when_the_fake_answers() {
        // given
        let factory = Fakes::<FakeSourceTree>(core::marker::PhantomData);

        // when
        let violations = check(&factory);

        // then
        assert_eq!(violations, []);
    }

    #[test]
    fn should_fail_the_exclusion_cases_when_skipped_directories_are_listed() {
        // given
        let suite_on_broken = || run::<ListsNested>();

        // when
        let failed = suite_on_broken();

        // then
        for case in [
            "skips_nested_worktree",
            "skips_nested_repository",
            "skips_agent_worktrees",
            "skips_build_output",
        ] {
            assert!(failed.contains(&case), "{case} not failed: {failed:?}");
        }
    }

    #[test]
    fn should_fail_the_gap_cases_when_gaps_are_hidden() {
        // given
        let suite_on_broken = || run::<HidesGaps>();

        // when
        let failed = suite_on_broken();

        // then
        assert_eq!(
            failed,
            [
                "honours_gitignore_by_the_composed_name",
                "reports_a_non_utf8_name",
                "reports_an_unreadable_directory"
            ]
        );
    }

    #[test]
    fn should_fail_the_other_sources_case_when_other_languages_are_not_counted() {
        // given
        let suite_on_broken = || run::<HidesOtherSources>();

        // when
        let failed = suite_on_broken();

        // then
        assert_eq!(failed, ["counts_other_jvm_sources", "lists_every_config"]);
    }

    #[test]
    fn should_fail_the_other_sources_case_when_they_are_listed_without_their_stats() {
        // given
        let suite_on_broken = || run::<ListsOtherSourcesUnstated>();

        // when
        let failed = suite_on_broken();

        // then
        assert_eq!(failed, ["counts_other_jvm_sources"]);
    }

    #[test]
    fn should_fail_the_linked_gitignore_case_when_the_link_is_not_named() {
        // given
        let suite_on_broken = || run::<HidesLinkedIgnores>();

        // when
        let failed = suite_on_broken();

        // then
        assert_eq!(failed, ["takes_no_rule_from_a_linked_gitignore"]);
    }

    #[test]
    fn should_fail_the_gitignore_without_case_when_case_always_counts() {
        // given
        let suite_on_broken = || run::<NeverIgnoresCase>();

        // when
        let failed = suite_on_broken();

        // then
        assert_eq!(failed, ["honours_gitignore_without_case"]);
    }

    #[test]
    fn should_fail_the_composed_name_case_when_the_disk_s_spelling_is_compared() {
        // given
        let suite_on_broken = || run::<NeverComposes>();

        // when
        let failed = suite_on_broken();

        // then
        assert_eq!(failed, ["honours_gitignore_by_the_composed_name"]);
    }

    #[test]
    fn should_fail_read_bounded_when_the_limit_is_ignored() {
        // given
        let suite_on_broken = || run::<UnboundedRead>();

        // when
        let failed = suite_on_broken();

        // then
        assert_eq!(failed, ["read_bounded"]);
    }

    #[test]
    fn should_fail_reaches_nothing_through_a_link_when_a_read_or_a_stat_follows_one() {
        // given
        let on_read = || run::<ReadFollows>();
        let on_stat = || run::<StatFollows>();

        // when
        let failed = [on_read(), on_stat()];

        // then
        assert_eq!(failed[0], ["reaches_nothing_through_a_link"]);
        assert_eq!(failed[1], ["reaches_nothing_through_a_link"]);
    }

    #[test]
    fn should_fail_prefetch_is_only_a_hint_when_a_prefetch_writes() {
        // given
        let suite_on_broken = || run::<PrefetchWrites>();

        // when
        let failed = suite_on_broken();

        // then
        assert_eq!(failed, ["prefetch_is_only_a_hint"]);
    }

    #[test]
    fn should_fail_misses_no_file_that_may_write_a_name_when_an_escape_is_passed_over() {
        // given
        let suite_on_broken = || run::<LooksPastEscapes>();

        // when
        let failed = suite_on_broken();

        // then
        assert_eq!(failed, ["misses_no_file_that_may_write_a_name"]);
    }

    #[test]
    fn should_fail_the_root_case_when_a_directory_is_known_by_its_path_alone() {
        // given
        let suite_on_broken = || run::<RootByPath>();

        // when
        let failed = suite_on_broken();

        // then
        assert_eq!(failed, ["tells_a_root_from_the_next_at_its_path"]);
    }

    #[test]
    fn should_fail_stat_reflects_writes_when_a_stat_is_cached() {
        // given
        let suite_on_broken = || run::<StaleStat>();

        // when
        let failed = suite_on_broken();

        // then
        assert!(failed.contains(&"stat_reflects_writes"), "{failed:?}");
    }

    #[test]
    fn should_fail_the_watch_cases_when_the_watch_never_hints() {
        // given
        let suite_on_broken = || run::<DeafWatch>();

        // when
        let failed = suite_on_broken();

        // then
        assert_eq!(
            failed,
            [
                "watch_hints_a_write",
                "watch_tells_of_a_file_no_view_reads",
                "watch_reports_queue_full",
                "watch_leaves_out_agent_worktrees",
                "watch_hints_a_dotted_directory_move",
                "watch_hints_a_directory_made_a_repository",
                "watch_hears_what_it_covers",
                "watch_hints_a_new_dotted_directory",
                "watch_watches_a_new_directory_before_its_hint",
                "cookie_follows_earlier_changes",
                "cookie_follows_earlier_changes_when_settled"
            ]
        );
    }

    /// Deaf watches, each counting how often it was asked for a hint.
    #[derive(Default)]
    struct CountedDeaf(RefCell<Vec<Arc<AtomicUsize>>>);

    struct CountedTree(FakeSourceTree, Arc<AtomicUsize>);

    impl SourceTree for CountedTree {
        delegate!(list);
        delegate!(read);
        delegate!(stat);
        delegate!(cookie);
        type Watch = CountedWatch;
        async fn watch(&self, root: &FileUri) -> Result<CountedWatch, SourceTreeError> {
            let _ = self.0.watch(root).await?;
            Ok(CountedWatch(Arc::clone(&self.1)))
        }
    }

    impl Factory for CountedDeaf {
        type Fixture = FakeFixture<CountedTree>;
        fn fixture(&self, hint_capacity: usize) -> Result<Self::Fixture, String> {
            let root = FileUri::from_path("/fake/root").map_err(|e| e.to_string())?;
            let fake = FakeSourceTree::new(root, hint_capacity);
            let takes = Arc::<AtomicUsize>::default();
            self.0.borrow_mut().push(Arc::clone(&takes));
            Ok(FakeFixture {
                tree: CountedTree(fake.clone(), takes),
                fake,
            })
        }
    }

    struct CountedWatch(Arc<AtomicUsize>);

    impl Hints for CountedWatch {
        fn uncovered(&self, _: &[RelPath]) -> Vec<RelPath> {
            Vec::new()
        }
        fn try_next(&mut self) -> Option<Hint> {
            self.0.fetch_add(1, Ordering::SeqCst);
            None
        }
        fn next_ready(&mut self) -> impl Future<Output = Option<Hint>> + Send {
            core::future::ready(self.try_next())
        }
        fn next(&mut self) -> impl Future<Output = Option<Hint>> + Send {
            core::future::ready(None)
        }
    }

    #[test]
    fn should_wait_the_whole_deadline_once_when_every_watch_is_deaf() {
        // given
        let factory = CountedDeaf::default();

        // when: a wait of no time asks its watch once
        let violations = check_waiting(&factory, FAST, Duration::ZERO);

        // then
        let watches = factory.0.into_inner();
        let takes: Vec<usize> = watches
            .iter()
            .map(|takes| takes.load(Ordering::SeqCst))
            .filter(|takes| *takes > 0)
            .collect();
        let (first, rest) = takes.split_first().unwrap();
        assert!(*first > 1, "the first case waited: {takes:?}");
        assert_eq!(rest, vec![1; rest.len()]);
        assert!(violations.len() > 5, "{violations:?}");
        for (at, violation) in violations.iter().enumerate() {
            let blocking = violation.detail.split("; Ready").next().unwrap();
            assert_eq!(blocking.contains("possibly false"), at > 0, "{violation:?}");
        }
    }

    #[test]
    fn should_fail_the_watch_cases_when_only_the_async_take_never_hints() {
        // given
        let suite_on_broken = || run::<DeafWhenReady>();

        // when
        let failed = suite_on_broken();

        // then
        assert_eq!(
            failed,
            [
                "watch_hints_a_write",
                "watch_tells_of_a_file_no_view_reads",
                "watch_reports_queue_full",
                "watch_leaves_out_agent_worktrees",
                "watch_hints_a_dotted_directory_move",
                "watch_hints_a_directory_made_a_repository",
                "watch_hears_what_it_covers",
                "watch_hints_a_new_dotted_directory",
                "watch_watches_a_new_directory_before_its_hint",
                "cookie_follows_earlier_changes",
                "cookie_follows_earlier_changes_when_settled"
            ]
        );
    }

    #[test]
    fn should_fail_watch_reports_queue_full_when_a_rescan_is_swallowed() {
        // given
        let factory = Fakes::<SilentOverflow>(core::marker::PhantomData);

        // when
        let violations = check_with(&factory, FAST);

        // then
        let [violation] = violations.as_slice() else {
            panic!("not one violation: {violations:?}");
        };
        assert_eq!(violation.case, "watch_reports_queue_full");
        assert!(
            violation.detail.contains("Blocking: ") && violation.detail.contains("Ready: "),
            "one take passed: {violation:?}"
        );
    }

    #[test]
    fn should_fail_the_case_when_files_that_no_view_reads_are_hidden() {
        // given
        let suite_on_broken = || run::<HidesFilesBeside>();

        // when
        let failed = suite_on_broken();

        // then
        assert_eq!(failed, ["watch_tells_of_a_file_no_view_reads"]);
    }

    #[test]
    fn should_fail_watch_leaves_out_agent_worktrees_when_they_are_hinted() {
        // given
        let suite_on_broken = || run::<LeakyWatch>();

        // when
        let failed = suite_on_broken();

        // then
        assert_eq!(failed, ["watch_leaves_out_agent_worktrees"]);
    }
}
