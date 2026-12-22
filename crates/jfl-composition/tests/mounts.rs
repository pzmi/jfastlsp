//! A filesystem mounted inside a watched view (IDX-22; plan §4.3, ADR 0014): the view service over
//! the real adapters the daemon wires (the fs tree and its inotify watch, the git probe, the Java
//! indexer; the summary store in memory), its deadlines on the daemon's runtime and clock, in a
//! real Git worktree in a scratch directory. inotify has no mount event, so what makes the view
//! lose its watch is the watch's check of its mount table before it hands out a hint
//! (`jfl_adapter_fs::mounts`); the re-watch's listing then records the tmpfs as another
//! filesystem, and every answer says the module is partly indexed. The views model's
//! `remountInsideAView` is the same sequence (`formal/views.qnt`).
//!
//! These tests mount a filesystem, which needs root or a user namespace (`CAP_SYS_ADMIN` in it):
//! their target compiles to nothing without the `mount-tests` feature, and `just mount-tests`
//! builds and runs them in a user and mount namespace (Linux); ci.yml's `mounts` job runs that
//! recipe. Without either they fail, never skip.
//!
//! The watch-level tests (`should_hand_out_*`, `should_hint_*`) exercise `jfl-adapter-fs` alone,
//! whose own `tests/` would be their lowest level; they sit here so every test that mounts is in
//! one target, behind one feature and one recipe, rather than a second root-only target in the
//! adapter's crate.

#![cfg(all(target_os = "linux", feature = "mount-tests"))]

use std::future::Future as _;

use jfl_application::source_tree::{Hint, Hints as _};
use jfl_domain::RelPath;
use jfl_testkit::fixtures::mount::Mounted;

use given::{SETTLE, World, first_hint_after, gated_watch, partly_indexed, scratch};
use jfl_testkit::exec::GatedPool;
use jfl_testkit::poll::wait_until;

/// The world the tests run in: kept apart so clippy reads it as test code.
#[cfg(test)]
mod given {
    use std::collections::BTreeMap;
    use std::path::Path;
    use std::sync::Arc;
    use std::time::Duration;

    use jfl_adapter_fs::watch::FsWatch;
    use jfl_adapter_fs::{FsConfig, FsSourceTree};
    use jfl_adapter_git::{GitConfig, GitRepoProbe};
    use jfl_adapter_store::Blake3;
    use jfl_application::source_tree::{Hint, Hints as _};
    use jfl_application::{
        Answer, BlockingPool, CountingClock, ServiceConfig, Summary, ViewService,
    };
    use jfl_composition::daemon::ports::{SystemClock, TokioPool, runtime};
    use jfl_composition::languages::{self, Indexers};
    use jfl_domain::{FileUri, IncompleteReason, ModuleName};
    use jfl_testkit::exec::{GatedPool, InlinePool};
    use jfl_testkit::fakes::summary_store::{Backing, MemorySummaryStore};
    use jfl_testkit::fixtures::ScratchDir;
    use jfl_testkit::fixtures::git::Repo;
    use jfl_testkit::poll::wait_until;

    type Service<P> = ViewService<
        FsSourceTree<P>,
        GitRepoProbe<P>,
        Indexers<P>,
        MemorySummaryStore,
        SystemClock,
        Blake3,
    >;

    /// How long a test waits for the view to settle into the answer it expects.
    pub(super) const SETTLE: Duration = Duration::from_secs(30);

    /// The daemon's runtime, and a view service over the real adapters on its blocking pool, or on
    /// `P`.
    pub(super) struct World<P: BlockingPool + Clone = TokioPool> {
        runtime: tokio::runtime::Runtime,
        service: Service<P>,
        file: FileUri,
    }

    impl World {
        /// A worktree at `root` holding `src/A.java` and an empty directory `mnt`.
        pub(super) fn new(root: &Path) -> Self {
            let runtime = runtime().unwrap();
            let pool = {
                let _entered = runtime.enter();
                TokioPool::current().unwrap()
            };
            Self::on(root, runtime, pool)
        }
    }

    impl World<InlinePool> {
        /// [`World::new`]'s, each job run where it is asked for: a look at the roots is back at once.
        pub(super) fn inline(root: &Path) -> Self {
            Self::on(root, runtime().unwrap(), InlinePool)
        }
    }

