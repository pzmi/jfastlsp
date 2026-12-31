//! The watched set: one watch per directory the exclusion rules accept, so a nested worktree, an
//! agent worktree, `.git` and build output are never watched, and their changes never reach the
//! parent's hints (plan §4.2); and every directory that holds a listed file is watched.

use std::fs::OpenOptions;
use std::io::Write as _;
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};
use std::time::Duration;

use jfl_adapter_fs::walk::watched_dirs;
use jfl_adapter_fs::{FsConfig, FsSourceTree, FsWatch};
use jfl_application::source_tree::{Hint, Hints as _, ListMode, SourceTree, cookie_name};
use jfl_testkit::exec::{InlinePool, block_on};
use jfl_testkit::poll::wait_until;

#[cfg(test)]
mod support;
use support::{Scratch, uri, write};

fn tree(root: &Path, outside: &Path) -> Result<(), String> {
    write(root, "a/b/B.java", b"class B {}")?;
    write(root, ".git/objects/x", b"")?;
    write(root, ".claude/worktrees/agent/src/A.java", b"class A {}")?;
    write(root, ".claude/notes/n.md", b"")?;
    write(root, "nested/.git", b"gitdir: /elsewhere\n")?;
    write(root, "nested/src/N.java", b"class N {}")?;
    write(root, "build.gradle", b"")?;
    write(root, "build/classes/A.class", b"")?;
    write(root, ".gitignore", b"ignored/\n")?;
    write(root, "ignored/I.java", b"class I {}")?;
    write(outside, "O.java", b"class O {}")?;
    symlink(outside, root.join("link")).map_err(|e| e.to_string())
}

fn names(root: &Path, dirs: &[std::path::PathBuf]) -> Vec<String> {
    let mut names: Vec<String> = dirs
        .iter()
        .map(|d| {
            d.strip_prefix(root)
                .map(|p| p.to_string_lossy().into_owned())
                .unwrap_or_default()
        })
        .collect();
    names.sort();
    names
}

#[test]
fn should_watch_only_what_the_rules_accept_when_a_tree_is_walked() {
    // given
    let scratch = Scratch::new("watched-dirs");
    let root = scratch.path().join("root");
    tree(&root, &scratch.path().join("outside")).unwrap();

    // when
    let (all, errors) = watched_dirs(&root, &root, 0);
    let (below_a, _) = watched_dirs(&root, &root.join("a"), 0);
    let (nested, _) = watched_dirs(&root, &root.join("nested"), 0);
    let (agents, _) = watched_dirs(&root, &root.join(".claude/worktrees/agent"), 0);

    // then
    assert_eq!(errors, []);
    assert_eq!(
        names(&root, &all),
        ["", ".claude", ".claude/notes", "a", "a/b", "ignored"]
    );
    assert_eq!(names(&root, &below_a), ["a", "a/b"]);
    assert!(nested.is_empty());
    assert!(agents.is_empty());
    let adapter = FsSourceTree::new(InlinePool, FsConfig::default());
    let listing = block_on(adapter.list(&uri(&root), ListMode::Paths)).unwrap();
    for file in &listing.files {
        let dir = root.join(file.path.as_str());
        let dir = dir.parent().unwrap();
        assert!(
            all.iter().any(|d| d == dir),
            "{dir:?} holds a listed file but is not watched"
        );
    }
}

