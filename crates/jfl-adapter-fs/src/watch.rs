//! Watcher hints (plan §4.3) from `notify`'s recommended backend, in the order watch, then hint.
//!
//! **Linux (inotify).** The adapter manages its watches itself: one non-recursive watch per
//! directory the exclusion rules accept (`walk::watched_dirs`: `.git`, nested worktrees and
//! repositories, `.claude/worktrees/` and build output get none; `.gitignore`d directories do,
//! since a `.gitignore` edit can bring them back). When the backend reports a directory created or
//! moved in, the handler records it as pending before it queues its hint, and the consumer's
//! take (`try_next`, `next_ready` or `next`) watches every pending directory (and the accepted
//! directories below it, [`WATCH_BATCH`] a call: [`register`]) before it hands out any hint. So
//! once a new directory's hint is taken, the directory is watched: a scan on the hint misses
//! nothing written afterwards. A directory that cannot be watched, or read for its subdirectories,
//! is a `Rescan(WatcherError)`, never skipped. A backend overflow re-watches the whole tree before
//! its rescan is handed out, since directory creations were lost with it.
//!
//! **macOS (FSEvents).** FSEvents watches a whole tree with one stream and restarts the stream for
//! every path added, so the root is watched recursively and every new directory is covered from
//! the start, in one call: there is nothing to batch, and each directory named would take a root of
//! the budget below. Excluded directories are watched too, and only `hint_excluded` filters their
//! events. FSEvents says nothing about a directory it cannot read, so the start walks the accepted
//! directories as Linux's does, and one that cannot be read is a `Rescan(WatcherError)` there too.
//! `notify` 9 refuses a watch that would take the process past its FSEvents root budget,
//! `floor(soft RLIMIT_NOFILE / 12)` stream roots across all its watchers (21 at the usual soft
//! limit of 256; past about a tenth of the limit FSEvents closes a descriptor it does not own).
//! Each view is one root, so the view past the budget is refused with `MaxFilesWatch`, which
//! [`kind`] makes `WatchFailed(LimitReached)` (pinned by
//! `should_report_a_rescan_when_the_backend_fails`): it opens unwatched and never claims `complete`
//! (an `add_watch` error is a lost watch: the views model's item 4 in `doc/formal-models.md`).
//! Pinned by: `crates/jfl-application/tests/view_service.rs`
//! `::should_never_claim_complete_when_the_watch_is_refused_at_the_limit`. The daemon raises its
//! soft limit at start (`jfl-composition`'s `daemon/limits.rs`, about 853 roots, unproven until
//! `macos.yml` runs its platform test; plan §5.9).
//!
//! **A `.git` entry made or removed in a watched directory** is hinted as that directory
//! ([`hinted_path`]): it changes whose files are below it. A nested root has no watch here (Linux),
//! so its `.git` going away is hinted by nothing; the view service stats it (`ViewService::untold`).
//! What does hold a watch is recorded and asked for after each scan ([`Hints::uncovered`]).
//!
//! Everything flows through a bounded, coalescing `jfl_application::hints` queue (no debounce
//! timer, no unbounded channel). Of the access events only a close after writing is asked for
//! ([`EVENT_KINDS`]) and hinted: an open changes nothing, and every read of a file, the indexer's
//! own included, would raise one. `notify` does not follow links (it does by default),
//! and its event-loop thread is its own (fnd §2.4: the crate holds no `spawn` grant; the thread is
//! notify's, stopped when the watch drops).
//!
//! **What is reported:** the backend's overflow (inotify `IN_Q_OVERFLOW`, FSEvents' must-scan
//! flags), every backend error, every directory that could not be watched, a change at a path with
//! no `RelPath` (the root itself, a name that is not UTF-8), and the end of the watch (the backend
//! thread gone: a last `Rescan(WatchEnded)`, then `next()` resolves to `None`).
//!
//! **What is a lost watch** (IDX-09's obligations, on its card): besides a backend error and a
//! directory that could not be watched, the two signals `notify` 9 gives for a watch that is gone
//! for good. inotify's `IN_UNMOUNT` (a watched directory's filesystem unmounted: the kernel drops
//! every watch on it) arrives as `Remove(Other)` at that directory, info `"unmount"`; FSEvents'
//! root moved, deleted or recreated (the tree at the root's path is no longer the one watched;
//! the stream, made with `kFSEventStreamCreateFlagWatchRoot`, stays on the path, so a lost watch
//! is the conservative reading) as `Remove` or `Modify(Name(From))` at the root or its ancestor,
//! info `"root changed"`. Each is a `Rescan(WatcherError(Other))`,
//! whose reason [degrades the watch](RescanReason::degrades_the_watch), and no path hint: the
//! view service records the loss, watches again and rescans, and the view is certain again only
//! after a full scan that started with the new watch up (the views model's item 4 in
//! `doc/formal-models.md`). Pinned by: `crates/jfl-application/tests/view_service.rs`
//! `::should_answer_incomplete_until_the_rewatch_and_its_rescan_publish_when_the_watch_is_lost`.
//! The root itself deleted or moved away (inotify's `IN_DELETE_SELF` and `IN_MOVE_SELF` at the root)
//! is one too (IDX-30): the watch went with the directory. Neither is certain to come, or in time (a
//! directory above it may be the one moved, and a deletion is raised only once no process stands in
//! the directory), so the view service asks for the root itself ([`crate::root`]). Pinned by:
//! `watch::tests::should_lose_the_watch_when_inotify_says_the_root_went`.
//!
//! **A filesystem mounted or unmounted under the root, or over it** (Linux): inotify has no mount
//! event, and a watch on a mount point stays on the directory beneath, so the watch checks the
//! process's mount table after it takes each hint and before it hands it out ([`crate::mounts`],
//! IDX-22): a zero-timeout poll, and on the kernel's signal a read of the table (at most
//! [`crate::mounts::MAX_TABLE`]), never under the pending lock. The async takes, `next` and
//! `next_ready` (the daemon's view service takes with them), read it and run `settle` on the
//! blocking pool, never on the runtime thread (fnd §4.4 rule 3, IDX-28); only the blocking
//! `try_next`, for callers off the runtime, runs them inline.
//! When the mounts at, below or above the root changed since the watch read them, the taken hint
//! is handed out as a `Rescan` holding `WatcherError(Other)`, a lost watch, so the view
//! re-watches and rescans, and its listing records the mounted filesystem as a gap. The table is
//! read before the first watch is added; a watch whose table cannot be read is refused. Checking
//! after the take makes it atomic with the hand-out, as the views model's `deliver` is: a cookie
//! written after a mount is never handed out before that loss, whoever wrote it. Pinned by:
//! `crates/jfl-composition/tests/mounts.rs` (they mount: `just mount-tests`, as root or in a user
//! namespace),
//! `should_hand_out_a_lost_watch_before_a_later_write_when_a_tmpfs_is_mounted_under_the_root`
//! among them, and `watch::tests::should_keep_the_reasons_and_lose_the_watch_when_a_taken_hint_meets_a_mount_change`.
//! The check runs when a hint is taken, so a mount with no request after it is seen at the next
//! one (every request takes its cookie through here).
//!
//! **What is not reported:** `notify` consumes inotify's `IN_IGNORED` (a watch removed by the
//! kernel); network and FUSE filesystems may deliver no events at all (the view service refuses to
//! rely on the watcher there, after its filesystem-type check); and the first walk races with
//! directories created during it (watch, then list, makes the listing see them).
//!
//! Pinned by: `watch::tests` (the event mapping, the unmount and root-changed losses, the event
//! kinds asked for and, over the real inotify, each change by itself and the kernel's overflow), `tests/watch.rs` (the watched set) and the
//! `source_tree`
//! contract suite (a real watcher's hints, the order, and the queue's overflow).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::task::Poll;