    impl<P: BlockingPool + Clone> World<P> {
        fn on(root: &Path, runtime: tokio::runtime::Runtime, pool: P) -> Self {
            Repo::init(root, &[("src/A.java", b"package src;\nclass A {}\n")]).unwrap();
            std::fs::create_dir_all(root.join("mnt")).unwrap();
            let store = MemorySummaryStore::open(
                Backing::new(),
                1 << 30,
                Arc::new(CountingClock::default()),
            );
            let service = ViewService::new(
                (
                    FsSourceTree::new(pool.clone(), FsConfig::default()),
                    GitRepoProbe::new(pool.clone(), GitConfig::default()),
                    languages::indexers(pool).unwrap(),
                    store,
                ),
                SystemClock,
                Blake3::default(),
                ServiceConfig::new("t22"),
            );
            let file = FileUri::from_path(&root.join("src/A.java").to_string_lossy()).unwrap();
            Self {
                runtime,
                service,
                file,
            }
        }

        /// Closes the views whose roots went, as the daemon's tick does; how many.
        pub(super) fn close_gone(&mut self) -> usize {
            self.service.close_gone().unwrap()
        }

        /// One request on `src/A.java`, its pin let go: whether it was complete, and its reasons.
        pub(super) fn ask(&mut self) -> (bool, Vec<IncompleteReason>) {
            let answer: Answer = self
                .runtime
                .block_on(self.service.request(&self.file))
                .unwrap();
            self.service.finish(answer.id).unwrap();
            (
                answer.completeness.is_complete(),
                answer.completeness.reasons().to_vec(),
            )
        }

        /// One request on `src/A.java`: whether it was complete, and the names each file of the
        /// worktree declares.
        pub(super) fn declared(&mut self) -> (bool, BTreeMap<String, Vec<String>>) {
            let answer = self
                .runtime
                .block_on(self.service.request(&self.file))
                .unwrap();
            self.service.finish(answer.id).unwrap();
            let files = answer.generation.index.iter().filter_map(|(path, entry)| {
                let Some(Summary::Indexed { summary, .. }) = &entry.summary else {
                    return None;
                };
                let names = summary.declarations();
                let names = names.map(|(_, d)| summary.str(d.name).to_owned());
                Some((path.as_str().to_owned(), names.collect()))
            });
            (answer.completeness.is_complete(), files.collect())
        }

        /// Asks at once after a change and until an answer is complete: every complete answer has
        /// to declare `want` in `path` (`None`: not to hold it).
        pub(super) fn complete_only_with(&mut self, path: &str, want: Option<&str>) {
            let waited = wait_until(SETTLE, "a complete answer", || {
                let (complete, files) = self.declared();
                let found = files.get(path).map(|names| names.join(" "));
                assert!(
                    !complete || found.as_deref() == want,
                    "complete with {found:?} in {path}, the disk has {want:?}"
                );
                complete
            });
            waited.unwrap();
        }

        /// Asks until an answer is complete, or for at most [`SETTLE`]; every answer, in order.
        pub(super) fn ask_until_complete(&mut self) -> Vec<(bool, Vec<IncompleteReason>)> {
            let mut seen = Vec::new();
            let waited = wait_until(SETTLE, "a complete answer", || {
                let answer = self.ask();
                let complete = answer.0;
                seen.push(answer);
                complete
            });
            waited.map_err(|e| format!("{e}: {seen:?}")).unwrap();
            seen
        }

        /// Asks until an answer names the tmpfs as unindexed or claims to be complete (which the
        /// caller then refuses), for at most [`SETTLE`]; every answer, in order.
        pub(super) fn ask_until_partly_indexed(&mut self) -> Vec<(bool, Vec<IncompleteReason>)> {
            let mut seen = Vec::new();
            let waited = wait_until(SETTLE, "an answer naming the other filesystem", || {
                let answer = self.ask();
                let decided = answer.0 || answer.1.contains(&partly_indexed());
                seen.push(answer);
                decided
            });
            waited.map_err(|e| format!("{e}: {seen:?}")).unwrap();
            seen
        }
    }