/// Linux only: on macOS one recursive FSEvents stream covers the whole root (`watch`'s doc), so a
/// nested worktree's changes are hinted there and filtered by the reconcile.
#[cfg(not(target_os = "macos"))]
#[test]
fn should_not_hint_a_change_when_it_is_inside_a_nested_worktree() {
    use std::fs;
    use std::time::Duration;

    use jfl_application::source_tree::{Hint, Hints};
    use jfl_domain::RelPath;
    use jfl_testkit::poll::wait_until;

    /// A deadline no healthy watcher comes near; a passing test returns at the hint.
    const GENEROUS: Duration = Duration::from_secs(20);

    // given
    let scratch = Scratch::new("watched-nested");
    let root = scratch.path().join("root");
    tree(&root, &scratch.path().join("outside")).unwrap();
    let adapter = FsSourceTree::new(InlinePool, FsConfig::default());
    let mut watch = block_on(adapter.watch(&uri(&root))).unwrap();

    // when
    fs::write(root.join("nested/src/Changed.java"), b"class C {}").unwrap();
    fs::write(root.join("build/classes/B.class"), b"").unwrap();
    write(&root, "a/Marker.java", b"class M {}").unwrap();

    // then
    let marker = Hint::Changed(RelPath::new("a/Marker.java").unwrap());
    let mut seen = Vec::new();
    wait_until(GENEROUS, "the hint for a/Marker.java", || {
        while let Some(hint) = watch.try_next() {
            let done = hint == marker;
            seen.push(hint);
            if done {
                return true;
            }
        }
        false
    })
    .unwrap();
    assert_eq!(seen, [marker], "only the marker is hinted");
}

/// A directory the watch cannot read or watch is a rescan that says the watch is degraded, never
/// skipped. A superuser reads a `chmod 000` directory, so then the directory is simply watched;
/// whichever it is, the outcome must agree with whether the directory can be read.
#[test]
fn should_report_a_degraded_watch_when_a_directory_cannot_be_watched() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    use jfl_application::source_tree::{Hint, Hints};

    // given
    let scratch = Scratch::new("watched-locked");
    let root = scratch.path().join("root");
    write(&root, "locked/inner/L.java", b"class L {}").unwrap();
    let locked = root.join("locked");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    let readable = fs::read_dir(&locked).is_ok();
    let adapter = FsSourceTree::new(InlinePool, FsConfig::default());

    // when
    let watch = block_on(adapter.watch(&uri(&root)));
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();

    // then
    let mut watch = watch.unwrap();
    let first = watch.try_next();
    let degraded = matches!(&first, Some(Hint::Rescan(r)) if r.reasons.degrade_the_watch());
    assert_eq!(
        degraded, !readable,
        "readable: {readable}, first hint: {first:?}"
    );
}

/// The async take, the view service's (`Hints::next_ready`), watches a new directory on the
/// blocking pool, never on the caller's thread (fnd §4.4 rule 3); a future dropped while
/// the pool works loses the directory neither from the watch nor from the order: the next take
/// watches it before it hands out its hint.
#[cfg(not(target_os = "macos"))]
#[test]
fn should_watch_a_new_directory_on_the_pool_before_its_hint_when_next_ready_is_dropped_during_the_settle()
 {
    use std::fs;
    use std::pin::pin;
    use std::task::{Context, Poll, Waker};
    use std::time::Duration;

    use jfl_application::source_tree::{Hint, Hints};
    use jfl_domain::RelPath;
    use jfl_testkit::exec::GatedPool;
    use jfl_testkit::poll::wait_until;

    /// A deadline no healthy watcher comes near; a passing test returns at the hint.
    const GENEROUS: Duration = Duration::from_secs(20);

    // given: a quiet watch on a pool that never runs a job
    let scratch = Scratch::new("watched-settle-pool");
    let root = scratch.path().join("root");
    write(&root, "A.java", b"class A {}").unwrap();
    let pool = GatedPool::default();
    let adapter = FsSourceTree::new(pool.clone(), FsConfig::default());
    let mut watch = adapter.watch_blocking(&uri(&root)).unwrap();
    assert_eq!(watch.try_next(), None, "a quiet tree before the change");

    // when: a directory is created, and `next_ready` meets it pending, then is dropped; the
    // blocking take then takes over, and a file is written into the new directory
    fs::create_dir(root.join("sub")).unwrap();
    let mut cx = Context::from_waker(Waker::noop());
    wait_until(GENEROUS, "next_ready waiting on the settle", || {
        let mut ready = pin!(watch.next_ready());
        match ready.as_mut().poll(&mut cx) {
            Poll::Ready(None) => false,
            Poll::Ready(Some(hint)) => panic!("handed out before the pool watched it: {hint:?}"),
            Poll::Pending => true,
        }
    })
    .unwrap();
    let started = pool.started();
    let after_the_drop = watch.try_next();
    fs::write(root.join("sub/B.java"), b"class B {}").unwrap();
    let written = Hint::Changed(RelPath::new("sub/B.java").unwrap());
    let mut seen = Vec::new();
    let heard = wait_until(GENEROUS, "the hint for sub/B.java", || {
        while let Some(hint) = watch.try_next() {
            let done = hint == written;
            seen.push(hint);
            if done {
                return true;
            }
        }
        false
    });

    // then: the settle went to the pool; the directory's hint came next, and it was watched
    assert_eq!(started, 1);
    assert_eq!(
        after_the_drop,
        Some(Hint::Changed(RelPath::new("sub").unwrap()))
    );
    assert!(heard.is_ok(), "{seen:?}");
    assert_eq!(seen.last(), Some(&written), "{seen:?}");
}