use jfl_application::BlockingPool;
use jfl_application::hints::{HintQueue, HintSink, hint_queue};
use jfl_application::source_tree::{
    Hint, HintSubject, Hints, RescanReason, SourceTreeError, WatchErrorKind, hint_excluded,
    hint_outside, hinted_path,
};
use jfl_domain::RelPath;
use notify::event::{AccessKind, AccessMode, CreateKind, ModifyKind, RemoveKind, RenameMode};
use notify::{Event, EventKind, EventKindMask, PathOp, RecommendedWatcher, RecursiveMode, Watcher};

#[cfg(target_os = "linux")]
use crate::mounts::MountTable;
use crate::walk;
#[cfg(target_os = "linux")]
use jfl_application::source_tree::{Rescan, RescanReasons};

/// Whether the adapter watches each directory itself (inotify) or the root recursively
/// (FSEvents, which covers new directories from the start).
#[cfg(not(target_os = "macos"))]
const PER_DIRECTORY: bool = true;
#[cfg(target_os = "macos")]
const PER_DIRECTORY: bool = false;

/// Whether the event of a write may come after that of a later write, of a cookie for one. inotify queues each within the call
/// that wrote (`tests/watch.rs::should_hint_a_write_before_a_later_cookie_when_the_file_is_still_open`). FSEvents does not:
/// on a Mac, on 2026-12-31, that test saw the cookie's event and none of the write to a file still open. What
/// holds on both is `::should_hint_a_write_before_a_later_cookie_when_the_file_was_closed`.
#[cfg(not(target_os = "macos"))]
pub const LATE_EVENTS: bool = false;
/// See above.
#[cfg(target_os = "macos")]
pub const LATE_EVENTS: bool = true;

/// The event kinds the backend is asked for: on inotify `IN_CREATE`, `IN_DELETE`, `IN_MOVED_FROM`,
/// `IN_MOVED_TO`, `IN_MODIFY`, `IN_ATTRIB` and `IN_CLOSE_WRITE`. Named here because the handler
/// needs the close after writing ([`subject`]), and `notify` changed its default once during 9's
/// release candidates.
///
/// **Not `IN_OPEN`**, which `notify`'s default has: it tells of no change, and a search or a build
/// beside the daemon opens every file. Each open would wake the watch's thread, and while the
/// daemon does not run they fill the kernel's queue, whose overflow lists the view again (IDX-60).
/// FSEvents has no event for an open or a close and takes no mask: `notify` filters what it
/// delivers by these kinds, so leaving opens out changes nothing on macOS.
///
/// Pinned by: `watch::tests::inotify::should_hand_over_nothing_when_a_file_is_only_read` and
/// `::should_hint_each_change_when_it_is_the_only_event_at_its_path`.
const EVENT_KINDS: EventKindMask = EventKindMask::CORE.union(EventKindMask::ACCESS_CLOSE);

/// The `info` `notify` 9.0.1 sets on inotify's `IN_UNMOUNT` (`src/inotify.rs:397`,
/// `unmount_event`): a watched directory's filesystem was unmounted and the kernel dropped its
/// watches.
const UNMOUNT_INFO: &str = "unmount";

/// The `info` `notify` 9.0.1 sets on FSEvents' `kFSEventStreamEventFlagRootChanged`
/// (`src/fsevent.rs:327`, under `StreamFlags::ROOT_CHANGED`): the watched root was moved, deleted
/// or recreated. The stream stays on the root's path, but the tree there is no longer the one
/// watched; a lost watch is the conservative reading.
const ROOT_CHANGED_INFO: &str = "root changed";

/// Whether `event` says the watch is gone for good (not that some events were lost): matched on
/// the `info` `notify` sets, since neither signal has an event kind of its own.
fn loses_the_watch(event: &Event) -> bool {
    matches!(event.info(), Some(UNMOUNT_INFO | ROOT_CHANGED_INFO))
}

/// The most new directories waiting to be watched; past it, the whole tree is re-watched before
/// the next hint. A checkout that creates more directories than this costs one walk instead.
const MAX_PENDING_DIRS: usize = 4096;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The directories below the root that hold a watch, by path. A path stays while its directory
/// is there; one that goes keeps its path, which no listing admits, until the next directory at
/// that path is settled ([`settle`] forgets what the path stood for first). Every directory
/// that comes to a watched one is hinted and so settled before its hint is handed out, so a path
/// here and admitted by a listing is watched.
type Covered = BTreeSet<Box<str>>;

/// Forgets `dir` and every path below it.
fn forget(covered: &mut Covered, dir: &str) {
    // '0' follows '/': the range is exactly the paths that start with `dir/`.
    let (from, to) = (format!("{dir}/"), format!("{dir}0"));
    let gone: Vec<Box<str>> = covered
        .range::<str, _>((
            std::ops::Bound::Included(from.as_str()),
            std::ops::Bound::Excluded(to.as_str()),
        ))
        .cloned()
        .collect();
    covered.remove(dir);
    for path in gone {
        covered.remove(&path);
    }
}

/// New directories to watch before the next hint is handed out.
#[derive(Debug, Default, Clone)]
struct Pending {
    dirs: BTreeSet<PathBuf>,
    everything: bool,
}

impl Pending {
    fn is_empty(&self) -> bool {
        self.dirs.is_empty() && !self.everything
    }

    fn add(&mut self, dir: PathBuf) {
        if self.dirs.len() >= MAX_PENDING_DIRS {
            self.dirs.clear();
            self.everything = true;
        } else if !self.everything {
            self.dirs.insert(dir);
        }
    }
}

fn kind(error: &notify::Error) -> WatchErrorKind {
    match &error.kind {
        notify::ErrorKind::MaxFilesWatch => WatchErrorKind::LimitReached,
        notify::ErrorKind::Io(e) => io_kind(e),
        _ => WatchErrorKind::Other,
    }
}

/// [`kind`] for an I/O error, the mount table's included, which is opened before the first watch and so is what
/// meets a process with no descriptor left.
///
/// Pinned by: `watch::tests::should_say_that_a_limit_was_reached_when_none_is_left_of_what_a_watch_needs`.
fn io_kind(error: &std::io::Error) -> WatchErrorKind {
    match error.raw_os_error() {
        Some(ENOSPC | EMFILE) => WatchErrorKind::LimitReached,
        _ => WatchErrorKind::Io,
    }
}

/// `ENOSPC`, what `inotify_add_watch` returns at `max_user_watches` (the same number on Linux's
/// architectures).
const ENOSPC: i32 = 28;

/// `EMFILE`, one number for two limits that nothing in the error tells apart: `inotify_init` returns it when the
/// user has no inotify instance left (`fs.inotify.max_user_instances`, shared by all the user's programs) and,
/// as every open does, when the process has no file descriptor left (`ulimit -n`). The same number on Linux and macOS.
const EMFILE: i32 = 24;