    /// `src/A.java` indexed, the tmpfs a gap of the listing: one of two.
    pub(super) fn partly_indexed() -> IncompleteReason {
        IncompleteReason::ModulePartlyIndexed {
            module: ModuleName::worktree(),
            indexed: 1,
            files: 2,
        }
    }

    pub(super) fn scratch(name: &str) -> ScratchDir {
        ScratchDir::new(Path::new(env!("CARGO_TARGET_TMPDIR")), name).unwrap()
    }

    /// The first hint a live watch of `root` hands out after `change`, waiting for one.
    pub(super) fn first_hint_after(root: &Path, change: impl FnOnce()) -> Hint {
        let tree = FsSourceTree::new(InlinePool, FsConfig::default());
        let mut watch = tree
            .watch_blocking(&FileUri::from_path(&root.to_string_lossy()).unwrap())
            .unwrap();
        assert_eq!(watch.try_next(), None, "a quiet tree before the change");
        change();
        std::fs::write(root.join("src/B.java"), b"class B {}\n").unwrap();
        let mut hint = None;
        wait_until(SETTLE, "a hint", || {
            hint = watch.try_next();
            hint.is_some()
        })
        .unwrap();
        hint.unwrap()
    }

    /// A watch of `root` on a [`GatedPool`], quiet before the test changes anything.
    pub(super) fn gated_watch(root: &Path, pool: &GatedPool) -> FsWatch<GatedPool> {
        let tree = FsSourceTree::new(pool.clone(), FsConfig::default());
        let mut watch = tree
            .watch_blocking(&FileUri::from_path(&root.to_string_lossy()).unwrap())
            .unwrap();
        assert_eq!(watch.try_next(), None, "a quiet tree before the change");
        watch
    }
}

#[test]
fn should_answer_incomplete_naming_the_other_filesystem_when_a_tmpfs_is_mounted_inside_the_view_after_its_listing()
 {
    // given: a watched view, listed and complete
    let dir = scratch("mount-after-listing");
    let root = dir.path().join("wt");
    let mut world = World::new(&root);
    world.ask_until_complete();

    // when: a tmpfs mounted at `mnt`, which raises no inotify event, and a source written in it
    let tmpfs = Mounted::tmpfs(&root.join("mnt")).unwrap();
    std::fs::write(root.join("mnt/R.java"), b"class R {}\n").unwrap();
    let seen = world.ask_until_partly_indexed();

    // then: no answer after the mount is complete, and the other filesystem is named
    assert!(seen.iter().all(|(complete, _)| !complete), "{seen:?}");
    assert!(
        seen.last()
            .is_some_and(|(_, why)| why.contains(&partly_indexed()))
    );
    tmpfs.unmount().unwrap();
}

#[test]
fn should_answer_incomplete_after_the_remount_when_a_mount_is_unmounted_rewatched_and_mounted_again()
 {
    // given: a view opened over a mounted tmpfs: partly indexed from its first listing
    let dir = scratch("remount");
    let root = dir.path().join("wt");
    let mut world = World::new(&root);
    let tmpfs = Mounted::tmpfs(&root.join("mnt")).unwrap();
    std::fs::write(root.join("mnt/R.java"), b"class R {}\n").unwrap();
    let opened = world.ask_until_partly_indexed();

    // when: unmounted (a lost watch: the view re-watches, rescans and is complete again), then
    // mounted again
    tmpfs.unmount().unwrap();
    let unmounted = world.ask_until_complete();
    let tmpfs = Mounted::tmpfs(&root.join("mnt")).unwrap();
    std::fs::write(root.join("mnt/R.java"), b"class R {}\n").unwrap();
    let remounted = world.ask_until_partly_indexed();

    // then: complete only while nothing was mounted; after the remount, never
    assert!(opened.iter().all(|(complete, _)| !complete), "{opened:?}");
    assert!(
        opened
            .last()
            .is_some_and(|(_, why)| why.contains(&partly_indexed()))
    );
    assert!(unmounted.last().is_some_and(|(complete, _)| *complete));
    assert!(
        remounted.iter().all(|(complete, _)| !complete),
        "{remounted:?}"
    );
    assert!(
        remounted
            .last()
            .is_some_and(|(_, why)| why.contains(&partly_indexed()))
    );
    tmpfs.unmount().unwrap();
}