/// A deadline no healthy watcher comes near; a passing test returns at the hint.
#[cfg(test)]
const GENEROUS: Duration = Duration::from_secs(20);

/// A watch, and the cookies written below its root.
#[cfg(test)]
struct Cookies {
    root: PathBuf,
    adapter: FsSourceTree<InlinePool>,
    watch: FsWatch<InlinePool>,
    stamp: u64,
}

#[cfg(test)]
impl Cookies {
    /// The watch of `root`, which has handed out all that it had to say of before.
    fn new(root: PathBuf) -> Self {
        let adapter = FsSourceTree::new(InlinePool, FsConfig::default());
        let watch = block_on(adapter.watch(&uri(&root))).unwrap();
        let mut cookies = Self {
            root,
            adapter,
            watch,
            stamp: 0,
        };
        cookies.before_the_next();
        cookies
    }

    /// The hints that come before that of a cookie written now.
    fn before_the_next(&mut self) -> Vec<Hint> {
        self.stamp = self.stamp.saturating_add(1);
        let cookie = cookie_name("t", self.stamp, 0).unwrap();
        block_on(self.adapter.write_cookie(&uri(&self.root), &cookie)).unwrap();
        let cookie = Hint::Changed(cookie);
        let mut seen = Vec::new();
        wait_until(GENEROUS, "the cookie's hint", || {
            while let Some(hint) = self.watch.try_next() {
                if hint == cookie {
                    return true;
                }
                seen.push(hint);
            }
            false
        })
        .unwrap();
        seen
    }
}

/// Whether one of `hints` says that the file `name` may have changed.
#[cfg(test)]
fn tells_of(hints: &[Hint], name: &str) -> bool {
    hints.iter().any(|hint| match hint {
        Hint::Changed(path) => path.as_str() == name,
        Hint::Rescan(_) => true,
        Hint::Beside(_) => false,
    })
}

/// What an answer rests on of a build file (`doc/formal-models.md`, `looks`): the event of a write comes before that
/// of a cookie written after it, and not only once the writer closes the file. inotify does so at each write. **Not on macOS:**
/// there this failed on 2026-12-31, the cookie's hint came and the write's did not (`LATE_EVENTS`), so a build
/// file's own stat has to say that it is unchanged, and not the watch.
#[cfg(not(target_os = "macos"))]
#[test]
fn should_hint_a_write_before_a_later_cookie_when_the_file_is_still_open() {
    // given
    let scratch = Scratch::new("watched-open-file");
    let root = scratch.path().join("root");
    write(&root, ".git/HEAD", b"").unwrap();
    write(&root, "build.gradle", b"// a\n").unwrap();
    let mut cookies = Cookies::new(root.clone());

    // when: a write, whose file stays open while the cookie is written and comes back
    let path = root.join("build.gradle");
    let mut open = OpenOptions::new().append(true).open(path).unwrap();
    open.write_all(b"// b\n").unwrap();
    let before_the_cookie = cookies.before_the_next();
    drop(open);

    // then
    assert!(
        tells_of(&before_the_cookie, "build.gradle"),
        "{before_the_cookie:?}"
    );
}