/// Whether a failed watch is a directory that went away: its removal is hinted by its parent.
fn vanished(error: &notify::Error) -> bool {
    match &error.kind {
        notify::ErrorKind::PathNotFound | notify::ErrorKind::WatchNotFound => true,
        notify::ErrorKind::Io(e) => matches!(
            e.kind(),
            std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
        ),
        _ => false,
    }
}

/// How many directories one call to the backend registers ([`register`]). `notify`'s thread reads
/// no event while it answers one, so this bounds how long a change, or the watch's end, waits
/// behind it: the longest of a start's 60 calls took 13 ms, a median on a loaded 4 vCPU VM, and
/// larger calls gained nothing (`doc/bench/README.md`, IDX-45).
pub const WATCH_BATCH: usize = 256;

/// Watches `dirs`, each by itself and in their order, [`WATCH_BATCH`] of them a call: `notify`
/// answers each call from its own thread, and the round trip costs more than the registration.
/// Returns the directories watched and every failure; one gone since it was named is in neither.
///
/// **A call that fails says nothing about its directories**, whatever its error names (the
/// applied part is unknown when it names none): each is registered again by itself, where one
/// already watched stays so, and only its own answer counts.
///
/// **What a call for each directory promised holds for a batch**, read from `notify` 9.0.1's
/// `src/inotify.rs` (`handle_messages`, `UpdatePaths`):
/// - The answer is sent after the last registration, so what is listed next is already watched.
/// - The registrations are made in the order given, parents first (the walk's order), so a
///   directory made, replaced or removed below one already registered raises an event.
/// - The thread that registers also reads the events. Those that came meanwhile it reads before it
///   answers and hands to the handler after, in the kernel's order and before it reads any later
///   one, so a cookie's event never overtakes an earlier change's.
///   Until they are handed on, `covered` ([`settle`]) may still name a directory whose watch the
///   kernel has already dropped, so it proves nothing until a cookie written after it is back.
///
/// Not used under FSEvents, where one stream covers the root ([`watch`]).
///
/// Pinned by: `tests/watch.rs`
/// `::batches::should_watch_every_directory_when_a_tree_takes_several_batches`,
/// `::batches::should_watch_every_other_directory_when_some_of_a_batch_cannot_be`,
/// `::batches::should_count_only_its_own_answer_when_a_batch_fails_without_saying_where`,
/// `::batches::should_watch_up_to_the_limit_when_it_is_met_inside_a_batch`,
/// `::batches::should_hear_what_happens_below_a_registered_directory_when_its_batch_is_under_way`
/// and `::batches::should_hint_changes_in_their_order_when_batches_are_registered_between_them`.
pub fn register<'d, W: Watcher>(
    watcher: &mut W,
    dirs: &'d [PathBuf],
) -> (Vec<&'d Path>, Vec<WatchErrorKind>) {
    let (mut watched, mut failures) = (Vec::with_capacity(dirs.len()), Vec::new());
    for batch in dirs.chunks(WATCH_BATCH) {
        let ops = batch.iter().map(PathOp::watch_non_recursive).collect();
        if watcher.update_paths(ops).is_ok() {
            watched.extend(batch.iter().map(PathBuf::as_path));
            continue;
        }
        for dir in batch {
            match watcher.watch(dir, RecursiveMode::NonRecursive) {
                Ok(()) => watched.push(dir.as_path()),
                // Gone between the walk and the watch: not covered, though nothing would follow
                // from saying so, since the next directory at the path is settled as new.
                Err(error) if vanished(&error) => {}
                Err(error) => failures.push(kind(&error)),
            }
        }
    }
    (watched, failures)
}

/// Watches what `pending` names: the directories the rules accept at and below each pending
/// directory, or below the root, the whole tree on `walk_threads` threads
/// ([`walk::watched_dirs`]). `covered` follows: a pending directory is new at its path, so what was
/// covered at or below it is another directory's. Returns every failure; the caller reports them.
fn settle<W: Watcher>(
    watcher: &Mutex<W>,
    covered: &Mutex<Covered>,
    root: &Path,
    pending: Pending,
    walk_threads: usize,
) -> Vec<WatchErrorKind> {
    let pending_all = pending.everything;
    let starts: Vec<PathBuf> = if pending.everything {
        vec![root.to_path_buf()]
    } else {
        pending.dirs.into_iter().collect()
    };
    let mut failures = Vec::new();
    let below = |dir: &Path| Some(Box::<str>::from(dir.strip_prefix(root).ok()?.to_str()?));
    if pending_all {
        lock(covered).clear();
    }
    for start in starts {
        if let Some(path) = below(&start) {
            forget(&mut lock(covered), &path);
        }
        let (dirs, unreadable) = walk::watched_dirs(root, &start, walk_threads);
        failures.extend(read_failures(&unreadable));
        let mut watcher = lock(watcher);
        let (watched, refused) = register(&mut *watcher, &dirs);
        lock(covered).extend(watched.into_iter().filter_map(below));
        failures.extend(refused);
    }
    failures
}

/// One failure per accepted directory that could not be read for its subdirectories.
fn read_failures(unreadable: &[std::io::ErrorKind]) -> impl Iterator<Item = WatchErrorKind> + '_ {
    unreadable.iter().map(|_| WatchErrorKind::Io)
}

/// Runs on the backend's thread.
struct Handler {
    sink: HintSink,
    pending: Arc<Mutex<Pending>>,
    root: PathBuf,
    /// The root with its links resolved: FSEvents reports real paths.
    canonical: Option<PathBuf>,
}

/// What an event names, for the extension rule.
fn subject(kind: &EventKind) -> HintSubject {
    match kind {
        EventKind::Create(CreateKind::Folder) | EventKind::Remove(RemoveKind::Folder) => {
            HintSubject::Directory
        }
        EventKind::Create(CreateKind::File)
        | EventKind::Remove(RemoveKind::File)
        | EventKind::Modify(ModifyKind::Data(_))
        | EventKind::Access(AccessKind::Close(AccessMode::Write)) => HintSubject::File,
        _ => HintSubject::Unknown,
    }
}

/// Whether an event may name a directory that was not there before (created or moved in).
fn may_add_a_directory(kind: &EventKind) -> bool {
    matches!(
        kind,
        EventKind::Create(CreateKind::Folder | CreateKind::Any | CreateKind::Other)
            | EventKind::Modify(ModifyKind::Name(_) | ModifyKind::Any)
            | EventKind::Any
            | EventKind::Other
    )
}

impl Handler {
    fn relative(&self, path: &Path) -> Option<RelPath> {
        let below = path
            .strip_prefix(&self.root)
            .ok()
            .or_else(|| path.strip_prefix(self.canonical.as_ref()?).ok())?;
        RelPath::new(below.to_str()?).ok()
    }

    /// Whether `event` says the root itself was deleted or moved away (inotify's `IN_DELETE_SELF`
    /// and `IN_MOVE_SELF` on its own watch): that watch is gone, or gone with the directory. FSEvents
    /// has an event of its own for it ([`ROOT_CHANGED_INFO`]), and may report an older removal at the
    /// path as its stream starts.
    fn root_went(&self, event: &Event) -> bool {
        let of_root = |path: &PathBuf| *path == self.root || Some(path) == self.canonical.as_ref();
        PER_DIRECTORY
            && matches!(
                event.kind,
                EventKind::Remove(_) | EventKind::Modify(ModifyKind::Name(RenameMode::From))
            )
            && event.paths.iter().any(of_root)
    }
}