#[test]
fn should_hold_each_write_when_a_file_is_mounted_alone_over_one_of_the_view_s() {
    // given: a file outside the view mounted over one in it, on the same filesystem
    let dir = scratch("mounted-file");
    let root = dir.path().join("wt");
    let mut world = World::new(&root);
    let (source, point) = (dir.path().join("M.java"), root.join("src/M.java"));
    std::fs::write(&source, b"class M {}\n").unwrap();
    std::fs::write(&point, b"class Hidden {}\n").unwrap();
    world.complete_only_with("src/M.java", Some("Hidden"));
    let mount = Mounted::bind_file(&source, &point).unwrap();
    world.complete_only_with("src/M.java", Some("M"));

    // when: written at its source
    std::fs::write(&source, b"class Source {}\n").unwrap();

    // then: held, and so is a write through the view's own path, which raises no event either,
    // and what the unmount shows again
    world.complete_only_with("src/M.java", Some("Source"));
    std::fs::write(&point, b"class Point {}\n").unwrap();
    world.complete_only_with("src/M.java", Some("Point"));
    mount.unmount().unwrap();
    world.complete_only_with("src/M.java", Some("Hidden"));
}

#[test]
fn should_hint_nothing_when_a_mounted_file_is_written_through_the_view_s_own_path() {
    // given: what the test above rests on: only the later, ordinary write is hinted
    let dir = scratch("mounted-file-hints");
    let root = dir.path().join("wt");
    std::fs::create_dir_all(root.join("src")).unwrap();
    let (source, point) = (dir.path().join("M.java"), root.join("src/M.java"));
    std::fs::write(&source, b"class M {}\n").unwrap();
    std::fs::write(&point, b"class Hidden {}\n").unwrap();
    let mount = Mounted::bind_file(&source, &point).unwrap();

    // when
    let hint = first_hint_after(&root, || {
        std::fs::write(&point, b"class Point {}\n").unwrap();
    });

    // then
    assert_eq!(hint, Hint::Changed(RelPath::new("src/B.java").unwrap()));
    mount.unmount().unwrap();
}

#[test]
fn should_hold_what_the_rules_admit_when_a_mounted_ignore_file_is_written_at_its_source() {
    // given
    let dir = scratch("mounted-rules");
    let root = dir.path().join("wt");
    let mut world = World::new(&root);
    let source = dir.path().join("rules");
    std::fs::write(&source, b"S.java\n").unwrap();
    std::fs::write(root.join("src/.gitignore"), b"").unwrap();
    std::fs::write(root.join("src/S.java"), b"class S {}\n").unwrap();
    world.complete_only_with("src/S.java", Some("S"));
    let mount = Mounted::bind_file(&source, &root.join("src/.gitignore")).unwrap();
    world.complete_only_with("src/S.java", None);

    // when
    std::fs::write(&source, b"T.java\n").unwrap();

    // then
    world.complete_only_with("src/S.java", Some("S"));
    mount.unmount().unwrap();
}

#[test]
fn should_never_be_complete_when_a_mounted_file_is_of_another_filesystem() {
    // given
    let dir = scratch("mounted-far");
    let root = dir.path().join("wt");
    let mut world = World::new(&root);
    let far = dir.path().join("far");
    std::fs::create_dir_all(&far).unwrap();
    let tmpfs = Mounted::tmpfs(&far).unwrap();
    std::fs::write(far.join("M.java"), b"class M {}\n").unwrap();
    std::fs::write(root.join("src/M.java"), b"class Hidden {}\n").unwrap();
    world.ask_until_complete();

    // when
    let mount = Mounted::bind_file(&far.join("M.java"), &root.join("src/M.java")).unwrap();
    let answers: Vec<_> = (0..5).map(|_| world.ask()).collect();

    // then
    assert!(answers.iter().all(|(complete, _)| !complete), "{answers:?}");
    mount.unmount().unwrap();
    tmpfs.unmount().unwrap();
}