/// What every answer rests on, on each system: the event of a write comes before that of a cookie written after the
/// writer closed the file.
#[test]
fn should_hint_a_write_before_a_later_cookie_when_the_file_was_closed() {
    // given: fifty files
    let scratch = Scratch::new("watched-closed-file");
    let root = scratch.path().join("root");
    write(&root, ".git/HEAD", b"").unwrap();
    let names: Vec<String> = (0..50).map(|i| format!("a/A{i}.java")).collect();
    for name in &names {
        write(&root, name, b"class A {}\n").unwrap();
    }
    let mut cookies = Cookies::new(root.clone());

    // when: each is appended to in place and closed, and then a cookie is written
    let untold: Vec<&String> = names
        .iter()
        .filter(|name| {
            let path = root.join(name);
            let mut open = OpenOptions::new().append(true).open(path).unwrap();
            open.write_all(b"// b\n").unwrap();
            drop(open);
            !tells_of(&cookies.before_the_next(), name)
        })
        .collect();

    // then
    assert!(untold.is_empty(), "{untold:?}");
}

/// Batches of directories registered in one call (inotify; under FSEvents one stream covers the
/// root and nothing is registered this way).
#[cfg(test)]
#[cfg(not(target_os = "macos"))]
mod batches {
    use std::collections::BTreeSet;
    use std::fs;
    use std::os::unix::fs::{PermissionsExt, symlink};
    use std::path::{Path, PathBuf};
    use std::sync::mpsc::{Receiver, sync_channel};
    use std::time::Duration;

    use jfl_adapter_fs::watch::{WATCH_BATCH, register};
    use jfl_application::source_tree::WatchErrorKind;
    use jfl_testkit::poll::wait_until;
    use notify::{
        Config, Error, ErrorKind, Event, EventHandler, PathOp, RecommendedWatcher, RecursiveMode,
        UpdatePathsError, Watcher, WatcherKind,
    };

    use super::support::Scratch;

    /// A deadline no healthy watcher comes near; a passing test returns at the event.
    const GENEROUS: Duration = Duration::from_secs(20);

    fn real() -> (RecommendedWatcher, Receiver<notify::Result<Event>>) {
        // More than any test here raises, so the backend's thread never waits for room.
        let (events, received) = sync_channel(65_536);
        let events = move |event| events.send(event).unwrap_or_default();
        let watcher = RecommendedWatcher::new(events, Config::default()).unwrap();
        (watcher, received)
    }

    /// The directories `watcher` says it watches.
    fn held(watcher: &RecommendedWatcher) -> BTreeSet<PathBuf> {
        let paths = watcher.watched_paths().unwrap();
        paths.into_iter().map(|w| w.path).collect()
    }

    fn made(root: &Path, names: impl IntoIterator<Item = String>) -> Vec<PathBuf> {
        let dirs: Vec<PathBuf> = names.into_iter().map(|n| root.join(n)).collect();
        for dir in &dirs {
            fs::create_dir_all(dir).unwrap();
        }
        dirs
    }

    /// Waits until an event names `path`; every path named up to then, in order.
    fn heard(events: &Receiver<notify::Result<Event>>, path: &Path) -> Vec<PathBuf> {
        let mut seen = Vec::new();
        wait_until(GENEROUS, "the event at the path", || {
            for event in events.try_iter() {
                seen.extend(event.unwrap().paths);
            }
            seen.iter().any(|p| p == path)
        })
        .unwrap();
        seen
    }

    #[test]
    fn should_watch_every_directory_when_a_tree_takes_several_batches() {
        // given
        let scratch = Scratch::new("batch-several");
        let count = 2 * WATCH_BATCH + 3;
        let dirs = made(scratch.path(), (0..count).map(|n| format!("d{n:04}")));
        let (mut watcher, _events) = real();

        // when
        let (watched, failures) = register(&mut watcher, &dirs);

        // then
        assert_eq!(failures, []);
        assert_eq!(watched, dirs);
        assert_eq!(held(&watcher), dirs.into_iter().collect());
    }