impl notify::EventHandler for Handler {
    fn handle_event(&mut self, event: notify::Result<Event>) {
        let event = match event {
            Ok(event) => event,
            Err(error) => {
                self.sink.rescan(RescanReason::WatcherError(kind(&error)));
                return;
            }
        };
        if event.need_rescan() {
            if PER_DIRECTORY {
                lock(&self.pending).everything = true;
            }
            self.sink.rescan(RescanReason::WatcherOverflow);
            return;
        }
        // FSEvents' "mount" (a volume below the root mounted or unmounted) is not a loss: the walk
        // never crosses devices, so a mounted volume is a gap, never complete, and the path hint's
        // rescan lists the directory beneath once it is unmounted.
        if loses_the_watch(&event) {
            // No path hint: the view service re-watches and rescans the whole view.
            self.sink
                .rescan(RescanReason::WatcherError(WatchErrorKind::Other));
            return;
        }
        if let EventKind::Access(access) = event.kind
            && access != AccessKind::Close(AccessMode::Write)
        {
            return;
        }
        if self.root_went(&event) {
            self.sink
                .rescan(RescanReason::WatcherError(WatchErrorKind::Other));
            return;
        }
        let subject = subject(&event.kind);
        let adds = PER_DIRECTORY && may_add_a_directory(&event.kind);
        for path in &event.paths {
            let Some(relative) = self.relative(path) else {
                self.sink.rescan(RescanReason::Unnamed);
                continue;
            };
            // A nested root made or unmade is its directory's change (LSP-10).
            let relative = hinted_path(relative);
            if hint_excluded(&relative, subject) {
                if !hint_outside(&relative) {
                    self.sink.beside(relative);
                }
                continue;
            }
            // Pending before hinted: whoever takes this hint finds the directory pending, and
            // watches it first.
            let is_dir = subject == HintSubject::Directory
                || std::fs::symlink_metadata(path).is_ok_and(|m| m.is_dir());
            if adds && is_dir {
                lock(&self.pending).add(path.clone());
            }
            self.sink.changed(relative);
        }
    }
}

impl Drop for Handler {
    /// The backend dropped its handler: its thread ended (the watch was dropped, or the thread
    /// died). Either way nothing more is hinted, and the queue says so.
    fn drop(&mut self) {
        self.sink.close();
    }
}

/// A live watch; dropping it stops the backend.
pub struct FsWatch<P> {
    queue: HintQueue,
    sink: HintSink,
    pending: Arc<Mutex<Pending>>,
    watcher: Arc<Mutex<RecommendedWatcher>>,
    covered: Arc<Mutex<Covered>>,
    root: Arc<PathBuf>,
    walk_threads: usize,
    /// The mount table, polled after each hint is taken and before it is handed out (Linux;
    /// FSEvents reports a volume mounted below the root itself, as its `"mount"` hint, which
    /// rescans).
    #[cfg(target_os = "linux")]
    mounts: MountTable,
    /// A hint taken whose mount-table read has not finished: kept here so a `next` dropped while
    /// the read runs on the pool loses neither the hint nor the change (the table is committed
    /// only once the read is back).
    ///
    /// Pinned by: `crates/jfl-composition/tests/mounts.rs`
    /// `::should_hand_out_the_lost_watch_once_when_next_is_dropped_during_its_mount_read`.
    #[cfg(target_os = "linux")]
    held: Option<Hint>,
    /// New directories taken from `pending` whose watching has not finished: kept here so a
    /// future dropped while `settle` runs on the pool loses none of them, and no hint is taken
    /// before they are watched (the next take watches them again first), as `held` keeps a hint.
    ///
    /// Pinned by: `tests/watch.rs::should_watch_a_new_directory_on_the_pool_before_its_hint_when_next_ready_is_dropped_during_the_settle`.
    settling: Option<Pending>,
    pool: P,
}

impl<P> std::fmt::Debug for FsWatch<P> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("FsWatch").field("root", &self.root).finish()
    }
}

/// What a poll of the queue found.
enum Step {
    Settle,
    Took(Option<Hint>),
    /// A hint was taken and held, and the mount table signalled a change: read it before the
    /// hint is handed out.
    #[cfg(target_os = "linux")]
    Mounts,
}

impl<P> FsWatch<P> {
    fn report(&self, failures: &[WatchErrorKind]) {
        for failure in failures {
            self.sink.rescan(RescanReason::WatcherError(*failure));
        }
    }

    /// The directories to watch before the next take: those a dropped future left in
    /// `settling`, else those pending, moved to `settling` until they are watched.
    fn settle_first(&mut self) -> Option<&Pending> {
        if self.settling.is_none() {
            let mut pending = lock(&self.pending);
            if !pending.is_empty() {
                self.settling = Some(std::mem::take(&mut *pending));
            }
        }
        self.settling.as_ref()
    }

    /// [`FsWatch::poll_step`] without waiting: `Pending` when no hint is waiting.
    fn try_step(&mut self) -> Poll<Step> {
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        self.poll_step(&mut cx)
    }

    /// Takes a hint only while nothing is pending, holding the pending lock: a directory whose
    /// hint is in the queue was recorded as pending before its hint was pushed, so every hint
    /// taken here names a directory that is already watched. The mount table is checked after
    /// the take, outside the lock (`Step::Mounts`).
    fn poll_step(&mut self, cx: &mut std::task::Context<'_>) -> Poll<Step> {
        let pending = lock(&self.pending);
        if !pending.is_empty() {
            return Poll::Ready(Step::Settle);
        }
        let taken = self.queue.poll_take(cx);
        drop(pending);
        let Poll::Ready(taken) = taken else {
            return Poll::Pending;
        };
        // After the take, so the check covers everything up to the hint handed out: a mount
        // before a cookie's write is signalled by the time the cookie is taken, whoever wrote it
        // and on whatever thread (the views model's `deliver`, which waits for `mountNoticed`).
        #[cfg(target_os = "linux")]
        if let Some(hint) = taken {
            if self.mounts.signalled() {
                self.held = Some(hint);
                return Poll::Ready(Step::Mounts);
            }
            return Poll::Ready(Step::Took(Some(hint)));
        }
        Poll::Ready(Step::Took(taken))
    }

    /// The held hint, after the mounts read for it: itself if the mounts bearing on the root are
    /// unchanged, else a lost watch in its place ([`lost`]).
    #[cfg(target_os = "linux")]
    fn release(&mut self, read: std::io::Result<Vec<crate::mounts::Mount>>) -> Option<Hint> {
        let hint = self.held.take()?;
        Some(if self.mounts.commit(read) {
            lost(hint)
        } else {
            hint
        })
    }
}

/// A taken hint turned into a lost watch, because the mounts bearing on the root changed (IDX-22):
/// a rescan keeps its reasons and gains `WatcherError(Other)`; a path hint is replaced, the
/// rescan covering it.
///
/// Pinned by: `watch::tests::should_keep_the_reasons_and_lose_the_watch_when_a_taken_hint_meets_a_mount_change`.
#[cfg(target_os = "linux")]
fn lost(hint: Hint) -> Hint {
    let other = RescanReason::WatcherError(WatchErrorKind::Other);
    match hint {
        Hint::Rescan(mut rescan) => {
            rescan.reasons.insert(other);
            Hint::Rescan(rescan)
        }
        Hint::Changed(_) | Hint::Beside(_) => Hint::Rescan(Rescan {
            reasons: RescanReasons::of(other),
            dropped: 1,
        }),
    }
}