#[test]
fn should_hand_out_a_lost_watch_before_a_later_write_when_a_tmpfs_is_mounted_under_the_root() {
    // given
    let dir = scratch("watch-mount");
    let root = dir.path().join("wt");
    World::new(&root);
    let mut tmpfs = None;

    // when: a tmpfs mounted at `mnt`, then a file written beside it
    let hint = first_hint_after(&root, || {
        tmpfs = Some(Mounted::tmpfs(&root.join("mnt")).unwrap());
    });

    // then: the watch is lost before the write is hinted
    assert!(
        matches!(&hint, Hint::Rescan(r) if r.reasons.degrade_the_watch()),
        "{hint:?}"
    );
    tmpfs.map(Mounted::unmount).transpose().unwrap();
}

#[test]
fn should_hint_the_write_and_keep_the_watch_when_a_tmpfs_is_mounted_outside_the_root() {
    // given
    let dir = scratch("watch-mount-outside");
    let root = dir.path().join("wt");
    World::new(&root);
    std::fs::create_dir_all(dir.path().join("beside")).unwrap();
    let mut tmpfs = None;

    // when: a tmpfs mounted beside the root, then a file written in it
    let hint = first_hint_after(&root, || {
        tmpfs = Some(Mounted::tmpfs(&dir.path().join("beside")).unwrap());
    });

    // then: the mount table changed, but nothing bearing on the root did
    assert_eq!(hint, Hint::Changed(RelPath::new("src/B.java").unwrap()));
    tmpfs.map(Mounted::unmount).transpose().unwrap();
}

#[test]
fn should_hand_out_a_lost_watch_before_a_later_write_when_an_ancestor_of_the_root_is_mounted_over()
{
    // given
    let dir = scratch("watch-mount-above");
    let root = dir.path().join("wt");
    World::new(&root);
    let mut bound = None;

    // when: the root's parent bound over itself (the same inodes: the watch still hears the
    // write), then a file written in the root
    let hint = first_hint_after(&root, || {
        bound = Some(Mounted::bind_over_itself(dir.path()).unwrap());
    });

    // then: a mount over an ancestor bears on the root, so the watch is lost first
    assert!(
        matches!(&hint, Hint::Rescan(r) if r.reasons.degrade_the_watch()),
        "{hint:?}"
    );
    bound.map(Mounted::unmount).transpose().unwrap();
}

#[test]
fn should_hand_out_a_lost_watch_before_a_later_write_when_a_mount_under_the_root_is_unmounted() {
    // given: a tmpfs at `mnt` before the watch starts
    let dir = scratch("watch-unmount");
    let root = dir.path().join("wt");
    World::new(&root);
    let tmpfs = Mounted::tmpfs(&root.join("mnt")).unwrap();
    let mut tmpfs = Some(tmpfs);

    // when: it is unmounted, then a file written beside it
    let hint = first_hint_after(&root, || {
        tmpfs.take().map(Mounted::unmount).transpose().unwrap();
    });

    // then: an unmount alone is a lost watch too (inotify's `IN_UNMOUNT` on the tmpfs's watched
    // directories says so as well, IDX-20, so this pins the behaviour, not the table's check)
    assert!(
        matches!(&hint, Hint::Rescan(r) if r.reasons.degrade_the_watch()),
        "{hint:?}"
    );
}

#[test]
fn should_hand_out_the_lost_watch_once_when_next_is_dropped_during_its_mount_read() {
    // given: a watch on a pool that never runs a job, a tmpfs mounted under the root, a write
    let dir = scratch("watch-drop-next");
    let root = dir.path().join("wt");
    World::new(&root);
    let pool = GatedPool::default();
    let mut watch = gated_watch(&root, &pool);
    let tmpfs = Mounted::tmpfs(&root.join("mnt")).unwrap();
    std::fs::write(root.join("src/B.java"), b"class B {}\n").unwrap();

    // when: `next` takes the write's hint, finds the table signalled and waits on the pool for
    // its read; it is dropped there, and `try_next` takes over
    {
        let mut next = std::pin::pin!(watch.next());
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        wait_until(SETTLE, "next waiting on the mount read", || {
            assert!(
                next.as_mut().poll(&mut cx).is_pending(),
                "next answered early"
            );
            pool.started() == 1
        })
        .unwrap();
    }
    let first = watch.try_next();
    let mut after = Vec::new();
    while let Some(hint) = watch.try_next() {
        after.push(hint);
    }

    // then: the held hint comes out as the lost watch, once, and nothing after it is another
    assert!(
        matches!(&first, Some(Hint::Rescan(r)) if r.reasons.degrade_the_watch()),
        "{first:?}"
    );
    assert!(
        !after
            .iter()
            .any(|h| matches!(h, Hint::Rescan(r) if r.reasons.degrade_the_watch())),
        "{after:?}"
    );
    tmpfs.unmount().unwrap();
}