    #[test]
    fn should_watch_every_other_directory_when_some_of_a_batch_cannot_be() {
        // given: named by the walk and since removed, made unreadable, replaced by a link to
        // nothing and by a link to a directory
        let scratch = Scratch::new("batch-some");
        let root = scratch.path();
        let names = ["a", "gone", "b", "locked", "c", "dangling", "linked", "d"];
        let dirs = made(root, names.map(str::to_owned));
        for name in ["gone", "dangling", "linked"] {
            fs::remove_dir(root.join(name)).unwrap();
        }
        symlink(root.join("nowhere"), root.join("dangling")).unwrap();
        symlink(root.join("a"), root.join("linked")).unwrap();
        let locked = root.join("locked");
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
        let readable = fs::read_dir(&locked).is_ok();
        let (mut watcher, events) = real();

        // when
        let (watched, failures) = register(&mut watcher, &dirs);
        fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();

        // then: exactly what the backend holds; a superuser reads the locked one
        let watched: BTreeSet<PathBuf> = watched.into_iter().map(Path::to_path_buf).collect();
        assert_eq!(watched, held(&watcher));
        for name in ["a", "b", "c", "d"] {
            assert!(watched.contains(&root.join(name)), "{name}");
        }
        assert!(!watched.contains(&root.join("gone")));
        assert!(!watched.contains(&root.join("dangling")));
        assert_eq!(watched.contains(&locked), readable);
        assert_eq!(failures.is_empty(), readable, "{failures:?}");
        fs::write(root.join("d/D.java"), b"").unwrap();
        heard(&events, &root.join("d/D.java"));
    }

    /// Watches in memory: a batch applies `applied` of its directories, then fails naming none;
    /// a directory in `refused` cannot be watched by itself, and at most `limit` can be at all.
    struct Scripted {
        applied: Option<usize>,
        refused: Option<PathBuf>,
        limit: usize,
        held: BTreeSet<PathBuf>,
        calls: usize,
    }

    impl Watcher for Scripted {
        fn new<F: EventHandler>(_: F, _: Config) -> notify::Result<Self> {
            Err(Error::generic("made by the test"))
        }
        fn watch(&mut self, path: &Path, _: RecursiveMode) -> notify::Result<()> {
            self.calls = self.calls.saturating_add(1);
            if self.refused.as_deref() == Some(path) {
                return Err(Error::io(std::io::ErrorKind::PermissionDenied.into()));
            }
            if self.held.len() >= self.limit && !self.held.contains(path) {
                return Err(Error::new(ErrorKind::MaxFilesWatch));
            }
            self.held.insert(path.to_path_buf());
            Ok(())
        }
        fn update_paths(&mut self, ops: Vec<PathOp>) -> Result<(), UpdatePathsError> {
            let mut ops = ops.into_iter();
            for op in ops.by_ref().take(self.applied.unwrap_or(usize::MAX)) {
                if let Err(error) = self.watch(op.as_path(), RecursiveMode::NonRecursive) {
                    return Err(UpdatePathsError::new(error, Some(op), ops.collect()));
                }
            }
            match self.applied {
                Some(_) => Err(UpdatePathsError::new(
                    Error::generic("the batch's fate is unknown"),
                    None,
                    Vec::new(),
                )),
                None => Ok(()),
            }
        }
        fn unwatch(&mut self, path: &Path) -> notify::Result<()> {
            self.held.remove(path);
            Ok(())
        }
        fn kind() -> WatcherKind {
            WatcherKind::NullWatcher
        }
    }

    #[test]
    fn should_count_only_its_own_answer_when_a_batch_fails_without_saying_where() {
        // given: one directory applied, and another that cannot be watched
        let dirs = ["/w/a", "/w/b", "/w/c", "/w/d"].map(PathBuf::from);
        let mut watcher = Scripted {
            applied: Some(1),
            refused: Some(PathBuf::from("/w/c")),
            limit: usize::MAX,
            held: BTreeSet::new(),
            calls: 0,
        };

        // when
        let (watched, failures) = register(&mut watcher, &dirs);

        // then
        assert_eq!(watched, ["/w/a", "/w/b", "/w/d"].map(Path::new));
        assert_eq!(failures, [WatchErrorKind::Io]);
    }