impl<P: BlockingPool + Clone> FsWatch<P> {
    /// The next hint, waiting for one when `wait`: the async takes ([`Hints::next`],
    /// [`Hints::next_ready`]). `settle` and the mount table's read and parse run on the blocking
    /// pool, never on the caller's runtime thread (fnd §4.4 rule 3); the zero-timeout poll of the
    /// table and the take stay here. A future dropped at either await loses nothing: the hint
    /// waits in `held`, the directories in `settling`, and the next take finishes their work
    /// before it takes another hint.
    ///
    /// Pinned by: `tests/watch.rs::should_watch_a_new_directory_on_the_pool_before_its_hint_when_next_ready_is_dropped_during_the_settle`
    /// and `crates/jfl-composition/tests/mounts.rs`
    /// `::should_read_the_mount_table_on_the_pool_when_next_ready_takes_a_hint_after_a_mount`.
    async fn take(&mut self, wait: bool) -> Option<Hint> {
        loop {
            #[cfg(target_os = "linux")]
            if self.held.is_some() {
                let root = self.mounts.root();
                let read = self
                    .pool
                    .run(move || crate::mounts::read_bearing(&root))
                    .await
                    .unwrap_or_else(|_| {
                        Err(std::io::Error::other("the mount read was interrupted"))
                    });
                return self.release(read);
            }
            if let Some(pending) = self.settle_first().cloned() {
                let (watcher, root) = (Arc::clone(&self.watcher), Arc::clone(&self.root));
                let covered = Arc::clone(&self.covered);
                let walk_threads = self.walk_threads;
                let failures = self
                    .pool
                    .run(move || settle(&watcher, &covered, &root, pending, walk_threads))
                    .await
                    .unwrap_or_else(|_| vec![WatchErrorKind::Other]);
                self.settling = None;
                self.report(&failures);
                continue;
            }
            let step = if wait {
                std::future::poll_fn(|cx| self.poll_step(cx)).await
            } else {
                match self.try_step() {
                    Poll::Ready(step) => step,
                    Poll::Pending => return None,
                }
            };
            match step {
                Step::Settle => {}
                #[cfg(target_os = "linux")]
                Step::Mounts => {}
                Step::Took(hint) => return hint,
            }
        }
    }
}

impl<P: BlockingPool + Clone> Hints for FsWatch<P> {
    /// Runs `settle` and the mount read inline, on the calling thread: for a caller off the
    /// runtime (the tests, the contract suite). The daemon takes with [`Hints::next_ready`].
    fn try_next(&mut self) -> Option<Hint> {
        loop {
            #[cfg(target_os = "linux")]
            if self.held.is_some() {
                let read = crate::mounts::read_bearing(&self.mounts.root());
                return self.release(read);
            }
            if self.settle_first().is_some() {
                let pending = self.settling.take().unwrap_or_default();
                let failures = settle(
                    &self.watcher,
                    &self.covered,
                    &self.root,
                    pending,
                    self.walk_threads,
                );
                self.report(&failures);
                continue;
            }
            match self.try_step() {
                Poll::Ready(Step::Settle) => {}
                #[cfg(target_os = "linux")]
                Poll::Ready(Step::Mounts) => {}
                Poll::Ready(Step::Took(hint)) => return hint,
                Poll::Pending => return None,
            }
        }
    }

    fn next_ready(&mut self) -> impl Future<Output = Option<Hint>> + Send {
        self.take(false)
    }

    fn next(&mut self) -> impl Future<Output = Option<Hint>> + Send {
        self.take(true)
    }

    /// What holds no watch of its own; none under FSEvents, whose one stream covers the tree.
    fn uncovered(&self, dirs: &[RelPath]) -> Vec<RelPath> {
        if !PER_DIRECTORY {
            return Vec::new();
        }
        let covered = lock(&self.covered);
        dirs.iter()
            .filter(|dir| !covered.contains(dir.as_str()))
            .cloned()
            .collect()
    }
}

/// The backend's configuration: links not followed, and exactly [`EVENT_KINDS`] asked for.
///
/// Pinned by:
/// `watch::tests::should_ask_the_backend_for_the_close_after_writing_when_a_watch_starts`.
fn config() -> notify::Config {
    notify::Config::default()
        .with_follow_symlinks(false)
        .with_event_kinds(EVENT_KINDS)
}

/// Starts watching `root`, a directory, with a hint queue of `capacity`, walking the whole tree on
/// `walk_threads` threads (`FsConfig::walk_threads`, as the listing does). Every directory the rules
/// accept is watched before this returns; reaching the system's watch limit is a refusal, any
/// other directory that cannot be watched a `Rescan(WatcherError)` waiting in the queue. On Linux
/// the mount table is read first ([`crate::mounts`]); a table that cannot be read is a refusal.
///
/// Pinned by the `source_tree` contract suite (`watch_hints_a_write`, `watch_reports_queue_full`,
/// `watch_leaves_out_agent_worktrees`, `watch_watches_a_new_directory_before_its_hint`, the
/// dotted-directory cases).
pub fn watch<P>(
    root: &Path,
    capacity: usize,
    walk_threads: usize,
    pool: P,
) -> Result<FsWatch<P>, SourceTreeError> {
    let (sink, queue) = hint_queue(capacity);
    let pending: Arc<Mutex<Pending>> = Arc::default();
    let canonical = std::fs::canonicalize(root).ok();
    // Before the first watch: a mount after this read is a change the watch reports.
    #[cfg(target_os = "linux")]
    let mounts = MountTable::open(canonical.as_deref().unwrap_or(root))
        .map_err(|e| SourceTreeError::WatchFailed(io_kind(&e)))?;
    let handler = Handler {
        sink: sink.clone(),
        pending: Arc::clone(&pending),
        root: root.to_path_buf(),
        canonical,
    };
    let mut watcher = RecommendedWatcher::new(handler, config())
        .map_err(|e| SourceTreeError::WatchFailed(kind(&e)))?;
    let covered: Arc<Mutex<Covered>> = Arc::default();
    let failures = if PER_DIRECTORY {
        let watcher = Mutex::new(watcher);
        let failures = settle(
            &watcher,
            &covered,
            root,
            Pending {
                everything: true,
                ..Pending::default()
            },
            walk_threads,
        );
        let watcher = watcher.into_inner().unwrap_or_else(PoisonError::into_inner);
        (failures, watcher)
    } else {
        watcher
            .watch(root, RecursiveMode::Recursive)
            .map_err(|e| SourceTreeError::WatchFailed(kind(&e)))?;
        // The recursive stream reports no directory it cannot read: walk, after watching, the
        // directories the per-directory branch would have watched, for their read failures.
        let (_, unreadable) = walk::watched_dirs(root, root, walk_threads);
        (read_failures(&unreadable).collect(), watcher)
    };
    let (failures, watcher) = failures;
    if failures.contains(&WatchErrorKind::LimitReached) {
        return Err(SourceTreeError::WatchFailed(WatchErrorKind::LimitReached));
    }
    let watch = FsWatch {
        queue,
        sink,
        pending,
        watcher: Arc::new(Mutex::new(watcher)),
        covered,
        root: Arc::new(root.to_path_buf()),
        walk_threads,
        #[cfg(target_os = "linux")]
        mounts,
        #[cfg(target_os = "linux")]
        held: None,
        settling: None,
        pool,
    };
    watch.report(&failures);
    Ok(watch)
}