#[test]
fn should_read_the_mount_table_on_the_pool_when_next_ready_takes_a_hint_after_a_mount() {
    // given: a watch on a pool that never runs a job, a tmpfs mounted under the root, a write
    let dir = scratch("watch-next-ready");
    let root = dir.path().join("wt");
    World::new(&root);
    let pool = GatedPool::default();
    let mut watch = gated_watch(&root, &pool);
    let tmpfs = Mounted::tmpfs(&root.join("mnt")).unwrap();
    std::fs::write(root.join("src/B.java"), b"class B {}\n").unwrap();

    // when: `next_ready`, the view service's take, meets the write's hint and the signalled table
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    wait_until(SETTLE, "next_ready waiting on the mount read", || {
        let mut ready = std::pin::pin!(watch.next_ready());
        match ready.as_mut().poll(&mut cx) {
            std::task::Poll::Ready(None) => false,
            std::task::Poll::Ready(Some(hint)) => {
                panic!("the hint was handed out without the pool's read: {hint:?}")
            }
            std::task::Poll::Pending => true,
        }
    })
    .unwrap();

    // then: the read went to the pool, not the caller's thread, and the hint waits for it
    assert_eq!(pool.started(), 1);
    let held = watch.try_next();
    assert!(
        matches!(&held, Some(Hint::Rescan(r)) if r.reasons.degrade_the_watch()),
        "{held:?}"
    );
    tmpfs.unmount().unwrap();
}

#[test]
fn should_keep_the_view_when_its_filesystem_is_unmounted_and_close_it_when_it_is_deleted_there() {
    // given: a worktree seen through a bind mount, whose device is that of the directory above it,
    // so only the mount tells an unmounting from a deletion
    let dir = scratch("root-unmounted");
    let (source, point) = (dir.path().join("source"), dir.path().join("point"));
    std::fs::create_dir_all(&point).unwrap();
    std::fs::create_dir_all(&source).unwrap();
    let mount = Mounted::bind_file(&source, &point).unwrap();
    let mut world = World::inline(&point.join("wt"));
    world.ask_until_complete();

    // when: unmounted, mounted again and asked, then deleted
    mount.unmount().unwrap();
    let unmounted = world.close_gone();
    let mount = Mounted::bind_file(&source, &point).unwrap();
    let mounted = world.close_gone();
    let answers = world.ask_until_complete();
    let asked = world.close_gone();
    std::fs::remove_dir_all(point.join("wt")).unwrap();
    let deleted = world.close_gone();

    // then
    assert_eq!(
        (unmounted, mounted, asked, deleted),
        (0, 0, 0, 1),
        "{answers:?}"
    );
    mount.unmount().unwrap();
}

#[test]
fn should_answer_from_the_worktree_mounted_over_the_root_and_from_the_old_one_when_it_is_unmounted()
{
    // given: an open view, and another worktree elsewhere
    let dir = scratch("root-bound-over");
    let (root, other) = (dir.path().join("wt"), dir.path().join("other"));
    let mut world = World::inline(&root);
    world.ask_until_complete();
    drop(World::inline(&other));
    std::fs::write(other.join("src/A.java"), b"package src;\nclass Other {}\n").unwrap();

    for looked in [false, true] {
        // when: mounted over the root, which no event says; then unmounted
        let mount = Mounted::bind_file(&other, &root).unwrap();
        if looked {
            assert_eq!(world.close_gone(), 0);
        }
        let over = world.declared();
        mount.unmount().unwrap();
        let back = world.declared();

        // then: each is answered from what is there, complete on the first request
        let declares = |name: &str| {
            let names = vec![name.to_owned()];
            (true, [("src/A.java".to_owned(), names)].into())
        };
        assert_eq!((over, back), (declares("Other"), declares("A")), "{looked}");
    }
}