    #[test]
    fn should_watch_up_to_the_limit_when_it_is_met_inside_a_batch() {
        // given: a limit in the second batch of three
        let (count, limit) = (3 * WATCH_BATCH, WATCH_BATCH + 44);
        let dirs: Vec<PathBuf> = (0..count).map(|n| format!("/w/{n:04}").into()).collect();
        let mut watcher = Scripted {
            applied: None,
            refused: None,
            limit,
            held: BTreeSet::new(),
            calls: 0,
        };

        // when
        let (watched, failures) = register(&mut watcher, &dirs);

        // then: what is watched is counted, every other one is a failure, and each directory is
        // tried twice at most
        assert_eq!(watched, dirs[..limit]);
        assert_eq!(failures, vec![WatchErrorKind::LimitReached; count - limit]);
        assert!(watcher.calls <= 2 * count, "{} calls", watcher.calls);
    }

    /// The real backend, its batch cut in two with `between` run after the first half: what
    /// another process may do while a batch is registered, at a place the test chooses.
    struct CutInTwo<F: FnMut()> {
        inner: RecommendedWatcher,
        at: usize,
        between: Option<F>,
    }

    impl<F: FnMut()> Watcher for CutInTwo<F> {
        fn new<H: EventHandler>(_: H, _: Config) -> notify::Result<Self> {
            Err(Error::generic("made by the test"))
        }
        fn watch(&mut self, path: &Path, mode: RecursiveMode) -> notify::Result<()> {
            self.inner.watch(path, mode)
        }
        fn update_paths(&mut self, mut ops: Vec<PathOp>) -> Result<(), UpdatePathsError> {
            if let Some(mut between) = self.between.take() {
                let rest = ops.split_off(self.at);
                self.inner.update_paths(ops)?;
                between();
                return self.inner.update_paths(rest);
            }
            self.inner.update_paths(ops)
        }
        fn unwatch(&mut self, path: &Path) -> notify::Result<()> {
            self.inner.unwatch(path)
        }
        fn kind() -> WatcherKind {
            RecommendedWatcher::kind()
        }
    }

    #[test]
    fn should_hear_what_happens_below_a_registered_directory_when_its_batch_is_under_way() {
        // given: with the root and `a` registered, a directory is made in `a`, `b` is deleted and
        // `c` replaced by another directory
        let scratch = Scratch::new("batch-under-way");
        let root = scratch.path().to_path_buf();
        let mut dirs = vec![root.clone()];
        dirs.extend(made(&root, ["a", "b", "c", "d"].map(str::to_owned)));
        let (inner, events) = real();
        let changed = root.clone();
        let mut watcher = CutInTwo {
            inner,
            at: 2,
            between: Some(move || {
                fs::create_dir(changed.join("a/new")).unwrap();
                fs::remove_dir(changed.join("b")).unwrap();
                fs::rename(changed.join("c"), changed.join("a/moved")).unwrap();
                fs::create_dir(changed.join("c")).unwrap();
            }),
        };

        // when
        let (watched, failures) = register(&mut watcher, &dirs);

        // then: each is an event of a directory already registered, so each is settled as new
        assert_eq!(failures, []);
        assert!(!watched.contains(&root.join("b").as_path()));
        assert!(watched.contains(&root.join("d").as_path()));
        fs::write(root.join("d/last"), b"").unwrap();
        let seen = heard(&events, &root.join("d/last"));
        for path in ["a/new", "b", "c"] {
            assert!(seen.contains(&root.join(path)), "{path}: {seen:?}");
        }
    }

    #[test]
    fn should_hint_changes_in_their_order_when_batches_are_registered_between_them() {
        // given
        let scratch = Scratch::new("batch-order");
        let root = scratch.path();
        let dirs = made(root, (0..WATCH_BATCH).map(|n| format!("d{n:03}")));
        let (mut watcher, events) = real();
        assert_eq!(register(&mut watcher, &dirs).1, []);

        // when: a change, a batch, then a change that must not be heard before it
        let mut made = Vec::new();
        for round in 0..20 {
            for (dir, when) in [("d000", "before"), ("d255", "after")] {
                let file = root.join(dir).join(format!("{when}{round:02}"));
                fs::write(&file, b"").unwrap();
                made.push(file);
                if when == "before" {
                    assert_eq!(register(&mut watcher, &dirs).1, []);
                }
            }
        }

        // then
        let mut seen = heard(&events, made.last().unwrap());
        seen.dedup();
        assert_eq!(seen, made);
    }
}