#[cfg(test)]
mod tests {
    use jfl_application::source_tree::{Beside, Rescan, RescanReasons};
    use notify::EventHandler;
    use notify::event::{CreateKind, Flag};

    use super::*;

    fn handler(capacity: usize) -> (Handler, HintQueue) {
        let (sink, queue) = hint_queue(capacity);
        let handler = Handler {
            sink,
            pending: Arc::default(),
            root: PathBuf::from("/w/root"),
            canonical: Some(PathBuf::from("/real/root")),
        };
        (handler, queue)
    }

    fn rescan(reason: RescanReason, dropped: u64) -> Option<Hint> {
        Some(Hint::Rescan(Rescan {
            reasons: RescanReasons::of(reason),
            dropped,
        }))
    }

    #[test]
    fn should_forget_what_was_covered_when_the_whole_tree_is_watched_again() {
        // given: a directory covered once and gone since, its removal lost in an overflow
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let (handler, _queue) = handler(8);
        let watcher = Mutex::new(RecommendedWatcher::new(handler, config()).unwrap());
        let covered = Mutex::new(Covered::from(["gone".into(), "gone/below".into()]));
        let everything = Pending {
            everything: true,
            ..Pending::default()
        };

        // when
        let failures = settle(&watcher, &covered, root, everything, 1);

        // then
        assert_eq!(failures, []);
        let covered = covered.into_inner().unwrap();
        assert!(covered.contains("src"));
        assert!(!covered.contains("gone") && !covered.contains("gone/below"));
    }

    /// A backend that refuses every directory named `src`.
    struct RefusesSrc;

    impl Watcher for RefusesSrc {
        fn new<F: EventHandler>(_: F, _: notify::Config) -> notify::Result<Self> {
            Ok(Self)
        }
        fn watch(&mut self, path: &Path, _: RecursiveMode) -> notify::Result<()> {
            if path.ends_with("src") {
                return Err(notify::Error::generic("refused"));
            }
            Ok(())
        }
        fn unwatch(&mut self, _: &Path) -> notify::Result<()> {
            Ok(())
        }
        fn kind() -> notify::WatcherKind {
            notify::WatcherKind::NullWatcher
        }
    }

    #[test]
    fn should_not_cover_a_directory_when_the_backend_refuses_it() {
        // given
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let covered = Mutex::default();
        let everything = Pending {
            everything: true,
            ..Pending::default()
        };

        // when
        let failures = settle(&Mutex::new(RefusesSrc), &covered, root, everything, 1);

        // then
        assert_eq!(failures, [WatchErrorKind::Other]);
        let covered = covered.into_inner().unwrap();
        assert!(covered.contains("tests") && covered.contains(""));
        assert!(!covered.contains("src"));
    }

    #[test]
    fn should_hint_a_path_under_either_spelling_of_the_root_when_a_file_is_created() {
        // given
        let (mut handler, mut queue) = handler(8);
        let event = Event::new(EventKind::Create(CreateKind::File))
            .add_path(PathBuf::from("/w/root/a/A.java"))
            .add_path(PathBuf::from("/real/root/b/B.java"));

        // when
        handler.handle_event(Ok(event));

        // then
        assert_eq!(
            queue.try_next(),
            Some(Hint::Changed(RelPath::new("a/A.java").unwrap()))
        );
        assert_eq!(
            queue.try_next(),
            Some(Hint::Changed(RelPath::new("b/B.java").unwrap()))
        );
    }

    #[test]
    fn should_report_a_rescan_when_the_backend_overflows() {
        // given
        let (mut handler, mut queue) = handler(8);
        let overflow = Event::new(EventKind::Other).set_flag(Flag::Rescan);

        // when
        handler.handle_event(Ok(overflow));

        // then
        assert_eq!(queue.try_next(), rescan(RescanReason::WatcherOverflow, 0));
    }

    #[test]
    fn should_report_a_rescan_when_the_backend_fails() {
        // given
        let (mut handler, mut queue) = handler(8);

        // when
        handler.handle_event(Err(notify::Error::new(notify::ErrorKind::MaxFilesWatch)));

        // then
        assert_eq!(
            queue.try_next(),
            rescan(RescanReason::WatcherError(WatchErrorKind::LimitReached), 0)
        );
    }

    #[test]
    fn should_say_that_a_limit_was_reached_when_none_is_left_of_what_a_watch_needs() {
        // given: no watch left, no inotify instance or no descriptor left, and errors that are no limit
        let (enospc, emfile, eacces, eio) = (28, 24, 13, 5);
        let from_os = std::io::Error::from_raw_os_error;
        let cases = [enospc, emfile, eacces, eio];

        // when
        let by_notify = cases.map(|errno| kind(&notify::Error::io(from_os(errno))));
        let by_the_mount_table = cases.map(|errno| io_kind(&from_os(errno)));

        // then
        let (limit, io) = (WatchErrorKind::LimitReached, WatchErrorKind::Io);
        assert_eq!(by_notify, [limit, limit, io, io]);
        assert_eq!(by_the_mount_table, by_notify);
    }

    #[test]
    fn should_report_a_rescan_when_a_path_has_no_name_under_the_root() {
        // given
        let (mut handler, mut queue) = handler(8);
        let outside = Event::new(EventKind::Any).add_path(PathBuf::from("/elsewhere/A.java"));
        let root = Event::new(EventKind::Any).add_path(PathBuf::from("/w/root"));

        // when
        handler.handle_event(Ok(outside));
        handler.handle_event(Ok(root));

        // then
        assert_eq!(queue.try_next(), rescan(RescanReason::Unnamed, 0));
        assert_eq!(queue.try_next(), None);
    }

    fn lost() -> Option<Hint> {
        rescan(RescanReason::WatcherError(WatchErrorKind::Other), 0)
    }

    #[test]
    fn should_lose_the_watch_when_a_watched_filesystem_is_unmounted() {
        // given: inotify's IN_UNMOUNT, as `notify` 9 reports it
        let (mut handler, mut queue) = handler(8);
        let pending = Arc::clone(&handler.pending);
        let unmount = Event::new(EventKind::Remove(RemoveKind::Other))
            .add_path(PathBuf::from("/w/root/mnt"))
            .set_info("unmount");

        // when
        handler.handle_event(Ok(unmount));

        // then
        let hint = queue.try_next();
        assert_eq!(hint, lost());
        assert!(matches!(hint, Some(Hint::Rescan(r)) if r.reasons.degrade_the_watch()));
        assert_eq!(queue.try_next(), None, "no path hint");
        assert!(lock(&pending).is_empty(), "an unmount adds no directory");
    }

    #[test]
    fn should_lose_the_watch_when_the_root_is_moved_or_deleted() {
        // given: FSEvents' root changed, as `notify` 9 reports it, at the root and at an ancestor
        let (mut handler, mut queue) = handler(8);
        let pending = Arc::clone(&handler.pending);
        let moved = Event::new(EventKind::Modify(ModifyKind::Name(
            notify::event::RenameMode::From,
        )))
        .add_path(PathBuf::from("/real/root"))
        .set_info("root changed");
        let deleted = Event::new(EventKind::Remove(RemoveKind::Folder))
            .add_path(PathBuf::from("/real"))
            .set_info("root changed");

        // when
        handler.handle_event(Ok(moved));
        handler.handle_event(Ok(deleted));

        // then: both fold into one lost watch
        let hint = queue.try_next();
        assert_eq!(hint, lost());
        assert!(matches!(hint, Some(Hint::Rescan(r)) if r.reasons.degrade_the_watch()));
        assert_eq!(queue.try_next(), None);
        assert!(lock(&pending).is_empty(), "a moved root adds no directory");
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn should_lose_the_watch_when_inotify_says_the_root_went() {
        // given: IN_DELETE_SELF and IN_MOVE_SELF at the root, as `notify` 9 reports them, and the
        // same kinds at a directory below
        let from = EventKind::Modify(ModifyKind::Name(RenameMode::From));
        let went = [EventKind::Remove(RemoveKind::Folder), from];

        for kind in went {
            let (mut handler, mut queue) = handler(8);
            // when
            handler.handle_event(Ok(Event::new(kind).add_path(PathBuf::from("/w/root/a"))));
            let below = queue.try_next();
            handler.handle_event(Ok(Event::new(kind).add_path(PathBuf::from("/w/root"))));
            // then
            let hinted = Hint::Changed(RelPath::new("a").unwrap());
            assert_eq!(below, Some(hinted), "{kind:?}");
            assert_eq!(queue.try_next(), lost(), "{kind:?}");
            assert_eq!(queue.try_next(), None, "{kind:?}");
        }
    }

    #[test]
    fn should_hint_the_directory_when_a_removal_carries_another_info() {
        // given: a removal whose info is not a lost watch: FSEvents' "mount", a volume below the
        // root unmounted, which leaves the root's stream up (the listing saw that volume only as
        // another filesystem's gap, and the hint rescans)
        let (mut handler, mut queue) = handler(8);
        let removed = Event::new(EventKind::Remove(RemoveKind::Other))
            .add_path(PathBuf::from("/w/root/mnt"))
            .set_info("mount");

        // when
        handler.handle_event(Ok(removed));

        // then
        assert_eq!(
            queue.try_next(),
            Some(Hint::Changed(RelPath::new("mnt").unwrap()))
        );
        assert_eq!(queue.try_next(), None);
    }

    #[test]
    fn should_ask_the_backend_for_the_close_after_writing_when_a_watch_starts() {
        // given
        let close_after_writing = EventKind::Access(AccessKind::Close(AccessMode::Write));

        // when
        let config = config();
        let asked = config.event_kinds();

        // then
        assert_eq!(asked, EVENT_KINDS);
        assert!(!config.follow_symlinks());
        assert!(asked.matches(&close_after_writing));
        assert!(asked.contains(EventKindMask::CORE));
        // Reading a file changes nothing the views model has an event for, so neither its open nor
        // its close is asked for: agents search and build beside the daemon, and each would wake it.
        assert!(!asked.intersects(EventKindMask::ACCESS_OPEN));
        assert!(!asked.intersects(EventKindMask::ACCESS_CLOSE_NOWRITE));
    }

    /// The real backend, asked as [`watch`] asks it. Linux only: FSEvents reports neither opens nor
    /// closes, and joins what happens to one path.
    #[cfg(target_os = "linux")]
    mod inotify {
        use std::fs::{self, File, OpenOptions, Permissions};
        use std::io::Write as _;
        use std::os::unix::fs::PermissionsExt as _;
        use std::sync::mpsc::sync_channel;
        use std::time::Duration;

        use jfl_testkit::exec::InlinePool;
        use jfl_testkit::fixtures::ScratchDir;
        use jfl_testkit::poll::{PollTimeout, wait_until};

        use super::super::*;

        /// A deadline no healthy watcher comes near; a passing test returns at the event.
        const GENEROUS: Duration = Duration::from_secs(20);

        /// Under `/tmp`: the crate holds no env grant to read `TMPDIR`.
        fn scratch(name: &str) -> ScratchDir {
            ScratchDir::new(Path::new("/tmp"), name).unwrap()
        }

        /// Takes hints until one is `wanted`.
        fn hinted(
            watch: &mut FsWatch<InlinePool>,
            what: &str,
            mut wanted: impl FnMut(&Hint) -> bool,
        ) -> Result<(), PollTimeout> {
            wait_until(GENEROUS, what, || {
                std::iter::from_fn(|| watch.try_next()).any(|hint| wanted(&hint))
            })
        }

        #[test]
        fn should_hand_over_nothing_when_a_file_is_only_read() {
            // given: a directory watched for exactly what the adapter asks for
            let scratch = scratch("jfl-watch-read");
            let read = scratch.path().join("Read.java");
            let written = scratch.path().join("Written.java");
            fs::write(&read, "class Read {}").unwrap();
            fs::write(&written, "class Written {}").unwrap();
            let (events, received) = sync_channel(1024);
            let events = move |event| events.send(event).unwrap_or_default();
            let mut watcher = RecommendedWatcher::new(events, config()).unwrap();
            let once = RecursiveMode::NonRecursive;
            watcher.watch(scratch.path(), once).unwrap();

            // when: a file is read and the directory listed, then another file written
            fs::read(&read).unwrap();
            assert_eq!(fs::read_dir(scratch.path()).unwrap().count(), 2);
            fs::write(&written, "class Written { int w; }").unwrap();

            // then: each event up to the close after writing is of the write, none of an open
            let closed = EventKind::Access(AccessKind::Close(AccessMode::Write));
            let mut heard: Vec<Event> = Vec::new();
            wait_until(GENEROUS, "the close after writing", || {
                heard.extend(received.try_iter().map(Result::unwrap));
                heard.iter().any(|event| event.kind == closed)
            })
            .unwrap();
            for event in &heard {
                let writes = event.kind == closed || event.kind.is_modify();
                assert!(writes && event.paths == [written.clone()], "{heard:?}");
            }
        }

        /// Each change that raises an event in the views model (`doc/formal-models.md`), at a path
        /// where nothing else happens, so that its hint can come of that event alone: red for each kind
        /// left out of [`EVENT_KINDS`]. The overflow has the next test.
        #[test]
        fn should_hint_each_change_when_it_is_the_only_event_at_its_path() {
            // given
            let scratch = scratch("jfl-watch-each");
            let root = scratch.path().join("root");
            fs::create_dir_all(root.join("a")).unwrap();
            for name in ["Written", "Closed", "Old", "Leaves", "Deleted", "Moded"] {
                fs::write(root.join(format!("a/{name}.java")), "class C {}").unwrap();
            }
            let outside = scratch.path().join("Outside.java");
            fs::write(&outside, "class C {}").unwrap();
            let open = |path: &str| {
                let mut options = OpenOptions::new();
                options.append(true).open(root.join(path)).unwrap()
            };
            // Opened before the watch and never written to: its close is all that a write through a
            // mapping raises.
            let mut closed = Some(open("a/Closed.java"));
            let mut written = open("a/Written.java");
            let mut created = None;
            let at = |path: &str| root.join(path);
            let left = scratch.path().join("Left.java");
            let mut watch = watch(&root, 1024, 1, InlinePool).unwrap();
            let changes: [(&[&str], &mut dyn FnMut()); 10] = [
                // created, and written to, neither closed yet
                (&["a/Created.java"], &mut || {
                    created = Some(File::create(at("a/Created.java")).unwrap());
                }),
                (&["a/Written.java"], &mut || {
                    written.write_all(b"class D {}").unwrap();
                }),
                (&["a/Closed.java"], &mut || drop(closed.take())),
                // renamed, moved out of the root and into it
                (&["a/Old.java", "a/New.java"], &mut || {
                    fs::rename(at("a/Old.java"), at("a/New.java")).unwrap();
                }),
                (&["a/Leaves.java"], &mut || {
                    fs::rename(at("a/Leaves.java"), &left).unwrap();
                }),
                (&["a/Comes.java"], &mut || {
                    fs::rename(&outside, at("a/Comes.java")).unwrap();
                }),
                (&["a/Deleted.java"], &mut || {
                    fs::remove_file(at("a/Deleted.java")).unwrap();
                }),
                // its attributes, which can make it unreadable
                (&["a/Moded.java"], &mut || {
                    let mode = Permissions::from_mode(0o600);
                    fs::set_permissions(at("a/Moded.java"), mode).unwrap();
                }),
                // a directory made with a file already in it, then what is written there later
                (&["made"], &mut || {
                    fs::create_dir(at("made")).unwrap();
                    fs::write(at("made/In.java"), "class In {}").unwrap();
                }),
                (&["made/Later.java"], &mut || {
                    fs::write(at("made/Later.java"), "class Later {}").unwrap();
                }),
            ];

            // when: each change is made once the hints of the one before it came
            let mut unheard = Vec::new();
            for (paths, change) in changes {
                change();
                for path in paths {
                    let hint = Hint::Changed(RelPath::new(path).unwrap());
                    let came = hinted(&mut watch, path, |taken| *taken == hint);
                    unheard.extend(came.err());
                }
            }

            // then
            assert_eq!(unheard, []);
        }

        /// The kernel's own overflow: the handler waits for a lock this test holds, as a daemon that
        /// does not run would, while more is raised than the kernel's queue takes.
        #[test]
        fn should_report_an_overflow_when_the_kernels_queue_is_full() {
            // given: a watch whose thread stops at a new directory
            let scratch = scratch("jfl-watch-full");
            let mut watch = watch(scratch.path(), 1024, 1, InlinePool).unwrap();
            let limit = fs::read_to_string("/proc/sys/fs/inotify/max_queued_events").unwrap();
            let limit: usize = limit.trim().parse().unwrap();
            let pending = Arc::clone(&watch.pending);
            let held = lock(&pending);
            fs::create_dir(scratch.path().join("stops")).unwrap();

            // when: each turn raises a creation, a close after writing and a deletion
            let churned = scratch.path().join("Churned.java");
            for _ in 0..limit {
                drop(File::create(&churned).unwrap());
                fs::remove_file(&churned).unwrap();
            }
            drop(held);

            // then
            let overflows = |hint: &Hint| match hint {
                Hint::Rescan(rescan) => rescan.reasons.contains(RescanReason::WatcherOverflow),
                Hint::Changed(_) | Hint::Beside(_) => false,
            };
            assert_eq!(hinted(&mut watch, "the overflow", overflows), Ok(()));
        }
    }

    #[test]
    fn should_hint_nothing_when_a_file_is_only_opened_or_read() {
        // given
        let (mut handler, mut queue) = handler(8);
        let path = PathBuf::from("/w/root/A.java");
        let reads = [
            AccessKind::Open(notify::event::AccessMode::Read),
            AccessKind::Read,
            AccessKind::Close(AccessMode::Read),
        ];

        // when
        for access in reads {
            handler.handle_event(Ok(
                Event::new(EventKind::Access(access)).add_path(path.clone())
            ));
        }
        let after_reads = queue.try_next();
        handler.handle_event(Ok(Event::new(EventKind::Access(AccessKind::Close(
            AccessMode::Write,
        )))
        .add_path(path)));

        // then
        assert_eq!(after_reads, None);
        assert_eq!(
            queue.try_next(),
            Some(Hint::Changed(RelPath::new("A.java").unwrap()))
        );
    }

    #[test]
    fn should_hint_no_path_when_git_an_agent_worktree_or_a_class_file_changes() {
        // given
        let (mut handler, mut queue) = handler(8);
        let event = Event::new(EventKind::Any)
            .add_path(PathBuf::from("/w/root/.git/index"))
            .add_path(PathBuf::from("/w/root/.claude/worktrees/a/src/A.java"));
        let class = Event::new(EventKind::Create(CreateKind::File))
            .add_path(PathBuf::from("/w/root/build/classes/A.class"));

        // when
        handler.handle_event(Ok(event));
        let of_git = queue.try_next();
        handler.handle_event(Ok(class));

        // then: the class file is told of beside the view, for what a look at the build may have read
        let paths = vec![RelPath::new("build/classes/A.class").unwrap()];
        assert_eq!(of_git, None);
        assert_eq!(
            queue.try_next(),
            Some(Hint::Beside(Beside { paths, more: false }))
        );
        assert_eq!(queue.try_next(), None);
    }

    #[test]
    fn should_record_a_new_directory_as_pending_before_its_hint_when_one_is_created() {
        // given
        let (mut handler, mut queue) = handler(8);
        let pending = Arc::clone(&handler.pending);
        let event = Event::new(EventKind::Create(CreateKind::Folder))
            .add_path(PathBuf::from("/w/root/java.base"));

        // when
        handler.handle_event(Ok(event));

        // then
        assert_eq!(
            queue.try_next(),
            Some(Hint::Changed(RelPath::new("java.base").unwrap()))
        );
        let pending = lock(&pending);
        assert_eq!(pending.dirs.len(), usize::from(PER_DIRECTORY));
    }

    #[test]
    fn should_hint_a_dotted_directory_when_it_is_renamed() {
        // given
        let (mut handler, mut queue) = handler(8);
        let event = Event::new(EventKind::Modify(ModifyKind::Name(
            notify::event::RenameMode::Both,
        )))
        .add_path(PathBuf::from("/w/root/mod.a"))
        .add_path(PathBuf::from("/w/root/mod.b"));

        // when
        handler.handle_event(Ok(event));

        // then
        assert_eq!(
            queue.try_next(),
            Some(Hint::Changed(RelPath::new("mod.a").unwrap()))
        );
        assert_eq!(
            queue.try_next(),
            Some(Hint::Changed(RelPath::new("mod.b").unwrap()))
        );
    }

    #[test]
    fn should_end_the_hints_when_the_backend_drops_its_handler() {
        // given
        let (handler, mut queue) = handler(8);

        // when
        drop(handler);

        // then
        assert_eq!(queue.try_next(), rescan(RescanReason::WatchEnded, 0));
        assert_eq!(queue.try_next(), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn should_keep_the_reasons_and_lose_the_watch_when_a_taken_hint_meets_a_mount_change() {
        // given: an overflow rescan and a path hint, each taken as the mount table changed
        let overflow = Hint::Rescan(Rescan {
            reasons: RescanReasons::of(RescanReason::Unnamed),
            dropped: 3,
        });
        let path = Hint::Changed(RelPath::new("src/A.java").unwrap());

        // when
        let lost_overflow = super::lost(overflow);
        let lost_path = super::lost(path);

        // then: both are lost watches; the overflow keeps its reason and count
        let mut both = RescanReasons::of(RescanReason::Unnamed);
        both.insert(RescanReason::WatcherError(WatchErrorKind::Other));
        assert_eq!(
            lost_overflow,
            Hint::Rescan(Rescan {
                reasons: both,
                dropped: 3
            })
        );
        assert_eq!(
            lost_path,
            Hint::Rescan(Rescan {
                reasons: RescanReasons::of(RescanReason::WatcherError(WatchErrorKind::Other)),
                dropped: 1,
            })
        );
    }
}
