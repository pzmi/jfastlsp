//! The view service: the async shell over the view registry's core ([`crate::views`]) and the
//! ports (plan §4, ADR 0017, ADR 0037). The registry does no I/O and fixes the order of
//! `formal/views.qnt`; this shell does the I/O each transition stands for, in that order:
//!
//! - **Open on first request, innermost first.** A request asks [`RepoProbe::resolve`] for the
//!   innermost worktree of its file and opens that view before the request starts, because
//!   [`ViewRegistry::bind`] picks the innermost *open* view: a nested worktree's file must never
//!   bind to its parent (pinned by
//!   `tests/view_service.rs::should_bind_a_nested_worktree_file_to_its_own_view_when_the_parent_is_open`).
//! - **Watch, then scan, then publish.** A view is opened by checking its filesystem
//!   ([`SourceTree::filesystem`]: only a local one is watched), watching, sweeping stale cookies
//!   ([`SourceTree::sweep_cookies`]), reading `HEAD`'s stat set and the clock, listing, reading
//!   and summarising files ([`ServiceConfig::parallelism`] at once), and publishing
//!   generation 1 (pinned by
//!   `tests/view_service.rs::should_hear_of_a_file_written_during_the_open_scan_when_the_watch_came_first`).
//!   A lost watch is re-established before the rescan that may certify the view again.
//! - **The first answer does not wait for the whole view** (plan §1.7, §2.7). A view of more
//!   than [`ServiceConfig::open_whole`] files reads only the request's own directory at its open
//!   and publishes every other listed file as [`Summary::Pending`]: the model's entry at the
//!   listed version with a racy summary, which no stat proves fresh, plus a coverage gap the model
//!   does not contain. The guard is this shell's coverage rule: `count` counts a pending file
//!   among the files and never among the indexed, and the request's `indexed < files` rule makes
//!   every answer from such a generation `ModulePartlyIndexed` (pinned by
//!   `should_answer_partly_indexed_and_then_complete_when_the_open_defers_the_rest` and
//!   `should_read_only_the_requested_file_when_a_request_finds_it_pending`). A pending file
//!   leaves the view only by being read or removed: a request's stat finds it changed (dirty, then
//!   a build that reads just it), a hint, a rescan, or [`ViewService::settle`], whose file events
//!   are made by this shell (not raised by a watcher) and then reconciled and published. The
//!   open is the model's `init`; `doc/formal-models.md` ("The open in two steps") records the
//!   mapping, and why atomic publish holds only when a declared gap counts as stored.
//! - **A parent never holds a nested view's file** (plan §4.2). Each view keeps the nested roots
//!   its last scan skipped (worktrees, repositories, agent worktrees, links) and the views opened
//!   inside it since; a hint under one is dropped. A hint for a file the view does not hold asks
//!   for a rescan, never a read, since the path may be under a directory no scan has seen (a
//!   worktree just created, a `.gitignore`d one); a rescan leaves out every path its listing
//!   (unioned with the tracked files) does not admit, so whatever leaked in leaves
//!   ([`ViewRegistry::exclude`]); a view opened inside an open one makes the parent rescan (pinned
//!   by the `should_keep_*_out_of_*` tests and
//!   `should_drop_a_nested_view_s_files_from_the_parent_when_the_nested_view_opens`).
//! - **The listing, unioned.** Every scan unions the listing with the files the index tracks
//!   ([`RepoProbe::tracked_indexed`]), build-output directories included (IDX-06's card), and hands
//!   it to [`ViewRegistry::reconcile_start`], so a file created while no event could be raised is
//!   read. What a scan could not see (an unreadable directory, an unrepresentable path, a failed
//!   `ls-files`) and every file without a summary (unreadable, refused by the indexer) is a gap:
//!   the answer is `ModulePartlyIndexed`, never complete.
//! - **Nothing behind a symbolic link** (plan §11, IDX-39). A scan leaves out the links the walk met,
//!   but a tracked path may lie behind one it never saw, in an ignored directory, and a link may take
//!   any file's place after the scan. So the rule is not the scan's: [`SourceTree::read`] and
//!   [`SourceTree::stat`] find nothing behind a link, and such a path is a tracked file that is not on
//!   the disk, back in the view once it is a real file
//!   (`should_leave_a_tracked_file_out_and_stay_complete_when_a_link_takes_its_place`,
//!   `should_read_nothing_through_a_link_when_it_takes_a_listed_file_s_place`).
//! - **Other JVM languages** (IDX-16, IDX-34). The view's Kotlin, Groovy, Scala, … sources and
//!   Gradle build scripts are entries beside the `.java` files, listed, unioned with the tracked ones,
//!   stat'ed, deferred, settled and rescanned by the same transitions, so what is said of them is as
//!   fresh as what is said of Java. Such an entry holds the names in its file ([`Summary::Other`])
//!   and each query withdraws `complete` for those that could name its subject
//!   ([`Answer::other_sources`]). The names are held in memory only: a restarted service reads the
//!   files again, and until it has, they are deferred files like any other
//!   (`should_count_an_unread_file_of_another_language_when_the_open_defers_it`). An edit is a file
//!   event; one created is a rescan, as for Java.
//! - **Hints.** A file the view holds is a file event; any other path a hint names (a new
//!   file, a directory, a `.gitignore`, a build file) asks for a rescan, since what changed below
//!   it is not named (`should_rescan_when_a_hint_names_no_java_file`); a cookie of this daemon is
//!   its request's barrier, another daemon's is ignored
//!   (`should_ignore_another_daemon_s_cookie_when_it_is_hinted`). A [`Rescan`] whose reasons
//!   [degrade the watch](crate::source_tree::RescanReasons::degrade_the_watch) is a lost watch
//!   (re-watched at once); any other is an overflow, for every view. Either loses the view's
//!   queued cookies, whose events may have been dropped or folded into it, at once rather than at
//!   their deadline (`should_answer_incomplete_when_a_rescan_comes_in_place_of_the_cookie`).
//! - **The cookie** ([`SourceTree::write_cookie`]) is written into the view's root, through its own
//!   watch, and waited for with a deadline ([`WallClock::deadline`]); a missed deadline is
//!   [`ViewRegistry::cookie_lost`]. A file already of the cookie's name is never removed: the next
//!   attempt's name is taken. The file exists for the microseconds between its create and remove;
//!   another watcher of the worktree sees it come and go.
//! - **What the watch cannot hear** (LSP-10). Every directory a scan admits has to be covered by the
//!   watch ([`Hints::uncovered`]), however it came to be admitted: one that is not is a lost watch,
//!   watched again and then scanned, and until then no answer is complete. What decides the view
//!   from outside those directories is stat'ed before every pin (`ViewService::untold`), at most
//!   [`UNHEARD_CAP`] paths: tracked files the listing left out, files with more than one name,
//!   ignore files with another name or mounted alone, nested roots' `.git`.
//! - **A request that names no file** ([`ViewService::request_on_view`]) has no stat of its own and
//!   rests on the rest: the cookie, the Git stat set, the watch up and the view certain, and the
//!   item above. It lists the worktree only when one of them fails.
//! - **A view is closed once its directory went** (IDX-30; [`crate::root`]): deleted, moved away,
//!   replaced, or its `.git` removed. Each request looks at the root of the open view its file is
//!   under before it binds, and [`ViewService::close_gone`] at every open view's, which the daemon
//!   calls on its tick and never waits for, so a worktree nobody asks about again is freed too. Everything the view owns
//!   goes with it; a worktree made at the path again is opened afresh. Never while a request or a
//!   `sync` uses the view, and never for a root that could not be looked at.
//! - **The Git stat set.** `HEAD`, the ref it names, `packed-refs` and `info/exclude` stand for the
//!   registry's `HEAD`, the index for its index ([`GitObserved`]), so a commit on the checked-out branch,
//!   which leaves `HEAD` itself untouched, is seen at the pin. So is how names are compared with ignore
//!   patterns ([`RepoProbe::name_rules`]): asked for once and then only when the repository's
//!   configuration or `HEAD` moves, and a change of it alone is a change of the view's `HEAD` side.
//! - **Summaries live in the generation.** Each entry carries its summary ([`Summary`]); the
//!   summary store is the cache a view is reopened from. So the store's cap evicting an entry
//!   between a summary and its publish never leaves the build waiting for it (IDX-08's review),
//!   and the registry's atomic-publish guard (plan §7.1) holds by construction here (`Held`).
//!   The store is written after the publish, by [`ViewService::write_back`], never on the way to
//!   one: a cold open's writes cost as much as its parse (`doc/bench/README.md`). An empty store
//!   is not asked at all.
//! - **One summary per content** (IDX-29). Every summary a view holds is found by its key while
//!   anything holds it ([`SharedSummaries`]), before the store is asked: a second view of the same
//!   content shares it
//!   (`should_hold_one_summary_per_key_when_two_views_hold_the_same_content`), written back yet or
//!   not (`should_index_the_same_content_once_when_a_second_view_opens_before_the_write_back`), and
//!   it is freed with the last entry that names it
//!   (`should_free_a_summary_when_the_last_view_holding_it_lets_go`).
//!
//! A rescan re-stats every indexed path and lists the view; it does not narrow the work with
//! [`RepoProbe::changed_since`], which costs more than the stats it would save (39 ms on medium
//! against 9 ms for every stat, `doc/bench/README.md`), so IDX-05's ordering obligations for it
//! do not arise here.
//!
//! One request at a time: the service takes `&mut self`. The daemon (IDX-12) owns it and
//! serialises its requests.

use core::future::Future;
use core::pin::pin;
use core::task::Poll;
use core::task::Waker;
use core::time::Duration;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use jfl_domain::{
    ByteRange, Completeness, Digest, FileSummary, FileUri, Generation, IncompleteReason, KeyHasher,
    ModuleName, Progress, RelPath, SyntaxInputs, SyntaxKey, UnheardKind,
};

use crate::clock::{WallClock, elapsed};
use crate::languages::{
    Reading, SourceKind, indexed_language, is_settings_name, reading, source_kind,
};
use crate::lombok_config::{CONFIG_FILE, LombokConfig, MAX_CONFIG_BYTES, Settings};
use crate::names::{NameRules, alike};
use crate::other_names::{OtherNames, names_key, read_names};
use crate::part::Part;
use crate::project_model::current::LookedAt;
use crate::project_model::layout::SourceSets;
use crate::queries::{FileText, OtherText, Sources};
use crate::repo_probe::{
    GitFile, GitSnapshot, GitStat, HeadState, RepoProbe, RepoProbeError, Worktree,
};
use crate::root::{RootFate, RootSeen};
use crate::scope_facts::SiteSyntax;
use crate::shared_summaries::SharedSummaries;
use crate::source_tree::{
    Above, BUILD_FILES, Beside, Exclusion, FileStat, FsKind, Hint, Hints, Links, ListMode, MTime,
    OtherSources, Rescan, RescanReason, RescanReasons, RootsSeen, SETTINGS_FILES, Skipped,
    SourceTree, SourceTreeError, WatchErrorKind, cookie_name, cookie_stamp, is_cookie,
};
use crate::summary_store::SummaryStore;
use crate::syntax_indexer::{MAX_SOURCE_BYTES, SyntaxIndexers, strip_bom};
use crate::views::{
    Cookie, Entry, Event, FileSeen, GitSeen, Look, Mark, Observed, Published, RequestId, Stamp,
    Stored, ViewError, ViewRegistry,
};

/// A file's summary as a generation holds it.
#[derive(Debug, Clone)]
pub enum Summary {
    /// The file did not exist when it was read.
    Absent,
    /// The file's summary, under the key of the bytes it summarises.
    Indexed {
        /// The key.
        key: SyntaxKey,
        /// The summary.
        summary: Arc<FileSummary>,
    },
    /// A file of another JVM language or a build script, read as text for the names it holds
    /// (IDX-34): it is seen, so no gap, and no resolver reads it. One that could not be read whole,
    /// or as text, is here too with its names hidden, never a [`Gap`](Summary::Gap): that would take
    /// `complete` from answers it cannot touch, while hidden names count against every target.
    Other {
        /// The key of the bytes; `None` when they could not be read whole.
        key: Option<SyntaxKey>,
        /// The names.
        names: Arc<OtherNames>,
    },
    /// What a `lombok.config` may say (IDX-68). One that could not be read whole may say anything: no gap, for it
    /// is counted against each answer that it could change.
    Settings(Arc<LombokConfig>),
    /// The file exists and has no summary: it could not be read whole, or the indexer refused
    /// it. A gap, never an empty summary (ADR 0014).
    Gap,
    /// The file was listed when its view opened and has not been read yet: a gap like [`Gap`]
    /// (the answer is `ModulePartlyIndexed`), whose entry is racy, so no stat proves it fresh and
    /// it leaves the view only by being read: a request's stat, a hint, a rescan or
    /// [`ViewService::settle`] (pinned by
    /// `tests/view_service.rs::should_answer_partly_indexed_and_then_complete_when_the_open_defers_the_rest`).
    ///
    /// [`Gap`]: Summary::Gap
    Pending,
}

impl PartialEq for Summary {
    /// By key: a key names one content (plan §5.4).
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Absent, Self::Absent)
            | (Self::Gap, Self::Gap)
            | (Self::Pending, Self::Pending) => true,
            (Self::Indexed { key: a, .. }, Self::Indexed { key: b, .. }) => a == b,
            (Self::Other { key: a, names: x }, Self::Other { key: b, names: y }) => {
                a == b && (a.is_some() || x == y)
            }
            (Self::Settings(a), Self::Settings(b)) => a == b,
            _ => false,
        }
    }
}

impl Eq for Summary {}

/// Every [`Summary`] carries what it stands for, so a generation holds its summaries whatever
/// the store's cap evicts.
struct Held;

impl Stored<Summary> for Held {
    fn holds(&self, _: &Summary) -> bool {
        true
    }
}

/// One side of the Git stat set (plan §4.3) as a snapshot saw it: `HEAD`, the ref it names and
/// `packed-refs` (the registry's `head`), or the index (its `index`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitObserved {
    /// What `HEAD` named (the `head` side only) and the files' stats; `None` when the snapshot
    /// failed.
    seen: Option<(Option<HeadState>, Vec<GitStat>)>,
    /// Whether every file was settled when it was stat'ed (the racy rule) and `HEAD` readable.
    settled: bool,
    /// How names are compared with ignore patterns (the `head` side only); `None` when Git did not
    /// say.
    names: Option<NameRules>,
}

impl Observed for GitObserved {
    fn proves_unchanged(&self, now: &Self) -> bool {
        self.settled && self.seen.is_some() && self.seen == now.seen && self.names == now.names
    }
}

/// What Git said of how names are compared, and the stats, from before it was asked, of the files that
/// decide it: the configuration, and `HEAD`, which picks what `includeIf "onbranch:…"` includes.
#[derive(Debug)]
struct NamesSeen {
    files: Vec<GitStat>,
    settled: bool,
    /// `None` when Git did not say: that stands until the next request, so that a `git config` which
    /// hangs is waited for once in each.
    names: Option<NameRules>,
}

/// The registry's view of the stat set: `HEAD`, the ref `HEAD` names and `packed-refs` as its
/// `head`, the index as its `index`; nothing proven when the snapshot failed. The configuration is left
/// out: `names` is what of it decides a view.
///
/// Pinned by: `view_service::tests::should_cover_the_branch_ref_when_head_is_observed`.
#[must_use]
pub fn observe_git(
    snapshot: Result<GitSnapshot, RepoProbeError>,
    observed_at: MTime,
    granularity: Duration,
    names: Option<NameRules>,
) -> GitSeen<GitObserved> {
    let Ok(snapshot) = snapshot else {
        let unknown = GitObserved {
            seen: None,
            settled: false,
            names: None,
        };
        return GitSeen {
            head: unknown.clone(),
            index: unknown,
        };
    };
    let part = |index: bool| {
        let files: Vec<GitStat> = snapshot
            .files
            .iter()
            .filter(|f| f.file != GitFile::Config && (f.file == GitFile::Index) == index)
            .cloned()
            .collect();
        let settled = files.iter().all(|f| {
            f.stat
                .is_none_or(|s| s.settled_before(observed_at, granularity))
        });
        (files, settled)
    };
    let (head_files, head_settled) = part(false);
    let (index_files, index_settled) = part(true);
    let readable = snapshot.head != HeadState::Unreadable;
    GitSeen {
        head: GitObserved {
            seen: Some((Some(snapshot.head), head_files)),
            settled: head_settled && readable,
            names,
        },
        index: GitObserved {
            seen: Some((None, index_files)),
            settled: index_settled,
            names: None,
        },
    }
}

/// The service's settings; composition chooses them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceConfig {
    /// The coarsest timestamp step of the filesystems served (the racy rule): the kernel's
    /// coarse clock tick on Linux, a second on HFS+.
    pub granularity: Duration,
    /// How long a request waits for each cookie before it is lost (plan §2.7).
    pub cookie_deadline: Duration,
    /// Names this daemon's cookies ([`cookie_name`]): ASCII letters and digits.
    pub owner: String,
    /// How old a cookie file must be for a view's open to sweep it as stale, far past any
    /// deadline: a live daemon's cookie lives for microseconds.
    pub cookie_sweep_age: Duration,
    /// How many files a view's open or a reconcile stats, reads and summarises at once, each
    /// step on the ports' blocking pool: more than the pool's threads, so a thread finishing one
    /// step finds the next file's waiting rather than idling for the hand-off.
    pub parallelism: usize,
    /// The most files a view opens whole. A larger view's open reads only the request's own
    /// directory (its package) and publishes every other file as [`Summary::Pending`], so the
    /// first answer does not wait for the whole view (plan §1.7's first useful answer, plan
    /// §2.7); [`ViewService::settle`] reads the rest.
    pub open_whole: usize,
    /// The most bytes of source files read and held at once by the files in flight (each from
    /// its read to the end of its parse); a file larger than this is read alone. The count
    /// ([`ServiceConfig::parallelism`]) alone would let 16 files of [`MAX_SOURCE_BYTES`] be held
    /// at once.
    pub read_budget: usize,
    /// The most summaries [`ViewService::write_back`] keeps waiting; past it, a new one is not
    /// kept for the store (the store is a cache: the next open that finds nothing holding that
    /// content re-indexes it), so a daemon that never writes back holds no more than this beyond
    /// its generations.
    pub unwritten_cap: usize,
}

impl ServiceConfig {
    /// Linux's coarse tick (10 ms), a 200 ms cookie deadline (twice plan §1.7's 100 ms
    /// freshness target), cookies swept after a minute, sixteen files in flight (four pool
    /// threads' worth, measured by `just bench-views`), views of up to 256 files opened whole
    /// (about 50 ms of parsing on four cores), 32 MiB of source read at once (two of the
    /// largest files indexed; the medium corpus's mean file is 6 KB), and 65,536 summaries
    /// waiting to be written (about twice the large corpus's files).
    #[must_use]
    pub fn new(owner: &str) -> Self {
        Self {
            granularity: Duration::from_millis(10),
            cookie_deadline: Duration::from_millis(200),
            owner: owner.to_owned(),
            cookie_sweep_age: Duration::from_secs(60),
            parallelism: 16,
            open_whole: 256,
            read_budget: READ_BUDGET,
            unwritten_cap: 65_536,
        }
    }
}

/// Why a request could not be answered at all. Anything the service could not see but could
/// still answer around is an incomplete answer instead.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ServiceError {
    /// The file is in no worktree (or is a worktree's root).
    #[error("the file is in no worktree")]
    NotInWorktree,
    /// Resolving the file's worktree failed.
    #[error("resolving the worktree failed: {0}")]
    Probe(#[from] RepoProbeError),
    /// The view's root could not be listed.
    #[error("the worktree could not be read: {0}")]
    Tree(#[from] SourceTreeError),
    /// The registry refused a transition: a defect of this service.
    #[error("the view registry refused: {0}")]
    View(#[from] ViewError),
    /// A request found no pinnable generation within its rounds of reconciles.
    #[error("no generation became pinnable")]
    NoProgress,
}

/// A pinned request: what it reads from, and how complete that is.
#[derive(Debug, Clone)]
pub struct Answer {
    /// The request, to [`ViewService::finish`].
    pub id: RequestId,
    /// The view it was bound to.
    pub view: FileUri,
    /// Its file under the view's root ([`ViewService::request_on_view`]'s: the name it was bound
    /// through, no file of the view).
    pub path: RelPath,
    /// The pinned generation: the request reads only from it.
    pub generation: Arc<Published<FileSeen, GitObserved, Summary>>,
    /// Its completeness (ADR 0037), gaps included.
    pub completeness: Completeness,
    /// What the view can still catch up with, so which of the completeness's reasons pass.
    pub progress: Progress,
    /// The view the completeness was computed from.
    pub complete_view: FileUri,
    /// How many files of other JVM languages the view's last scan counted and has no entry for
    /// ([`Answer::other_sources`]).
    pub unlisted_others: u32,
    /// What the `lombok.config`s above the view's root hold ([`SourceTree::read_above`]).
    pub settings_above: Arc<Above>,
    /// Whether the view may have a `lombok.config` that no entry shows ([`Answer::settings`]).
    ///
    /// Pinned by: `tests/view_service.rs::should_not_know_the_settings_when_a_config_may_be_where_it_cannot_look`.
    pub settings_unseen: bool,
    /// The directories whose Gradle settings file is a link, which has no entry: each is a build like any other.
    ///
    /// Pinned by: `tests/view_service.rs::should_know_a_build_when_its_settings_file_is_a_link`.
    pub linked_builds: Arc<Vec<RelPath>>,
    /// Each cookie's round trip, written to delivered (at most two).
    pub cookie_round_trips: Vec<Duration>,
    /// The look on whose findings it may rest ([`Pin::look`](crate::views::Pin::look)): what it read where the watch hears is
    /// of the generation's moment. What it read elsewhere is the caller's to stat, from now on.
    ///
    /// Pinned by: `tests/view_service.rs::should_rest_on_no_look_when_something_it_read_may_have_changed`.
    pub look: Option<Look>,
    /// What the build says of the source sets, by that look: the caller's, who knows what looks find. `None` here.
    pub source_sets: Option<SourceSets>,
}

/// How an open view stands as the service last knew it, no question asked ([`ViewService::standing`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Standing {
    /// Its worktree's root.
    pub root: FileUri,
    /// The published generation.
    pub generation: Generation,
    /// Its files, those that no scan could see among them.
    pub files: u32,
    /// Those with a summary.
    pub indexed: u32,
    /// Files that were read and changed since.
    pub stale: u32,
    /// Changes known of and not published: those files, others that came or went, and a listing or a build due.
    pub pending: u32,
    /// What keeps an answer of now from being complete. Empty proves nothing: only a request looks for the changes that
    /// nothing told of yet.
    pub because: Vec<IncompleteReason>,
    /// Its files with a syntax error, as they were read last.
    pub broken: Broken,
}

/// The files of a view with a syntax error (PREC-25).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Broken {
    /// How many there are.
    pub files: u32,
    /// The first of them, [`MAX_BROKEN_NAMED`] at most and by path: those first that no diagnostic names, with the line, from
    /// 0, that the error is seen on.
    pub first: Vec<(RelPath, Option<u32>)>,
}

/// The most files with a syntax error that [`Broken`] names.
pub const MAX_BROKEN_NAMED: usize = 5;

impl Broken {
    /// Those of `published`: a walk over it, which only a status asks for.
    fn of(published: &Published<FileSeen, GitObserved, Summary>) -> Self {
        let broken = || {
            let entries = published.index.iter();
            entries.filter_map(|(path, entry)| match &entry.summary {
                Some(Summary::Indexed { summary, .. }) if summary.syntax_errors() => {
                    Some((path, summary.unreported_error()))
                }
                _ => None,
            })
        };
        let unreported = broken().filter(|(_, line)| line.is_some());
        let reported = broken().filter(|(_, line)| line.is_none());
        let first = unreported.chain(reported).take(MAX_BROKEN_NAMED);
        Self {
            files: u32::try_from(broken().count()).unwrap_or(u32::MAX),
            first: first.map(|(path, line)| (path.clone(), line)).collect(),
        }
    }
}

impl Answer {
    /// The other JVM languages' sources and the build scripts of the pinned generation: each query
    /// withdraws `complete` for those that could name what it answers about (IDX-16, IDX-34). With them the files
    /// that have no summary, a gap or not read yet, one of which may declare what a name is taken for, and those with a
    /// syntax error, whose summary may lack a type. Walks the generation: the query cache keeps it with the generation's name tables.
    #[must_use]
    pub fn other_sources(&self) -> OtherSources {
        let files = self
            .generation
            .index
            .iter()
            .filter_map(|(path, entry)| match &entry.summary {
                Some(Summary::Other { key, names }) => Some((path, Some((*key, names)))),
                Some(Summary::Pending) | None => Some((path, None)),
                Some(
                    Summary::Absent | Summary::Indexed { .. } | Summary::Settings(_) | Summary::Gap,
                ) => None,
            });
        let unread = self
            .generation
            .index
            .iter()
            .filter(|(_, entry)| match &entry.summary {
                Some(Summary::Gap | Summary::Pending) | None => true,
                Some(Summary::Indexed { summary, .. }) => summary.syntax_errors(),
                Some(Summary::Absent | Summary::Other { .. } | Summary::Settings(_)) => false,
            })
            .map(|(path, _)| path);
        OtherSources::new(files, self.unlisted_others)
            .with_builds(&self.linked_builds)
            .with_unread(unread)
    }

    /// What the `lombok.config`s of the pinned generation and those above its root may say. Walks the generation,
    /// as [`Answer::other_sources`] does, and takes a path's name only where its summary does not tell what it is:
    /// the first query of a generation pays for every file here.
    ///
    /// Pinned by: `tests/view_service.rs::should_count_only_a_config_as_one_when_files_have_no_summary`.
    #[must_use]
    pub fn settings(&self) -> Settings {
        let listed =
            self.generation
                .index
                .iter()
                .filter_map(|(path, entry)| match &entry.summary {
                    Some(Summary::Settings(config)) => Some((path, Some(&**config))),
                    // A file's name decides which of these it gets, so a config has no other's.
                    Some(Summary::Absent | Summary::Indexed { .. } | Summary::Other { .. }) => None,
                    Some(Summary::Gap | Summary::Pending) | None => {
                        is_settings_name(path.file_name()).then_some((path, None))
                    }
                });
        let unknown = [None];
        let above = self.settings_above.as_ref();
        let above = above.as_deref().unwrap_or(&unknown);
        Settings::new(listed, above, self.settings_unseen)
    }
}

/// An open view's I/O side.
struct Opened<W> {
    worktree: Worktree,
    /// The directory it was opened on, seen before its watch was set; `None` while it could not be.
    root: Option<RootSeen>,
    kind: FsKind,
    watch: Option<W>,
    /// Why the view was not watched, the first time that a watch was refused or lost, and whether the caller
    /// was told ([`ViewService::take_unwatched`]).
    unwatched: Option<(Unwatched, bool)>,
    /// What the last scan could not see.
    scan_gaps: u64,
    /// How many of those no other scan would mend ([`Listing::unsure_count`](crate::source_tree::Listing::unsure_count)).
    lasting_gaps: u64,
    /// The last scan's [`Listing::unknown_ignores`](crate::source_tree::Listing::unknown_ignores).
    unknown_ignores: u64,
    /// How many files of other JVM languages the last scan counted and has no entry for.
    unlisted_others: u32,
    /// What the last scan read above the root ([`Answer::settings_above`]).
    settings_above: Arc<Above>,
    /// Whether the last scan found a `lombok.config` it cannot read: a link.
    settings_hidden: bool,
    /// See [`Answer::linked_builds`].
    linked_builds: Arc<Vec<RelPath>>,
    /// The roots of other views below this one, as the last scan skipped them (nested worktrees
    /// and repositories, agent worktrees, links) or as they were opened since: their files are
    /// never this view's.
    nested: Vec<RelPath>,
    /// The published generation's gaps: (generation, files counted, files indexed).
    counts: (Generation, u32, u32),
    /// [`tally`] of the published generation's entries, which a part's publish adjusts by the
    /// paths it read rather than walking the view (IDX-09d).
    tally: (usize, usize),
    /// The files the open left [`Summary::Pending`] and no build has read yet, in order.
    deferred: BTreeSet<RelPath>,
    /// The names looked for in them ([`ViewService::unread_naming`]), the last one asked about last.
    searches: Vec<Search>,
    /// Whether the settle has delivered them.
    delivered: bool,
    /// The request that asked about it last ([`RequestId`]'s number), for the settle's order.
    asked: u64,
    /// What the watch cannot tell, as the last scan found it.
    unheard: Unheard,
    /// Whether the last cookie could not be written for a reason that lasts (a read-only worktree).
    ///
    /// Pinned by: `tests/view_service.rs::should_say_the_cookie_can_be_written_when_only_the_git_entry_was_away`.
    cookie_refused: bool,
    /// Whether the next rescan reads every file again, trusting no stat: the directory may be another
    /// than the one the entries were read from, with equal stats ([`ViewService::doubt_the_stats`]).
    reread: bool,
    looked: Looked,
}

/// What tells which changes a look at a view's build does not read ([`ViewService::look_start`]).
#[derive(Debug, Default)]
struct Looked {
    /// One is under way, and which included builds it reads is not known yet.
    running: bool,
    /// The builds that the last one read.
    at: Arc<LookedAt>,
    /// The last files beside the view's that changed: such a path that is gone was a file's.
    beside: VecDeque<RelPath>,
    /// How many paths were stat'ed for it since the last one ended.
    asked: usize,
}

/// How many paths are stat'ed between two looks to know whether a change is a file's: a checkout names thousands, and
/// one look more costs less.
const LOOKED_STATS: usize = 64;

/// How many names a view's deferred files are looked through for at once: one more forgets the name not
/// asked about for longest, whose look then starts again.
const SEARCHES: usize = 8;

/// The files one job of a look for a name reads, about 5 ms warm.
const SEARCH_BATCH: usize = 64;

/// A look for a name in the files a view has not read yet ([`ViewService::unread_naming`]), kept from one
/// request to the next.
#[derive(Debug)]
struct Search {
    name: String,
    /// The deferred files not looked at.
    unseen: BTreeSet<RelPath>,
    /// Those looked at before the view was listed again. They may have changed since, so they count as not
    /// looked at, and come after `unseen`: a view that every request lists again would else have the same
    /// first files looked at each time.
    before: BTreeSet<RelPath>,
    /// Those that may write the name, not indexed yet.
    found: BTreeSet<RelPath>,
    /// Whether the view was listed again since: the sets are of the listing before.
    relisted: bool,
}

impl Search {
    /// A look for `name` in the `deferred` files that has not begun. Files called by the name count as found,
    /// and those of other JVM languages: they may use a declaration by a name of their own.
    fn new(name: &str, deferred: &BTreeSet<RelPath>) -> Self {
        let known = |path: &RelPath| is_other(path) || is_file_of(path, name);
        let declaring = deferred.iter().filter(|path| !tells_tools_only(path));
        let (found, unseen) = declaring.cloned().partition(known);
        Self {
            name: name.to_owned(),
            unseen,
            before: BTreeSet::new(),
            found,
            relisted: false,
        }
    }

    /// The same look for the `deferred` files of the view's new listing, if there is one. What was found
    /// stays found: at worst such a file is read early and does not write the name any more. A listing defers no
    /// file that was not deferred before: it reads a new one.
    ///
    /// Pinned by: `tests/view_service.rs::should_read_the_file_called_by_the_name_first_when_the_view_is_listed_again`
    /// and `..::should_go_on_with_the_look_for_a_name_when_each_request_lists_the_view_again`.
    fn over(mut self, deferred: &BTreeSet<RelPath>) -> Self {
        if core::mem::take(&mut self.relisted) {
            self.found.retain(|path| deferred.contains(path));
            self.unseen.retain(|path| deferred.contains(path));
            let looked =
                |path: &&RelPath| !self.found.contains(*path) && !self.unseen.contains(*path);
            let declaring = deferred.iter().filter(|path| !tells_tools_only(path));
            self.before = declaring.filter(looked).cloned().collect();
        }
        self
    }

    /// The next file to look at.
    fn pop(&mut self) -> Option<RelPath> {
        self.unseen.pop_first().or_else(|| self.before.pop_first())
    }

    /// How many files may write the name, those not looked at included.
    fn left(&self) -> usize {
        let unseen = self.unseen.len().saturating_add(self.before.len());
        unseen.saturating_add(self.found.len())
    }
}

fn is_other(path: &RelPath) -> bool {
    crate::source_tree::is_other_source_name(path.file_name())
}

/// Whether `path` is read for the build's tools alone, so that it declares nothing.
fn tells_tools_only(path: &RelPath) -> bool {
    source_kind(path.file_name()) == Some(SourceKind::Tools)
}

/// Whether `path` is the file a type called `name` is declared in, going by the file's name alone.
fn is_file_of(path: &RelPath, name: &str) -> bool {
    alike(stem(path), name) && !is_other(path)
}

/// The file's name without its extension.
fn stem(path: &RelPath) -> &str {
    let name = path.file_name();
    name.rsplit_once('.').map_or(name, |(stem, _)| stem)
}

/// That a view's watch was refused or lost, for the log: an event's fixed name and why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unwatched {
    /// `watch_refused` or `watch_lost`.
    pub event: &'static str,
    /// Why, in one word.
    pub reason: &'static str,
}

impl Unwatched {
    fn refused(error: SourceTreeError) -> Self {
        let reason = match error {
            SourceTreeError::WatchFailed(kind) => watch_error(kind),
            _ => "other",
        };
        Self {
            event: "watch_refused",
            reason,
        }
    }

    fn lost(reasons: RescanReasons) -> Self {
        let reason = reasons.iter().find_map(|reason| match reason {
            RescanReason::WatcherError(kind) => Some(watch_error(kind)),
            RescanReason::WatchEnded => Some("ended"),
            _ => None,
        });
        Self {
            event: "watch_lost",
            reason: reason.unwrap_or("other"),
        }
    }
}

/// `kind` in one word.
const fn watch_error(kind: WatchErrorKind) -> &'static str {
    match kind {
        WatchErrorKind::LimitReached => "limit_reached",
        WatchErrorKind::Io => "io",
        WatchErrorKind::Other => "other",
    }
}

impl<W> Opened<W> {
    /// Keeps why the view is not watched, unless something was kept before.
    fn not_watched(&mut self, why: Unwatched) {
        self.unwatched.get_or_insert((why, false));
    }

    /// The next `count` deferred files to read: those that may write a name asked about, the last one's
    /// first and of each name's first the files called by it, then the rest in order.
    fn next(&self, count: usize) -> Vec<RelPath> {
        // Nothing asked about is left to find: the order alone, without a set of what was taken.
        if self.searches.iter().all(|s| s.found.is_empty()) {
            return self.deferred.iter().take(count).cloned().collect();
        }
        // The second time a file comes, `taken` drops it.
        let named = self.searches.iter().rev().flat_map(|s| {
            let called = s.found.iter().filter(move |path| is_file_of(path, &s.name));
            called.chain(&s.found)
        });
        let mut taken = BTreeSet::new();
        named
            .chain(&self.deferred)
            .filter(|path| self.deferred.contains(*path) && taken.insert(*path))
            .take(count)
            .cloned()
            .collect()
    }

    /// Keeps `search` for the next request, and the oldest no longer once there are too many.
    fn keep(&mut self, search: Search) {
        self.searches.push(search);
        if self.searches.len() > SEARCHES {
            self.searches.remove(0);
        }
    }
}

/// The look at the open views' roots that is out ([`ViewService::close_gone`]).
struct Looking {
    /// The roots asked about, each with what its view was opened on.
    of: Vec<(FileUri, RootSeen)>,
    /// What is seen there, in that order.
    answer: RootsSeen,
}

/// What decides the view and can change with no event, as the last scan and the published
/// generation have it: [`ViewService::untold`] stats it before each pin.
#[derive(Debug, Default)]
struct Unheard {
    /// The files the view holds that its listing left out: tracked, in a build's output or
    /// ignored, where a watch may not be.
    files: Vec<RelPath>,
    /// The files of the published generation with more than one name ([`FileStat::links`]).
    linked: BTreeSet<RelPath>,
    /// The files the view holds that are mount points ([`Listing::mounted`](crate::source_tree::Listing)).
    mounted: Vec<RelPath>,
    /// Each nested root's `.git`: once it is gone, the files below are this view's. And each `lombok.config` that
    /// is a link where the listing did not look.
    markers: Vec<RelPath>,
    /// Where a `.git` would make a file of `files` another view's, or a `lombok.config` count for one.
    unmarked: Vec<RelPath>,
    /// The listing's [`Listing::indirect_ignores`](crate::source_tree::Listing), as they were
    /// when it was taken.
    ignores: Vec<(RelPath, IgnoreSeen)>,
    /// The directories the last scan admitted and the watch did not cover then: covered at the
    /// pin, or a lost watch.
    uncovered: Vec<RelPath>,
    /// Past the cap, where the next pin's stats begin.
    next: usize,
}

impl Unheard {
    /// Everything a pin stats, by class.
    fn checks(&self) -> impl Iterator<Item = Check<'_>> {
        let git = |there| move |path| Check::Git { path, there };
        self.files
            .iter()
            .map(Check::File)
            .chain(self.linked.iter().map(Check::File))
            .chain(self.mounted.iter().map(Check::File))
            .chain(self.markers.iter().map(git(true)))
            .chain(self.unmarked.iter().map(git(false)))
            .chain(
                self.ignores
                    .iter()
                    .map(|(path, was)| Check::Ignore { path, was }),
            )
    }

    /// How many of each class.
    fn counts(&self) -> [(UnheardKind, usize); 5] {
        [
            (UnheardKind::TrackedUnlisted, self.files.len()),
            (UnheardKind::SeveralNames, self.linked.len()),
            (UnheardKind::MountedFiles, self.mounted.len()),
            (
                UnheardKind::GitEntries,
                self.markers.len().saturating_add(self.unmarked.len()),
            ),
            (UnheardKind::IgnoreFiles, self.ignores.len()),
        ]
    }

    /// How many stats a whole check takes.
    fn len(&self) -> usize {
        self.counts()
            .iter()
            .fold(0, |sum, (_, n)| sum.saturating_add(*n))
    }

    /// Why no answer is complete, when there are more than [`UNHEARD_CAP`].
    fn over_limit(&self) -> Option<IncompleteReason> {
        let paths = self.len();
        let counts = self.counts();
        let (largest, of_largest) = counts.iter().max_by_key(|(_, n)| *n)?;
        let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        (paths > UNHEARD_CAP).then(|| IncompleteReason::UnheardPathsOverLimit {
            paths: count(paths),
            largest: *largest,
            of_largest: count(*of_largest),
            limit: count(UNHEARD_CAP),
        })
    }
}

/// One path a pin stats.
#[derive(Debug, Clone, Copy)]
enum Check<'a> {
    /// A file the view holds, against its entry.
    File(&'a RelPath),
    /// A `.git`, or a `lombok.config`, that was there or not.
    Git { path: &'a RelPath, there: bool },
    /// An ignore file, against what the last scan saw of it.
    Ignore {
        path: &'a RelPath,
        was: &'a IgnoreSeen,
    },
}

/// What a stat of an ignore file saw, or why it could not see.
type IgnoreSeen = Result<FileSeen, SourceTreeError>;

/// Whether `now` shows the ignore file as `was`. The same refusal twice is no change: what cannot be
/// reached is not read by the walk either. Not so a stat that was never made.
fn same_rules(was: &IgnoreSeen, now: &IgnoreSeen) -> bool {
    match (was, now) {
        (Ok(was), Ok(now)) => was.proves_unchanged(now),
        (Err(SourceTreeError::Interrupted), _) => false,
        (Err(SourceTreeError::Io(std::io::ErrorKind::Unsupported)), _) => false,
        (Err(was), Err(now)) => was == now,
        _ => false,
    }
}

/// What [`ViewService::untold`] found just before a pin.
#[derive(Debug)]
struct Untold {
    /// Something changed, or may have: it is delivered, so no answer is complete before a build.
    changed: bool,
    /// There was more to stat than [`UNHEARD_CAP`]: the answer may not be complete.
    over_limit: Option<IncompleteReason>,
}

/// What a scan found: the paths the view admits, the stats the listing took, its gaps, and the
/// nested roots it skipped.
struct Scan {
    paths: BTreeSet<RelPath>,
    stats: BTreeMap<RelPath, FileStat>,
    gaps: u64,
    lasting_gaps: u64,
    unknown_ignores: u64,
    nested: Vec<RelPath>,
    unlisted_others: u32,
    settings_above: Above,
    settings_hidden: bool,
    linked_builds: Vec<RelPath>,
    unheard: Unheard,
    /// Every directory it admitted.
    dirs: Vec<RelPath>,
}

/// The `lombok.config`s of the directories that a listing did not read.
#[derive(Debug, Default)]
struct UnlistedSettings {
    files: Vec<RelPath>,
    links: Vec<RelPath>,
    /// Where none is.
    absent: Vec<RelPath>,
    /// How many could not be looked for.
    gaps: u64,
}

/// One summarised file: its path, what the stat saw before the read, the summary, and whether
/// the indexer made it (so the store does not hold it yet: [`ViewService::write_back`]).
struct Summarised {
    path: RelPath,
    seen: FileSeen,
    summary: Summary,
    fresh: bool,
}

/// Summaries indexed but not yet written to the store, by key.
type Unwritten = BTreeMap<SyntaxKey, Arc<FileSummary>>;

/// Runs `job` over every item, at most `width` at once, and returns the outputs in completion
/// order. Each job awaits the ports, whose blocking work runs on their pool; this future only
/// polls them, so `width` jobs in flight keep that many pool threads busy.
///
/// Pinned by:
/// `view_service::tests::should_keep_at_most_width_jobs_in_flight_and_return_each_output_once_when_jobs_stay_pending`.
pub(crate) async fn bounded<'a, I, T, F, Fut>(width: usize, items: I, job: F) -> Vec<T>
where
    I: IntoIterator,
    F: Fn(I::Item) -> Fut,
    Fut: Future<Output = T> + Send + 'a,
{
    type Job<'a, T> = core::pin::Pin<Box<dyn Future<Output = T> + Send + 'a>>;
    let width = width.max(1);
    let mut queue = items.into_iter();
    let mut running: Vec<Job<'a, T>> = Vec::with_capacity(width);
    let mut done = Vec::new();
    loop {
        while running.len() < width {
            let Some(item) = queue.next() else {
                break;
            };
            running.push(Box::pin(job(item)));
        }
        if running.is_empty() {
            return done;
        }
        let finished = core::future::poll_fn(|cx| {
            let mut out = Vec::new();
            running.retain_mut(|job| match job.as_mut().poll(cx) {
                Poll::Ready(value) => {
                    out.push(value);
                    false
                }
                Poll::Pending => true,
            });
            if out.is_empty() {
                Poll::Pending
            } else {
                Poll::Ready(out)
            }
        })
        .await;
        done.extend(finished);
    }
}

/// [`ServiceConfig::read_budget`]'s default: 32 MiB.
const READ_BUDGET: usize = 2 * MAX_SOURCE_BYTES;

/// Bytes of source read and not yet parsed, bounded: a permit is granted while the total stays
/// within the limit, or when nothing else is held (so a file larger than the limit is read
/// alone), and every release wakes the waiting tasks.
///
/// Pinned by: `view_service::tests::should_hold_at_most_the_budget_when_reads_ask_for_more`.
struct ReadBudget {
    limit: usize,
    state: Mutex<(usize, Vec<Waker>)>,
}

/// Bytes held of a [`ReadBudget`], returned when dropped.
struct Permit<'a> {
    budget: &'a ReadBudget,
    bytes: usize,
}

impl ReadBudget {
    fn new(limit: usize) -> Self {
        Self {
            limit,
            state: Mutex::new((0, Vec::new())),
        }
    }

    fn lock(&self) -> MutexGuard<'_, (usize, Vec<Waker>)> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn try_acquire(&self, bytes: usize, waker: Option<&Waker>) -> Option<Permit<'_>> {
        let mut state = self.lock();
        let held = state.0;
        if held == 0 || held.saturating_add(bytes) <= self.limit {
            state.0 = held.saturating_add(bytes);
            return Some(Permit {
                budget: self,
                bytes,
            });
        }
        if let Some(waker) = waker {
            state.1.push(waker.clone());
        }
        None
    }

    async fn acquire(&self, bytes: usize) -> Permit<'_> {
        core::future::poll_fn(|cx| match self.try_acquire(bytes, Some(cx.waker())) {
            Some(permit) => Poll::Ready(permit),
            None => Poll::Pending,
        })
        .await
    }
}

impl Drop for Permit<'_> {
    fn drop(&mut self) {
        let waiting = {
            let mut state = self.budget.lock();
            state.0 = state.0.saturating_sub(self.bytes);
            core::mem::take(&mut state.1)
        };
        for waker in waiting {
            waker.wake();
        }
    }
}

/// How many store writes [`ViewService::write_back`] keeps in flight. One at a time, each write
/// waits for a hand-off to a pool thread and back (66 µs on the bench VM), more than a write in
/// key order costs; four threads also write faster than one (`just bench-views`' stages).
const WRITERS: usize = 4;

/// A snapshot of Git's files, and when it was asked for.
type GitLook = (MTime, Result<GitSnapshot, RepoProbeError>);

/// Nothing untold, and no limit passed.
const NOTHING_UNTOLD: Untold = Untold {
    changed: false,
    over_limit: None,
};

/// The most paths [`ViewService::untold`] stats before a pin, `.git` entries counted: one for each
/// nested root and one for each directory above a tracked file the listing leaves out. Past it no
/// answer is complete ([`IncompleteReason::UnheardPathsOverLimit`]) and each pin stats the next
/// this many in turn: so changes are still found, and a view whose paths went back under the cap
/// is whole again within a turn, with no rescan. A request that names no file rescans too, so
/// it is answered from the disk. `doc/bench/README.md` (LSP-10) has what a pin costs.
///
/// Pinned by: `tests/view_service.rs::should_never_claim_complete_when_more_than_the_cap_goes_unheard`
/// and `tests/view_service.rs::should_recover_when_the_paths_past_the_cap_are_gone_and_only_files_are_asked`.
pub const UNHEARD_CAP: usize = 4096;

/// How many stats one job of [`ViewService::stat_batches`] takes, and how many jobs run at once.
const STAT_BATCH: usize = 256;
const STATTERS: usize = 4;

/// How many names a cookie tries before it is lost ([`cookie_name`]'s attempts).
const COOKIE_ATTEMPTS: u32 = 3;

/// The registry this service drives.
pub type Registry = ViewRegistry<FileSeen, GitObserved, Summary>;

/// The most reconciles one request waits through before giving up ([`ServiceError::NoProgress`]):
/// a request needs at most two publishes (plan §4.3), plus one for its first cookie's events.
const MAX_ROUNDS: u32 = 8;

/// A file's text for the queries, read through the service's ports: only while the file's bytes
/// are the ones a generation's key names, so a position or a Javadoc never comes from a newer
/// file than the summary it is read with (pinned by
/// `jfl-lang-java`'s `tests/queries.rs::should_leave_out_a_file_and_say_so_when_it_changed_after_the_pin`).
#[derive(Debug)]
pub struct ServiceSources<'s, T, X, H> {
    tree: &'s T,
    indexer: &'s X,
    hasher: &'s H,
}

impl<T, X, H> ServiceSources<'_, T, X, H>
where
    T: SourceTree,
    X: SyntaxIndexers,
    H: KeyHasher + Clone + Send + Sync,
{
    /// The text of `root/path` when it is whole and `key_of` its content's digest is `key`.
    async fn text_of(
        &self,
        root: &FileUri,
        path: &RelPath,
        key: SyntaxKey,
        key_of: impl FnOnce(Digest) -> SyntaxKey + Send,
    ) -> Option<String> {
        let limit = MAX_SOURCE_BYTES.saturating_add(4);
        let read = self.tree.read(root, path, limit).await.ok()?;
        if read.truncated {
            return None;
        }
        let bytes = strip_bom(&read.bytes);
        let mut digest = self.hasher.clone();
        digest.update(bytes);
        if key_of(digest.finish()) != key {
            return None;
        }
        Some(core::str::from_utf8(bytes).ok()?.to_owned())
    }
}

impl<T, X, H> Sources for ServiceSources<'_, T, X, H>
where
    T: SourceTree,
    X: SyntaxIndexers,
    H: KeyHasher + Clone + Send + Sync,
{
    fn text(
        &self,
        root: &FileUri,
        path: &RelPath,
        key: &SyntaxKey,
    ) -> impl Future<Output = Option<Arc<FileText>>> + Send {
        let key = *key;
        async move {
            let language = indexed_language(path.file_name())?;
            let inputs = self.indexer.key_inputs(language)?;
            let key_of = |file| {
                SyntaxKey::derive(
                    &SyntaxInputs {
                        file,
                        grammar: inputs.grammar.name,
                        grammar_version: inputs.grammar.version,
                        summariser_version: inputs.summariser_version,
                    },
                    self.hasher.clone(),
                )
            };
            let text = self.text_of(root, path, key, key_of).await?;
            FileText::new(language, text).map(Arc::new)
        }
    }

    fn other_text(
        &self,
        root: &FileUri,
        path: &RelPath,
        reading: Reading,
        key: &SyntaxKey,
    ) -> impl Future<Output = Option<OtherText>> + Send {
        let key = *key;
        let key_of = move |file| names_key(reading, file, self.hasher.clone());
        async move { OtherText::new(self.text_of(root, path, key, key_of).await?) }
    }

    fn site_syntax(
        &self,
        text: &Arc<FileText>,
        name: ByteRange,
        part: Part,
    ) -> impl Future<Output = Option<SiteSyntax>> + Send {
        self.indexer.site_syntax(Arc::clone(text), name, part)
    }

    fn sites_syntax(
        &self,
        text: &Arc<FileText>,
        names: Vec<ByteRange>,
        part: Part,
    ) -> impl Future<Output = Vec<Option<SiteSyntax>>> + Send {
        self.indexer.sites_syntax(Arc::clone(text), names, part)
    }
}

/// The view service over the ports: `T` the source tree, `P` the repository probe, `X` the syntax
/// indexers (one per language, [`SyntaxIndexers`]: each file goes to its language's), `S` the
/// summary store, `C` the wall clock, `H` the key hasher.
pub struct ViewService<T: SourceTree, P, X, S, C, H> {
    tree: T,
    probe: P,
    indexer: X,
    store: S,
    clock: C,
    hasher: H,
    config: ServiceConfig,
    registry: Registry,
    views: BTreeMap<FileUri, Opened<T::Watch>>,
    /// What Git last said of how names are compared, by the worktree's root.
    names: BTreeMap<FileUri, NamesSeen>,
    /// Each cookie waited for: (root, stamp) to its request.
    cookies: BTreeMap<(FileUri, u64), RequestId>,
    /// Hints taken from a watch and not yet applied, in the order taken: a hint leaves only once
    /// its [`ViewService::apply`] has finished, so a request future dropped while it takes or
    /// applies hints loses none (the next drain applies them first; applying a hint twice is
    /// harmless, every event it delivers being idempotent).
    ///
    /// Pinned by: `tests/view_service.rs::should_answer_fresh_or_incomplete_when_a_request_is_dropped_while_it_takes_hints`
    /// and `tests/view_service.rs::should_answer_fresh_or_incomplete_when_a_request_is_dropped_while_it_applies_a_hint`.
    taken: VecDeque<(FileUri, Hint)>,
    /// Summaries the indexer made that the store does not hold yet, by key: written after
    /// the publish, by [`ViewService::write_back`], since a generation holds its own summaries
    /// and the store is only the cache a view reopens from.
    unwritten: Unwritten,
    /// The summaries the views hold, by key: one per content, whichever view read it first.
    shared: SharedSummaries,
    /// The names of other languages' files the views hold, likewise (IDX-34); never in the store.
    shared_names: SharedSummaries<OtherNames>,
    /// The views closed since [`ViewService::take_closed`].
    closed: Vec<FileUri>,
    /// The look at the open views' roots that has not answered yet: at most one, for all of them.
    looking: Option<Looking>,
    next_request: u64,
    stamp: u64,
}

enum Either<A, B> {
    Left(A),
    Right(B),
}

/// `a` or `b`, whichever resolves first, `a` when both are ready.
async fn first<A: Future, B: Future>(a: A, b: B) -> Either<A::Output, B::Output> {
    let mut a = pin!(a);
    let mut b = pin!(b);
    core::future::poll_fn(|cx| {
        if let Poll::Ready(out) = a.as_mut().poll(cx) {
            return Poll::Ready(Either::Left(out));
        }
        if let Poll::Ready(out) = b.as_mut().poll(cx) {
            return Poll::Ready(Either::Right(out));
        }
        Poll::Pending
    })
    .await
}

/// The outputs of `a` and `b`, polled together.
async fn both<A: Future, B: Future>(a: A, b: B) -> (A::Output, B::Output) {
    let mut a = pin!(a);
    let mut b = pin!(b);
    let mut left = None;
    let mut right = None;
    core::future::poll_fn(|cx| {
        if left.is_none()
            && let Poll::Ready(out) = a.as_mut().poll(cx)
        {
            left = Some(out);
        }
        if right.is_none()
            && let Poll::Ready(out) = b.as_mut().poll(cx)
        {
            right = Some(out);
        }
        match (left.take(), right.take()) {
            (Some(l), Some(r)) => Poll::Ready((l, r)),
            (l, r) => {
                left = l;
                right = r;
                Poll::Pending
            }
        }
    })
    .await
}

/// `dir`'s `.git`.
fn marker(dir: &str) -> Option<RelPath> {
    RelPath::new(&format!("{dir}/.git")).ok()
}

/// The `.git` of every directory above one of `files`, the root's left out.
fn markers_above(files: &[RelPath]) -> Vec<RelPath> {
    dirs_above(files).into_iter().filter_map(marker).collect()
}

/// Every directory above one of `files`, the root left out.
fn dirs_above(files: &[RelPath]) -> BTreeSet<&str> {
    let mut dirs = BTreeSet::new();
    for file in files {
        let mut path = file.as_str();
        while let Some((dir, _)) = path.rsplit_once('/') {
            if !dirs.insert(dir) {
                break;
            }
            path = dir;
        }
    }
    dirs
}

/// Whether the published `entry` has more than one name.
fn linked(entry: &Entry<FileSeen, Summary>) -> bool {
    entry.seen.stat.is_some_and(|stat| stat.links > 1)
}

/// Whether `path` is `dir` or below it.
fn under(path: &RelPath, dir: &RelPath) -> bool {
    path.as_str()
        .strip_prefix(dir.as_str())
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

/// The files of `published` (present ones and gaps, plus `scan_gaps` the scan could not see) and
/// how many of them have a summary: fewer is `ModulePartlyIndexed`.
fn count(published: &Published<FileSeen, GitObserved, Summary>, scan_gaps: u64) -> (u32, u32) {
    let (entries, indexed) = published
        .index
        .values()
        .fold((0, 0), |sum, e| add(sum, tally(e)));
    counted((entries, indexed), scan_gaps)
}

/// What one entry adds to [`count`]: whether it is a file counted (present, or a gap) and
/// whether it is indexed.
fn tally(entry: &Entry<FileSeen, Summary>) -> (usize, usize) {
    let gap = matches!(entry.summary, Some(Summary::Gap | Summary::Pending) | None);
    // One whose names are hidden counts here too: it is answered for by its hidden names.
    let other = matches!(
        entry.summary,
        Some(Summary::Other { .. } | Summary::Settings(_))
    );
    let indexed = other || matches!(entry.summary, Some(Summary::Indexed { .. }));
    (
        usize::from(entry.seen.stat.is_some() || gap || other),
        usize::from(indexed),
    )
}

const fn add(a: (usize, usize), b: (usize, usize)) -> (usize, usize) {
    (a.0.saturating_add(b.0), a.1.saturating_add(b.1))
}

/// [`count`] from a tally of the entries and the scan's gaps.
fn counted((entries, indexed): (usize, usize), scan_gaps: u64) -> (u32, u32) {
    let to_u32 = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
    let scan_gaps = usize::try_from(scan_gaps).unwrap_or(usize::MAX);
    (to_u32(entries.saturating_add(scan_gaps)), to_u32(indexed))
}

/// The files of `published` an open left [`Summary::Pending`].
fn deferred_in(published: &Published<FileSeen, GitObserved, Summary>) -> BTreeSet<RelPath> {
    published
        .index
        .iter()
        .filter(|(_, e)| matches!(e.summary, Some(Summary::Pending)))
        .map(|(path, _)| path.clone())
        .collect()
}

/// A stat value no earlier stat can prove unchanged: what an unknown file is compared with.
const UNKNOWN: FileSeen = FileSeen {
    stat: None,
    racy: true,
};

/// The stat a deferred file the listing did not stat (a tracked file the walk skipped) records:
/// present, racy, so the file is read before anything is claimed of it.
const UNLISTED: FileStat = FileStat {
    size: 0,
    mtime: MTime { secs: 0, nanos: 0 },
    inode: 0,
    ctime: MTime { secs: 0, nanos: 0 },
    links: 1,
};

/// The ports a file's read needs, borrowed: what the concurrent reads of
/// [`ViewService::summarise_all`] share (the open watches, which are `Send` but not `Sync`,
/// stay behind).
struct Reader<'a, T, X, S, C, H> {
    tree: &'a T,
    indexer: &'a X,
    store: &'a S,
    clock: &'a C,
    hasher: &'a H,
    granularity: Duration,
    /// The summaries held in memory, those not written to the store yet among them: read before
    /// the store, so no content is decoded or indexed a second time while anything holds it.
    shared: &'a SharedSummaries,
    /// The names of other languages' files held in memory: they are nowhere else.
    shared_names: &'a SharedSummaries<OtherNames>,
    /// The bytes of source the files in flight may hold.
    budget: &'a ReadBudget,
    /// The store held nothing when the reads began, so a lookup can only miss: a cold open skips
    /// a pool round trip per file. Only this service writes the store, and only in
    /// [`ViewService::write_back`], which no read overlaps.
    store_empty: bool,
}

/// The stat of `root/path`: `None` when nothing is there, `Err` when it could not be read.
async fn stat_of<T: SourceTree>(
    tree: &T,
    root: &FileUri,
    path: &RelPath,
) -> Result<Option<FileStat>, ()> {
    match tree.stat(root, path).await {
        Ok(stat) => Ok(Some(stat)),
        Err(SourceTreeError::NotFound | SourceTreeError::NotAFile) => Ok(None),
        Err(_) => Err(()),
    }
}

impl<T, X, S, C, H> Reader<'_, T, X, S, C, H>
where
    T: SourceTree,
    X: SyntaxIndexers,
    S: SummaryStore,
    C: WallClock,
    H: KeyHasher + Clone + Send + Sync,
{
    /// Reads and summarises `path`, through the store: what the stat saw before the read, the
    /// summary, and whether the indexer made it. `known` is a stat already taken before this
    /// read (a listing's or a rescan's, the clock read before it): the read follows it, so it is
    /// what the entry records; without one the file is stat'ed first.
    async fn summarise(
        &self,
        root: &FileUri,
        path: &RelPath,
        known: Option<FileSeen>,
    ) -> (FileSeen, Summary, bool) {
        let seen = match known {
            Some(seen) => seen,
            None => {
                let at = self.clock.now();
                match stat_of(self.tree, root, path).await {
                    Ok(stat) => FileSeen::new(stat, at, self.granularity),
                    Err(()) => return (UNKNOWN, Summary::Gap, false),
                }
            }
        };
        if is_settings_name(path.file_name()) {
            let (seen, summary) = self.settings(root, path, seen).await;
            return (seen, summary, false);
        }
        let Some(stat) = seen.stat else {
            return (seen, Summary::Absent, false);
        };
        if let Some(reading) = reading(path.file_name()) {
            return self.names(root, path, seen, stat, reading).await;
        }
        // Every other listed path has an indexed language (the listing keeps none else); a path with none,
        // or whose language no indexer is wired for, is a gap, never read as another language.
        let Some((language, inputs)) = indexed_language(path.file_name())
            .and_then(|language| Some((language, self.indexer.key_inputs(language)?)))
        else {
            return (seen, Summary::Gap, false);
        };
        // Held from the read to the end of the parse, which owns the bytes.
        let want = usize::try_from(stat.size)
            .unwrap_or(usize::MAX)
            .min(MAX_SOURCE_BYTES.saturating_add(4));
        let _permit = self.budget.acquire(want).await;
        let read = match self
            .tree
            .read(root, path, MAX_SOURCE_BYTES.saturating_add(4))
            .await
        {
            Ok(read) => read,
            Err(SourceTreeError::NotFound | SourceTreeError::NotAFile) => {
                return (UNKNOWN, Summary::Absent, false);
            }
            Err(_) => return (seen, Summary::Gap, false),
        };
        if read.truncated {
            return (seen, Summary::Gap, false);
        }
        let mut digest = self.hasher.clone();
        digest.update(strip_bom(&read.bytes));
        let key = SyntaxKey::derive(
            &SyntaxInputs {
                file: digest.finish(),
                grammar: inputs.grammar.name,
                grammar_version: inputs.grammar.version,
                summariser_version: inputs.summariser_version,
            },
            self.hasher.clone(),
        );
        if let Some(summary) = self.shared.get(&key) {
            return (seen, Summary::Indexed { key, summary }, false);
        }
        if !self.store_empty
            && let Ok(Some(summary)) = self.store.get(key).await
        {
            return (
                seen,
                Summary::Indexed {
                    key,
                    summary: Arc::new(summary),
                },
                false,
            );
        }
        match self.indexer.index(language, read.bytes).await {
            Ok(indexed) => {
                // The mark travels with the summary into the store (IDX-11): references read it.
                let reported = !indexed.diagnostics.is_empty() || indexed.diagnostics_dropped > 0;
                let marked = indexed.summary;
                let unreported = marked.unreported_error().filter(|_| !reported);
                let broken = marked.syntax_errors() || reported;
                let summary = marked
                    .with_syntax_errors(broken)
                    .with_unreported_error(unreported);
                (
                    seen,
                    Summary::Indexed {
                        key,
                        summary: Arc::new(summary),
                    },
                    true,
                )
            }
            Err(_) => (seen, Summary::Gap, false),
        }
    }

    /// [`Reader::summarise`] of a `lombok.config`: small, so it is read here and kept nowhere else. One that is a
    /// link now is there for Lombok, and not known: absent, it would be taken to say nothing until the next
    /// scan.
    async fn settings(
        &self,
        root: &FileUri,
        path: &RelPath,
        seen: FileSeen,
    ) -> (FileSeen, Summary) {
        let read = match seen.stat {
            Some(_) => self.tree.read(root, path, MAX_CONFIG_BYTES).await,
            None => Err(SourceTreeError::NotFound),
        };
        let (seen, config) = match read {
            Ok(read) if !read.truncated => (seen, LombokConfig::read(&read.bytes)),
            Err(SourceTreeError::NotFound | SourceTreeError::NotAFile) => {
                let there = self.tree.stat_batch(root, vec![path.clone()], Links::Keep);
                if there.await.iter().all(|stat| *stat == Ok(None)) {
                    return (UNKNOWN, Summary::Absent);
                }
                (UNKNOWN, LombokConfig::unknown())
            }
            Ok(_) | Err(_) => (seen, LombokConfig::unknown()),
        };
        (seen, Summary::Settings(Arc::new(config)))
    }

    /// [`Reader::summarise`] of a file of another language (IDX-34), whose stat was `stat`: its
    /// names, from memory when anything holds the same content, else read off the runtime.
    async fn names(
        &self,
        root: &FileUri,
        path: &RelPath,
        seen: FileSeen,
        stat: FileStat,
        reading: Reading,
    ) -> (FileSeen, Summary, bool) {
        let hidden = |key| Summary::Other {
            key,
            names: Arc::new(OtherNames::hidden(reading)),
        };
        let limit = MAX_SOURCE_BYTES.saturating_add(4);
        let want = usize::try_from(stat.size).unwrap_or(usize::MAX).min(limit);
        let _permit = self.budget.acquire(want).await;
        let read = match self.tree.read(root, path, limit).await {
            Ok(read) if !read.truncated => read,
            Err(SourceTreeError::NotFound | SourceTreeError::NotAFile) => {
                return (UNKNOWN, Summary::Absent, false);
            }
            Ok(_) | Err(_) => return (seen, hidden(None), false),
        };
        let mut digest = self.hasher.clone();
        digest.update(strip_bom(&read.bytes));
        let key = names_key(reading, digest.finish(), self.hasher.clone());
        if let Some(names) = self.shared_names.get(&key) {
            let key = Some(key);
            return (seen, Summary::Other { key, names }, false);
        }
        let bytes = read.bytes;
        let job = move || read_names(reading, &bytes);
        // A job that did not end is no content's names: nothing is shared under the key.
        let summary = match self.indexer.read_off_runtime(job).await {
            Some(names) => Summary::Other {
                key: Some(key),
                names: Arc::new(names),
            },
            None => hidden(None),
        };
        (seen, summary, false)
    }
}

impl<T, P, X, S, C, H> ViewService<T, P, X, S, C, H>
where
    T: SourceTree,
    P: RepoProbe,
    X: SyntaxIndexers,
    S: SummaryStore,
    C: WallClock + Clone,
    H: KeyHasher + Clone + Send + Sync,
{
    /// A service with no view open.
    pub fn new(ports: (T, P, X, S), clock: C, hasher: H, config: ServiceConfig) -> Self {
        let (tree, probe, indexer, store) = ports;
        Self {
            tree,
            probe,
            indexer,
            store,
            clock,
            hasher,
            config,
            registry: Registry::new(),
            views: BTreeMap::new(),
            names: BTreeMap::new(),
            cookies: BTreeMap::new(),
            taken: VecDeque::new(),
            unwritten: BTreeMap::new(),
            shared: SharedSummaries::default(),
            shared_names: SharedSummaries::default(),
            closed: Vec::new(),
            looking: None,
            next_request: 1,
            stamp: 0,
        }
    }

    /// The registry, to read views and requests.
    #[must_use]
    pub fn registry(&self) -> &Registry {
        &self.registry
    }

    /// The source tree, the repository probe and the summary store.
    #[must_use]
    pub fn ports(&self) -> (&T, &P, &S) {
        (&self.tree, &self.probe, &self.store)
    }

    /// What the queries read a file's text through ([`crate::queries`]): the source tree, the
    /// text checked against a generation's key with this service's indexer and hasher.
    #[must_use]
    pub fn sources(&self) -> ServiceSources<'_, T, X, H> {
        ServiceSources {
            tree: &self.tree,
            indexer: &self.indexer,
            hasher: &self.hasher,
        }
    }

    /// The filesystem kind the view of `root` was opened on.
    #[must_use]
    pub fn filesystem(&self, root: &FileUri) -> Option<FsKind> {
        self.views.get(root).map(|o| o.kind)
    }

    /// Why the view of `root` was not watched for a time, once per open view: the first watch refused or
    /// lost, though it was set up again since. `None` on a filesystem that cannot be watched.
    ///
    /// Pinned by: `tests/view_service.rs::should_say_once_why_a_view_is_not_watched_when_its_watch_is_refused_or_lost`.
    pub fn take_unwatched(&mut self, root: &FileUri) -> Option<Unwatched> {
        let (why, told) = self.views.get_mut(root)?.unwatched.as_mut()?;
        (!core::mem::replace(told, true)).then_some(*why)
    }

    /// How many ignore files of the view of `root` had rules the last scan did not know.
    #[must_use]
    pub fn unknown_ignores(&self, root: &FileUri) -> u64 {
        self.views.get(root).map_or(0, |o| o.unknown_ignores)
    }

    fn tick(&mut self) -> Stamp {
        self.stamp = self.stamp.saturating_add(1);
        Stamp(self.stamp)
    }

    fn seen(&self, stat: Option<FileStat>, at: MTime) -> FileSeen {
        FileSeen::new(stat, at, self.config.granularity)
    }

    /// The Git stat set of `worktree`, the clock read first.
    async fn git(&mut self, worktree: &Worktree) -> GitSeen<GitObserved> {
        let at = self.clock.now();
        let snapshot = self.probe.snapshot(worktree).await;
        self.observed(worktree, (at, snapshot)).await
    }

    /// What `look`, a snapshot of `worktree` and when it was asked for, says of Git's files.
    async fn observed(
        &mut self,
        worktree: &Worktree,
        (at, snapshot): GitLook,
    ) -> GitSeen<GitObserved> {
        let names = match &snapshot {
            Ok(snapshot) => self.name_rules(worktree, snapshot, at).await,
            Err(_) => None,
        };
        observe_git(snapshot, at, self.config.granularity, names)
    }

    /// How names are compared in `worktree`, asked of Git only when the configuration and the `HEAD`
    /// that `snapshot` saw are not provably what they were when Git last said, or in a new request when
    /// it did not say.
    ///
    /// Pinned by: `tests/view_service.rs::should_compare_names_as_git_does_when_its_setting_changes_under_an_open_view`,
    /// `..._when_a_checkout_changes_what_the_configuration_includes`,
    /// `..._when_the_configuration_changes_within_a_clock_tick`, and
    /// `should_ask_once_in_each_request_when_git_does_not_say_how_it_compares_names`.
    async fn name_rules(
        &mut self,
        worktree: &Worktree,
        snapshot: &GitSnapshot,
        at: MTime,
    ) -> Option<NameRules> {
        let files = snapshot.files.iter();
        let files: Vec<GitStat> = files
            .filter(|f| matches!(f.file, GitFile::Config | GitFile::Head))
            .cloned()
            .collect();
        if let Some(seen) = self.names.get(&worktree.root)
            && (seen.settled || seen.names.is_none())
            && seen.files == files
        {
            return seen.names;
        }
        let names = self.probe.name_rules(worktree).await.ok();
        let settled = files.iter().all(|f| {
            f.stat
                .is_none_or(|s| s.settled_before(at, self.config.granularity))
        });
        self.names.retain(|root, _| self.views.contains_key(root));
        self.names.insert(
            worktree.root.clone(),
            NamesSeen {
                files,
                settled,
                names,
            },
        );
        names
    }

    async fn stat(&self, root: &FileUri, path: &RelPath) -> Result<Option<FileStat>, ()> {
        stat_of(&self.tree, root, path).await
    }

    fn reader<'a>(&'a self, budget: &'a ReadBudget) -> Reader<'a, T, X, S, C, H> {
        Reader {
            budget,
            tree: &self.tree,
            indexer: &self.indexer,
            store: &self.store,
            clock: &self.clock,
            hasher: &self.hasher,
            granularity: self.config.granularity,
            shared: &self.shared,
            shared_names: &self.shared_names,
            store_empty: self.store.stats().entries == 0,
        }
    }

    /// The listing of `worktree` unioned with its tracked files, leaving out what is a view of
    /// its own (a nested worktree or repository, agent worktrees) or a link: the paths the view
    /// admits. `None` when the root could not be listed.
    ///
    /// `at` is the clock, read before the call: what the ignore files' stats are held against. `names`
    /// is how names are compared with ignore patterns. Where Git did not say, no one way hides only
    /// what it hides, so the view has a gap and Git is asked again.
    async fn scan(&self, worktree: &Worktree, at: MTime, names: Option<NameRules>) -> Option<Scan> {
        let rules = names.unwrap_or(NameRules::BYTES);
        let listing = self
            .tree
            .list_matching(&worktree.root, ListMode::PathsAndStat, rules)
            .await
            .ok()?;
        let mut gaps = listing
            .unlisted_count
            .saturating_add(u64::from(names.is_none()));
        // The listing took no rule from these, as Git from 2.32 does not. An older Git does, and a
        // file one re-includes is then missing here (one it hides is merely listed too).
        let linked = u64::try_from(listing.linked_ignores.len()).unwrap_or(u64::MAX);
        if linked > 0 && self.probe.follows_linked_ignores(worktree).await != Ok(false) {
            gaps = gaps.saturating_add(linked);
        }
        let mut nested: Vec<RelPath> = listing
            .skipped
            .iter()
            .filter(|s| s.why != Exclusion::BuildOutput)
            .map(|s| s.path.clone())
            .collect();
        let kept = u64::try_from(listing.other.len()).unwrap_or(u64::MAX);
        let mut unkept = listing.other_count.saturating_sub(kept);
        let mut unheard = Unheard::default();
        for skipped in &listing.skipped {
            // Build output is left out by a build file, an agent's by its name, a link by its own
            // kind: a watched directory hears each of those change.
            if matches!(
                skipped.why,
                Exclusion::NestedWorktree | Exclusion::NestedRepository
            ) {
                unheard.markers.extend(marker(skipped.path.as_str()));
            }
        }
        let ignores = listing.indirect_ignores;
        let stats_of = self
            .stat_batches(&worktree.root, &ignores, Links::Keep)
            .await;
        for (path, stat) in ignores.into_iter().zip(stats_of) {
            unheard
                .ignores
                .push((path, stat.map(|stat| self.seen(stat, at))));
        }
        let mut settings_hidden = listing.skipped.iter().any(|skipped| {
            skipped.why == Exclusion::Symlink && is_settings_name(skipped.path.file_name())
        });
        let links = listing.skipped.iter().filter(|skipped| {
            skipped.why == Exclusion::Symlink && SETTINGS_FILES.contains(&skipped.path.file_name())
        });
        let linked_builds = links.filter_map(|link| link.path.parent()).collect();
        let mut stats = BTreeMap::new();
        let mut paths = BTreeSet::new();
        for file in listing.files.iter().chain(&listing.other) {
            if let Some(stat) = file.stat {
                stats.insert(file.path.clone(), stat);
            }
            paths.insert(file.path.clone());
        }
        match self.probe.tracked_indexed(worktree).await {
            Ok(tracked) => {
                gaps = gaps.saturating_add(tracked.unrepresentable);
                let mut left_out: Vec<RelPath> = tracked
                    .files
                    .into_iter()
                    .chain(tracked.other)
                    .filter(|p| !paths.contains(p) && !nested.iter().any(|o| under(p, o)))
                    .collect();
                if rules != NameRules::BYTES {
                    self.drop_other_spellings(&worktree.root, rules, &stats, &mut left_out)
                        .await;
                }
                // The walk never entered an ignored directory, so it could not say that one below
                // is a nested root (nor that one is a link, which every read refuses by itself).
                let above = markers_above(&left_out);
                let found = self.stat_batches(&worktree.root, &above, Links::Keep).await;
                for (marker, stat) in above.into_iter().zip(found) {
                    match (
                        stat,
                        marker.as_str().strip_suffix("/.git").map(RelPath::new),
                    ) {
                        (Ok(None), _) => unheard.unmarked.push(marker),
                        (_, Some(Ok(dir))) => {
                            unheard.markers.push(marker);
                            nested.push(dir);
                        }
                        (_, _) => gaps = gaps.saturating_add(1),
                    }
                }
                left_out.retain(|p| !nested.iter().any(|o| under(p, o)));
                // Lombok reads a `lombok.config` there too, tracked or not.
                let configs = self
                    .unlisted_settings(&worktree.root, &left_out, &listing.dirs)
                    .await;
                gaps = gaps.saturating_add(configs.gaps);
                settings_hidden |= !configs.links.is_empty();
                left_out.retain(|path| !configs.links.contains(path));
                unheard.markers.extend(configs.links);
                unheard.unmarked.extend(configs.absent);
                left_out.extend(configs.files);
                left_out.sort_unstable();
                left_out.dedup();
                paths.extend(left_out.iter().cloned());
                unheard.files = left_out;
                unkept = unkept.saturating_add(tracked.other_unrepresentable);
            }
            Err(_) => gaps = gaps.saturating_add(1),
        }
        unheard.mounted = listing
            .mounted
            .into_iter()
            .filter(|path| paths.contains(path))
            .collect();
        Some(Scan {
            paths,
            stats,
            gaps,
            lasting_gaps: listing.unsure_count,
            unknown_ignores: listing.unknown_ignores,
            // A link is left out of the tracked files above and stays out of here: one replaced by
            // a real file or directory is the view's, and its hint has to be heard.
            nested: nested
                .into_iter()
                .filter(|path| {
                    listing
                        .skipped
                        .binary_search(&Skipped {
                            path: path.clone(),
                            why: Exclusion::Symlink,
                        })
                        .is_err()
                })
                .collect(),
            unlisted_others: u32::try_from(unkept).unwrap_or(u32::MAX),
            settings_above: self.settings_above(&worktree.root).await,
            settings_hidden,
            linked_builds,
            unheard,
            dirs: listing.dirs,
        })
    }

    /// What the `lombok.config`s above `root` hold.
    async fn settings_above(&self, root: &FileUri) -> Above {
        self.tree
            .read_above(root, CONFIG_FILE, MAX_CONFIG_BYTES)
            .await
    }

    /// Looks for a `lombok.config` in each directory above one of `left_out`, the files that the listing has not, but
    /// for the directories it did read.
    ///
    /// Pinned by: `tests/view_service.rs::should_read_a_config_when_it_is_beside_a_tracked_file_in_an_ignored_directory`.
    async fn unlisted_settings(
        &self,
        root: &FileUri,
        left_out: &[RelPath],
        listed: &[RelPath],
    ) -> UnlistedSettings {
        let listed: BTreeSet<&str> = listed.iter().map(RelPath::as_str).collect();
        let paths: Vec<RelPath> = dirs_above(left_out)
            .into_iter()
            .filter(|dir| !listed.contains(dir))
            .filter_map(|dir| RelPath::new(&format!("{dir}/{CONFIG_FILE}")).ok())
            .collect();
        let mut found = UnlistedSettings::default();
        let there = self.stat_batches(root, &paths, Links::Keep).await;
        let plain = self.stat_batches(root, &paths, Links::Refuse).await;
        for ((path, there), plain) in paths.into_iter().zip(there).zip(plain) {
            match (there, plain) {
                (Ok(None), Ok(_)) => found.absent.push(path),
                (Ok(Some(_)), Ok(Some(_))) => found.files.push(path),
                (Ok(Some(_)), Ok(None)) => found.links.push(path),
                _ => found.gaps = found.gaps.saturating_add(1),
            }
        }
        found
    }

    /// Drops from `left_out`, tracked paths the listing has not, each that is a listed file under
    /// another spelling: where the filesystem ignores case, `Foo.java` renamed to `foo.java` keeps its
    /// old name in the index, and where it finds a name in either Unicode form, Git's index has the composed
    /// one of a file made with the other (IDX-46). Every declaration in it would be found twice. The same file
    /// is one with the same inode and no second name.
    ///
    /// Pinned by: `tests/view_service.rs::should_hold_a_file_once_when_the_index_spells_it_in_another_case`,
    /// `..._when_the_index_has_its_name_composed`
    /// and `..._hold_both_files_when_two_that_differ_in_case_alone_are_tracked`.
    async fn drop_other_spellings(
        &self,
        root: &FileUri,
        rules: NameRules,
        listed: &BTreeMap<RelPath, FileStat>,
        left_out: &mut Vec<RelPath>,
    ) {
        if left_out.is_empty() {
            return;
        }
        let listed: BTreeMap<Cow<'_, str>, &FileStat> = listed
            .iter()
            .map(|(path, stat)| (rules.key(path.as_str()), stat))
            .collect();
        let (alike, mut kept): (Vec<_>, Vec<_>) = core::mem::take(left_out)
            .into_iter()
            .partition(|path| listed.contains_key(&rules.key(path.as_str())));
        let found = self.stat_batches(root, &alike, Links::Refuse).await;
        for (path, stat) in alike.into_iter().zip(found) {
            let same = match (stat, listed.get(&rules.key(path.as_str()))) {
                (Ok(Some(stat)), Some(of)) => stat.links == 1 && stat.inode == of.inode,
                _ => false,
            };
            if !same {
                kept.push(path);
            }
        }
        kept.sort_unstable();
        *left_out = kept;
    }

    /// Summarises `files` (each with a stat taken before, when there is one),
    /// [`ServiceConfig::parallelism`] at a time: each stat, read, store lookup and parse runs on
    /// the ports' blocking pool, so a cold open uses every core the pool has. Meanwhile the source
    /// tree is asked to start reading `ahead` ([`SourceTree::prefetch`], a hint: nothing here
    /// waits on it but the call's end), so a read finds its file on its way from the disk rather
    /// than holding a pool thread for the whole wait (IDX-19). The summaries the indexer made
    /// wait in [`ViewService::write_back`]'s queue.
    async fn summarise_all(
        &mut self,
        root: &FileUri,
        files: Vec<(RelPath, Option<FileSeen>)>,
        ahead: &[RelPath],
    ) -> Vec<Summarised> {
        let budget = ReadBudget::new(self.config.read_budget);
        let mut done = {
            let reader = &self.reader(&budget);
            let summarised = bounded(self.config.parallelism, files, |(path, known)| async move {
                let (seen, summary, fresh) = reader.summarise(root, &path, known).await;
                Summarised {
                    path,
                    seen,
                    summary,
                    fresh,
                }
            });
            if ahead.is_empty() {
                summarised.await
            } else {
                let limit = MAX_SOURCE_BYTES.saturating_add(4);
                both(self.tree.prefetch(root, ahead, limit), summarised)
                    .await
                    .1
            }
        };
        for file in &mut done {
            let (key, summary) = match &mut file.summary {
                Summary::Indexed { key, summary } => (key, summary),
                Summary::Other {
                    key: Some(key),
                    names,
                } => {
                    *names = self.shared_names.share(*key, Arc::clone(names));
                    continue;
                }
                _ => continue,
            };
            // Two files of one content in this batch were each read on their own: keep one.
            *summary = self.shared.share(*key, Arc::clone(summary));
            if file.fresh && self.unwritten.len() < self.config.unwritten_cap {
                self.unwritten.insert(*key, Arc::clone(summary));
            }
        }
        done
    }

    /// Whether something else is where one of `read`, now absent, was a file: a directory of its
    /// name, whose sources no file event names, so a rescan has to list them (IDX-49). Asked after
    /// the read, so what comes later has a hint of its own. Only of a part: any other build is a
    /// rescan, whose listing finds the directory, and Git may go on tracking the file it replaced. A
    /// `lombok.config` that is a link now counts too: where one may be is the scan's to say.
    ///
    /// Pinned by: `tests/view_service.rs::should_read_the_files_below_when_a_directory_takes_a_file_s_name`
    /// and `..._should_not_know_the_settings_when_a_link_takes_a_config_s_place`.
    async fn replaced(&self, root: &FileUri, read: &[Summarised]) -> bool {
        let linked = |file: &Summarised| {
            matches!(file.summary, Summary::Settings(_)) && file.seen.stat.is_none()
        };
        if read.iter().any(linked) {
            return true;
        }
        let absent: Vec<RelPath> = read
            .iter()
            .filter(|file| file.summary == Summary::Absent)
            .map(|file| file.path.clone())
            .collect();
        if absent.is_empty() {
            return false;
        }
        let found = self.stat_batches(root, &absent, Links::Refuse).await;
        found.iter().any(|stat| matches!(stat, Ok(Some(_))))
    }

    /// The stat of every one of `paths`, [`ServiceConfig::parallelism`] at a time, the clock
    /// read first (`at`): what a rescan compares with the published entries.
    async fn stat_all(
        &self,
        root: &FileUri,
        paths: Vec<RelPath>,
        at: MTime,
    ) -> BTreeMap<RelPath, FileSeen> {
        let tree = &self.tree;
        let granularity = self.config.granularity;
        bounded(self.config.parallelism, paths, |path| async move {
            let seen = match stat_of(tree, root, &path).await {
                Ok(stat) => FileSeen::new(stat, at, granularity),
                Err(()) => UNKNOWN,
            };
            (path, seen)
        })
        .await
        .into_iter()
        .collect()
    }

    /// The stat of each of `paths`, in order: [`STAT_BATCH`] a job, [`STATTERS`] jobs at once.
    async fn stat_batches(
        &self,
        root: &FileUri,
        paths: &[RelPath],
        links: Links,
    ) -> Vec<Result<Option<FileStat>, SourceTreeError>> {
        let tree = &self.tree;
        let batches = paths.chunks(STAT_BATCH).enumerate();
        let mut done = bounded(STATTERS, batches, |(n, batch)| async move {
            (n, tree.stat_batch(root, batch.to_vec(), links).await)
        })
        .await;
        done.sort_unstable_by_key(|(n, _)| *n);
        done.into_iter().flat_map(|(_, stats)| stats).collect()
    }

    /// Recounts the published generation of `root` ([`count`]) and its deferred files, walking
    /// the view: after an open or a whole build.
    fn recount(&mut self, root: &FileUri) {
        let Some(view) = self.registry.view(root) else {
            return;
        };
        let published = &view.published;
        if let Some(opened) = self.views.get_mut(root) {
            opened.tally = published
                .index
                .values()
                .fold((0, 0), |sum, e| add(sum, tally(e)));
            let (files, indexed) = counted(opened.tally, opened.scan_gaps);
            opened.counts = (published.generation, files, indexed);
            opened.deferred = deferred_in(published);
            // Another listing: the files are looked at again, and those found stay the first to be read.
            for search in &mut opened.searches {
                search.relisted = true;
            }
            opened.unheard.linked = published
                .index
                .iter()
                .filter(|(_, e)| linked(e))
                .map(|(path, _)| path.clone())
                .collect();
        }
    }

    /// Recounts after a part read `paths` over `before` (the generation it replaced): only those
    /// paths' entries change, so the count and the deferred files are adjusted by them.
    fn recount_part(
        &mut self,
        root: &FileUri,
        before: &Published<FileSeen, GitObserved, Summary>,
        paths: &BTreeSet<RelPath>,
    ) {
        let Some(view) = self.registry.view(root) else {
            return;
        };
        let published = &view.published;
        if let Some(opened) = self.views.get_mut(root) {
            let (mut entries, mut indexed) = opened.tally;
            for path in paths {
                if let Some(old) = before.index.get(path) {
                    let (e, i) = tally(old);
                    entries = entries.saturating_sub(e);
                    indexed = indexed.saturating_sub(i);
                }
                if let Some(new) = published.index.get(path) {
                    (entries, indexed) = add((entries, indexed), tally(new));
                }
                if published.index.get(path).is_some_and(linked) {
                    opened.unheard.linked.insert(path.clone());
                } else {
                    opened.unheard.linked.remove(path);
                }
                if !published
                    .index
                    .get(path)
                    .is_some_and(|e| matches!(e.summary, Some(Summary::Pending)))
                {
                    opened.deferred.remove(path);
                    for search in &mut opened.searches {
                        search.unseen.remove(path);
                        search.before.remove(path);
                        search.found.remove(path);
                    }
                }
            }
            opened.tally = (entries, indexed);
            let (files, indexed) = counted(opened.tally, opened.scan_gaps);
            opened.counts = (published.generation, files, indexed);
        }
    }

    /// Opens the view of `worktree` unless it is open: filesystem, watch, then scan, then publish.
    /// An open view whose watch was lost and could not be re-established is watched again here.
    /// A view opened inside another open view is a nested root of that view from now on, which
    /// rescans: whatever of it the parent indexed before it was a worktree leaves the parent.
    ///
    /// A view of more than [`ServiceConfig::open_whole`] files reads only the directory of
    /// `first` (the request's file) and publishes every other listed file as
    /// [`Summary::Pending`], racy, so the request answers without waiting for the whole view
    /// (partly indexed) and [`ViewService::settle`] reads the rest. Each file read here was
    /// stat'ed by the listing, after the clock: that stat comes before the read, so it is the
    /// entry's.
    async fn open(&mut self, worktree: Worktree, first: &RelPath) -> Result<(), ServiceError> {
        let root = worktree.root.clone();
        if let Some(opened) = self.views.get(&root) {
            if opened.watch.is_none() {
                self.watch_again(&root).await?;
            }
            return Ok(());
        }
        // Before the watch: a directory put here since is then not the one recorded, and the next
        // look closes the view, rather than one recorded that the watch is not on.
        let seen = self.tree.root_seen(&root).await.ok();
        let kind = self.tree.filesystem(&root).await.unwrap_or(FsKind::Other);
        let (watch, unwatched) = if kind.watchable() {
            match self.tree.watch(&root).await {
                Ok(watch) => (Some(watch), None),
                Err(error) => (None, Some((Unwatched::refused(error), false))),
            }
        } else {
            (None, None)
        };
        let now = self.clock.now();
        let age = i64::try_from(self.config.cookie_sweep_age.as_secs()).unwrap_or(i64::MAX);
        let before = MTime {
            secs: now.secs.saturating_sub(age),
            nanos: now.nanos,
        };
        // A stale cookie is a stray file in the user's tree; failing to remove it costs nothing
        // here, so the sweep's error is not the open's.
        let _ = self.tree.sweep_cookies(&root, before).await;
        let git = self.git(&worktree).await;
        let at = self.clock.now();
        let scan = self
            .scan(&worktree, at, git.head.names)
            .await
            .ok_or(ServiceError::Tree(SourceTreeError::RootNotFound))?;
        let whole = scan.paths.len() <= self.config.open_whole;
        let package = first.as_str().rsplit_once('/').map_or("", |(dir, _)| dir);
        let in_package = |path: &RelPath| {
            path.as_str()
                .rsplit_once('/')
                .map_or("", |(dir, _)| dir)
                .eq(package)
        };
        let mut now = Vec::new();
        let mut later = Vec::new();
        for path in scan.paths {
            let stat = scan.stats.get(&path).copied();
            // The settings change what is said of any file.
            if whole || in_package(&path) || is_settings_name(path.file_name()) {
                now.push((path, stat.map(|s| self.seen(Some(s), at))));
            } else {
                // Listed, not read: racy, so no stat proves it fresh and a stat-less listing
                // entry (a tracked file the walk skipped) still counts as present.
                let seen = FileSeen {
                    stat: Some(stat.unwrap_or(UNLISTED)),
                    racy: true,
                };
                later.push((path, seen, Summary::Pending));
            }
        }
        let files: Vec<(RelPath, FileSeen, Summary)> = self
            .summarise_all(&root, now, &[])
            .await
            .into_iter()
            .filter(|f| !matches!(f.summary, Summary::Absent))
            .map(|f| (f.path, f.seen, f.summary))
            .chain(later)
            .collect();
        let watched = watch.is_some();
        let mut unheard = scan.unheard;
        if let Some(watch) = &watch {
            unheard.uncovered = watch.uncovered(&scan.dirs);
        }
        self.registry.open(root.clone(), watched, git, files)?;
        let parents: Vec<(FileUri, RelPath)> = self
            .views
            .keys()
            .filter_map(|parent| root.relative_to(parent).map(|rel| (parent.clone(), rel)))
            .collect();
        for (parent, rel) in parents {
            if let Some(opened) = self.views.get_mut(&parent)
                && !opened.nested.iter().any(|n| under(&rel, n))
            {
                opened.nested.push(rel);
                self.registry.deliver(Event::Git { view: parent })?;
            }
        }
        self.views.insert(
            root.clone(),
            Opened {
                worktree,
                root: seen,
                reread: false,
                kind,
                watch,
                unwatched,
                scan_gaps: scan.gaps,
                lasting_gaps: scan.lasting_gaps,
                unknown_ignores: scan.unknown_ignores,
                unlisted_others: scan.unlisted_others,
                settings_above: Arc::new(scan.settings_above),
                settings_hidden: scan.settings_hidden,
                linked_builds: Arc::new(scan.linked_builds),
                nested: scan.nested,
                counts: (Generation(0), 0, 0),
                tally: (0, 0),
                deferred: BTreeSet::new(),
                searches: Vec::new(),
                delivered: false,
                asked: 0,
                unheard,
                cookie_refused: false,
                looked: Looked::default(),
            },
        );
        self.recount(&root);
        Ok(())
    }

    /// Sets the watch of the open view of `root` up again, when it is still of the directory there
    /// (the model's `watchRestored`): a watch on another directory would make the old view look
    /// current. A filesystem mounted there since is asked its kind first.
    ///
    /// Pinned by: `tests/view_service.rs::should_not_watch_another_directory_for_the_old_view_when_its_root_is_replaced_during_a_request`.
    async fn watch_again(&mut self, root: &FileUri) -> Result<(), ServiceError> {
        let now = self.tree.root_seen(root).await.ok();
        let Some(opened) = self.views.get_mut(root) else {
            return Ok(());
        };
        match (opened.root, now) {
            (Some(was), Some(now)) => match was.fate(&now) {
                RootFate::Same => {}
                RootFate::Remounted => {
                    opened.root = Some(now);
                    opened.reread = true;
                    let kind = self.tree.filesystem(root).await.unwrap_or(FsKind::Other);
                    if let Some(opened) = self.views.get_mut(root) {
                        opened.kind = kind;
                    }
                }
                RootFate::Gone | RootFate::OutOfSight => return Ok(()),
            },
            (Some(_), None) => return Ok(()),
            (None, now) => opened.root = now,
        }
        if self.views.get(root).is_some_and(|o| o.kind.watchable())
            && let Ok(watch) = self.tree.watch(root).await
        {
            self.registry.watch_restored(root)?;
            if let Some(opened) = self.views.get_mut(root) {
                opened.watch = Some(watch);
            }
            self.doubt_the_stats(root);
        }
        Ok(())
    }

    /// Another filesystem shows a worktree at the root of the open view of `root`: its watch, if it
    /// has one, is on the directory beneath and lost (IDX-22's lost watch; the model's `watchLost`). The
    /// next request takes the directory there now for the view's, watches it and reads it whole
    /// ([`ViewService::watch_again`]).
    ///
    /// Pinned by: `tests/view_service.rs::should_take_the_directory_there_now_when_another_filesystem_is_mounted_over_the_root`.
    fn remounted(&mut self, root: &FileUri) -> Result<(), ServiceError> {
        if self.registry.view(root).is_some_and(|v| v.watched) {
            self.registry.watch_lost(root)?;
        }
        if let Some(opened) = self.views.get_mut(root)
            && opened.watch.take().is_some()
        {
            opened.not_watched(Unwatched {
                event: "watch_lost",
                reason: "remounted",
            });
        }
        Ok(())
    }

    /// Has the next rescan of `root` read every file again when nothing can tell its directory from
    /// one made at the path since: the filesystem keeps no birth time and may give the new
    /// directory the old one's inode, and its files the old ones' inodes and, where stamps are whole
    /// seconds, their times too (ext4 and ext2 with 128-byte inodes). Called where the root may have
    /// been made again unheard: its watch set up again, or its events lost. While the watch is live it
    /// hears the root's deletion, which is a lost watch.
    ///
    /// Pinned by: `tests/view_service.rs::should_read_every_file_again_when_a_root_made_again_cannot_be_told_from_the_old_one`.
    fn doubt_the_stats(&mut self, root: &FileUri) {
        if let Some(opened) = self.views.get_mut(root) {
            let born = opened.root.and_then(|seen| seen.dir).and_then(|d| d.born);
            opened.reread |= born.is_none();
        }
    }

    /// Closes the view of `root` with everything it owns: its watch and what it queued, the hints
    /// taken from it, its deferred files, its stat set and its generations. No cookie is waited for in
    /// it: the request that wrote one would be using the view.
    /// Its summaries are freed unless another view, or a store write still waiting, holds them.
    /// Whether it did: not while a request or a `sync` uses it ([`ViewRegistry::close`]).
    ///
    /// The view above it, if one is open, needs no word of it: that view stats each nested root's
    /// `.git` before each pin (`ViewService::untold`), so once it is gone it lists again and the
    /// files left there, if any, are its own (pinned by
    /// `tests/view_service.rs::should_give_the_files_to_the_parent_when_an_open_nested_root_loses_its_git_entry`
    /// and `tests/view_service.rs::should_keep_a_deleted_nested_view_s_files_out_of_the_parent_when_it_is_closed`).
    fn close(&mut self, root: &FileUri) -> Result<bool, ServiceError> {
        match self.registry.close(root) {
            Ok(()) => {}
            Err(ViewError::InUse) => return Ok(false),
            Err(error) => return Err(error.into()),
        }
        self.views.remove(root);
        self.names.remove(root);
        self.taken.retain(|(view, _)| view != root);
        self.closed.push(root.clone());
        Ok(true)
    }

    /// What became of the root of the open view of `root`, `now` being what is seen there.
    fn fate(&self, root: &FileUri, now: Result<RootSeen, SourceTreeError>) -> RootFate {
        match (self.views.get(root).and_then(|o| o.root), now) {
            (Some(was), Ok(now)) => was.fate(&now),
            _ => RootFate::OutOfSight,
        }
    }

    /// Closes every open view whose directory went, as far as nothing uses it; how many. The
    /// daemon's tick calls it, so a worktree deleted and never asked about again is freed, which
    /// no event of its own watch promises: a directory moved away takes its watch along, and one a
    /// process still stands in raises its deletion only when that process leaves.
    ///
    /// It never waits: one job looks at every root ([`SourceTree::roots_seen`]), a later call takes what
    /// it saw, and no other look starts while it is out. So a filesystem that hangs keeps one thread
    /// of the blocking pool whatever the number of views on it, and a slow one holds up no request.
    /// Until such a look is back no view is closed here, wherever it is: a view is freed at most two
    /// whole looks after its directory went. A request still looks at its own.
    ///
    /// What was seen counts only for the view it was asked for: one opened on another directory
    /// meanwhile is looked at next time.
    ///
    /// Pinned by: `tests/view_service.rs::should_free_a_deleted_view_when_nothing_asks_for_it`,
    /// `tests/view_service.rs::should_have_one_look_out_and_answer_others_when_a_root_hangs` and
    /// `tests/view_service.rs::should_keep_a_view_opened_since_when_a_late_look_saw_nothing_at_its_root`.
    pub fn close_gone(&mut self) -> Result<usize, ServiceError> {
        let late = self.looking.is_some();
        let mut closed = self.take_look()?;
        // What a look sent earlier saw is taken: send the next one now, not a tick later.
        if late && self.looking.is_none() {
            closed = closed.saturating_add(self.take_look()?);
        }
        Ok(closed)
    }

    /// Takes what the look that is out saw, or sends one; how many views it closed.
    fn take_look(&mut self) -> Result<usize, ServiceError> {
        let mut looking = self.looking.take().unwrap_or_else(|| {
            let of: Vec<(FileUri, RootSeen)> = self
                .views
                .iter()
                .filter_map(|(root, opened)| Some((root.clone(), opened.root?)))
                .collect();
            let answer = self
                .tree
                .roots_seen(of.iter().map(|(root, _)| root.clone()).collect());
            Looking { of, answer }
        });
        // Nobody is to be woken: the next call asks again.
        let mut cx = core::task::Context::from_waker(core::task::Waker::noop());
        let Poll::Ready(seen) = looking.answer.as_mut().poll(&mut cx) else {
            self.looking = Some(looking);
            return Ok(0);
        };
        let mut closed = 0_usize;
        for ((root, was), now) in looking.of.into_iter().zip(seen) {
            if self.views.get(&root).and_then(|o| o.root) != Some(was) {
                continue;
            }
            match self.fate(&root, now) {
                RootFate::Gone => {
                    if self.close(&root)? {
                        self.probe.forget(&root);
                        closed = closed.saturating_add(1);
                    }
                }
                RootFate::Remounted => self.remounted(&root)?,
                RootFate::Same | RootFate::OutOfSight => {}
            }
        }
        Ok(closed)
    }

    /// The roots of the views closed since the last call, a root closed and opened again included:
    /// what the caller keeps per view is of the old one.
    pub fn take_closed(&mut self) -> Vec<FileUri> {
        core::mem::take(&mut self.closed)
    }

    /// The worktree of `file` and the file under its root, its view open: the innermost worktree's
    /// ([`RepoProbe::resolve`]). First the open view `file` is under now is looked at, at the same
    /// time: one whose directory went, or whose `.git` now names another repository, is closed
    /// and never answers for what is at its path since; nor for its parent, whose file this is
    /// when only the `.git` went.
    ///
    /// A view that went and that another request still uses cannot be closed yet: the request is
    /// refused ([`ViewError::InUse`]; the model starts none on it). The daemon answers one at a time.
    ///
    /// Pinned by: `tests/view_service.rs::should_open_afresh_when_a_worktree_is_made_again_at_its_path`,
    /// `tests/view_service.rs::should_open_afresh_when_a_root_is_moved_away_and_replaced` and
    /// `tests/view_service.rs::should_refuse_a_request_when_the_old_view_at_its_path_is_still_in_use`.
    async fn enter(&mut self, file: &FileUri) -> Result<(Worktree, RelPath), ServiceError> {
        let mut gone = Vec::new();
        let resolved = match self.registry.bind(file).map(|(view, _)| view.clone()) {
            None => self.probe.resolve(file).await,
            Some(mut view) => {
                let look = self.tree.root_seen(&view);
                let (resolved, mut now) = both(self.probe.resolve(file), look).await;
                loop {
                    match self.fate(&view, now) {
                        RootFate::Gone => {}
                        RootFate::Remounted => {
                            self.remounted(&view)?;
                            break;
                        }
                        RootFate::Same | RootFate::OutOfSight => break,
                    }
                    if !self.close(&view)? {
                        return Err(ViewError::InUse.into());
                    }
                    gone.push(view);
                    let Some((outer, _)) = self.registry.bind(file) else {
                        break;
                    };
                    view = outer.clone();
                    now = self.tree.root_seen(&view).await;
                }
                resolved
            }
        };
        // One made again at its path has just been resolved: what is remembered is the new one's.
        let named = |root: &FileUri| matches!(&resolved, Ok(Some(w)) if w.root == *root);
        for root in gone.iter().filter(|root| !named(root)) {
            self.probe.forget(root);
        }
        let worktree = resolved?.ok_or(ServiceError::NotInWorktree)?;
        let root = worktree.root.clone();
        let path = file.relative_to(&root).ok_or(ServiceError::NotInWorktree)?;
        let other_repository = self
            .views
            .get(&root)
            .is_some_and(|opened| opened.worktree != worktree);
        if other_repository && !self.close(&root)? {
            return Err(ViewError::InUse.into());
        }
        self.open(worktree.clone(), &path).await?;
        Ok((worktree, path))
    }

    /// Takes every waiting hint of every open view and applies it, after any a dropped request
    /// left taken ([`ViewService::apply_taken`]). Hints are taken with [`Hints::next_ready`],
    /// never the blocking `try_next`: the watch's blocking work before a hand-out runs off this
    /// runtime (fnd §4.4 rule 3), and [`ViewService::wait_cookie`] takes with `next`.
    ///
    /// Pinned by: `tests/view_service.rs::should_take_every_hint_without_a_blocking_take_when_a_request_drains_and_waits_for_its_cookie`.
    async fn drain(&mut self) -> Result<(), ServiceError> {
        for (root, opened) in &mut self.views {
            if let Some(watch) = opened.watch.as_mut() {
                while let Some(hint) = watch.next_ready().await {
                    self.taken.push_back((root.clone(), hint));
                }
            }
        }
        self.apply_taken().await
    }

    /// Applies the taken hints in order, each removed once applied (or refused); a hint of a
    /// view no longer open is dropped.
    async fn apply_taken(&mut self) -> Result<(), ServiceError> {
        while let Some((root, hint)) = self.taken.front().cloned() {
            let applied = if self.views.contains_key(&root) {
                self.apply(&root, hint).await
            } else {
                Ok(())
            };
            self.taken.pop_front();
            applied?;
        }
        Ok(())
    }

    /// Whether `path` lies under a nested root of the view of `root`: never the view's file.
    fn nested(&self, root: &FileUri, path: &RelPath) -> bool {
        self.views
            .get(root)
            .is_some_and(|o| o.nested.iter().any(|n| under(path, n)))
    }

    /// One hint of `root`'s watch. A file the view holds, in Java or another language, is a file
    /// event (but for a [`BUILD_FILES`] file, which decides what else the view holds); one under a
    /// nested root is not the view's and is dropped; any other path (a new file, which may be
    /// under a directory no scan has seen, `.gitignore`d or a worktree just created; a directory;
    /// a `.gitignore` or build file) asks for a rescan, whose listing decides what the view holds.
    async fn apply(&mut self, root: &FileUri, hint: Hint) -> Result<(), ServiceError> {
        match hint {
            Hint::Changed(path) => {
                if let Some(stamp) = cookie_stamp(&self.config.owner, &path) {
                    if let Some(id) = self.cookies.get(&(root.clone(), stamp)).copied() {
                        self.registry.deliver(Event::Cookie {
                            id,
                            at: Stamp(stamp),
                        })?;
                    }
                    return Ok(());
                }
                if is_cookie(&path) || self.nested(root, &path) {
                    // Another daemon's cookie, or another view's file: no change of this view.
                    return Ok(());
                }
                let listed = self
                    .registry
                    .view(root)
                    .is_some_and(|v| v.published.index.contains_key(&path));
                self.tell_the_look(root, &path, listed).await?;
                if !BUILD_FILES.contains(&path.file_name()) && listed {
                    // What a look for a name saw in it may be gone. One found stays that, and counts once.
                    if let Some(opened) = self.views.get_mut(root)
                        && opened.deferred.contains(&path)
                    {
                        let searches = opened.searches.iter_mut();
                        for search in searches.filter(|s| !s.found.contains(&path)) {
                            search.before.remove(&path);
                            search.unseen.insert(path.clone());
                        }
                    }
                    self.registry.deliver(Event::File {
                        view: root.clone(),
                        path,
                    })?;
                } else {
                    self.registry.deliver(Event::Git { view: root.clone() })?;
                }
            }
            Hint::Rescan(rescan) => self.rescan_hint(root, rescan).await?,
            Hint::Beside(beside) => {
                let known = self.views.get_mut(root).is_some_and(|opened| {
                    let unread = !beside.more
                        && !opened.looked.running
                        && beside
                            .paths
                            .iter()
                            .all(|path| opened.looked.at.reads_not(path));
                    let files = &mut opened.looked.beside;
                    files.extend(beside.paths);
                    let over = files.len().saturating_sub(Beside::NAMED);
                    files.drain(..over);
                    unread
                });
                if !known {
                    self.registry
                        .deliver(Event::Inputs { view: root.clone() })?;
                }
            }
        }
        Ok(())
    }

    /// Gives the view of `root` another mark for the change at `path`, unless that is known to be of a file that no look
    /// reads. The disk is asked whether it is one: a directory may have come in its place, with a JAR in it. What is gone was a
    /// file where it is `listed`, or was just heard of: an editor's own that is gone again.
    ///
    /// Pinned by: `tests/view_service.rs::should_rest_on_no_look_when_something_it_read_may_have_changed`.
    async fn tell_the_look(
        &mut self,
        root: &FileUri,
        path: &RelPath,
        listed: bool,
    ) -> Result<(), ServiceError> {
        let stands = self
            .registry
            .view(root)
            .is_some_and(|view| view.look.is_some_and(|look| look.mark() == view.mark));
        let unread = path.file_name() != ".gitignore"
            && self
                .views
                .get(root)
                .is_some_and(|opened| !opened.looked.running && opened.looked.at.reads_not(path));
        // Where none stands, another mark takes nothing away.
        let harmless = unread && stands && self.is_a_file(root, path, listed).await;
        if !harmless {
            self.registry
                .deliver(Event::Inputs { view: root.clone() })?;
        }
        Ok(())
    }

    /// Whether `path` is a file, or was one until it went, as a `listed` one was. What was moved away and a file put in its
    /// place, before either was heard, is taken for a file all along.
    async fn is_a_file(&mut self, root: &FileUri, path: &RelPath, listed: bool) -> bool {
        let Some(opened) = self.views.get_mut(root) else {
            return false;
        };
        let was_one = listed || opened.looked.beside.contains(path);
        opened.looked.asked = opened.looked.asked.saturating_add(1);
        if opened.looked.asked > LOOKED_STATS {
            return false;
        }
        let is_one = match self.tree.stat(root, path).await {
            Ok(_) => true,
            Err(SourceTreeError::NotFound) => was_one,
            Err(_) => false,
        };
        if !is_one && let Some(opened) = self.views.get_mut(root) {
            opened.looked.beside.retain(|beside| beside != path);
        }
        is_one
    }

    /// A look at the builds of the open view of `root` starts: the mark to end it with, or `None` where nothing would tell of a
    /// change after it, and no answer can rest on it.
    ///
    /// Until [`Self::look_end`] any change may be of what it reads, for the included builds are not known before.
    pub fn look_start(&mut self, root: &FileUri) -> Option<Mark> {
        let mark = self.registry.look_start(root).ok()?;
        self.views.get_mut(root)?.looked.running = true;
        Some(mark)
    }

    /// The look that started with `mark` has ended; `at` are the builds that it read.
    /// `None` when the view was closed meanwhile.
    pub fn look_end(&mut self, root: &FileUri, mark: Mark, at: Arc<LookedAt>) -> Option<Look> {
        let opened = self.views.get_mut(root)?;
        opened.looked.running = false;
        opened.looked.at = at;
        opened.looked.asked = 0;
        self.registry.look_end(root, mark).ok()
    }

    async fn rescan_hint(&mut self, root: &FileUri, rescan: Rescan) -> Result<(), ServiceError> {
        if rescan.reasons.degrade_the_watch() {
            let watched = self.registry.view(root).is_some_and(|v| v.watched);
            if watched {
                self.registry.watch_lost(root)?;
            }
            if let Some(opened) = self.views.get_mut(root) {
                opened.watch = None;
                opened.not_watched(Unwatched::lost(rescan.reasons));
            }
            self.watch_again(root).await?;
        } else {
            self.registry.overflow();
            if rescan.reasons.contains(RescanReason::WatcherOverflow) {
                self.doubt_the_stats(root);
            }
        }
        let queued: Vec<RequestId> = self
            .cookies
            .iter()
            .filter(|((r, _), _)| r == root)
            .map(|(_, id)| *id)
            .filter(|id| {
                self.registry
                    .request(*id)
                    .is_some_and(|r| r.cookie == Cookie::Queued)
            })
            .collect();
        for id in queued {
            self.registry.cookie_lost(id)?;
        }
        Ok(())
    }

    /// Writes request `id`'s cookie stamped `stamp` into `root` and waits for it until the
    /// deadline: its round trip when it came back.
    async fn cookie(
        &mut self,
        id: RequestId,
        root: &FileUri,
        stamp: Stamp,
    ) -> Result<Option<Duration>, ServiceError> {
        let key = (root.clone(), stamp.0);
        self.cookies.insert(key.clone(), id);
        let written = self.clock.now();
        let result = self.wait_cookie(id, root, stamp).await;
        self.cookies.remove(&key);
        result?;
        let delivered = self
            .registry
            .request(id)
            .is_some_and(|r| r.cookie == Cookie::Delivered);
        Ok(delivered.then(|| elapsed(written, self.clock.now())))
    }

    /// Writes the cookie, under the next attempt's name when a file already holds one (never
    /// removing it: it may not be ours), at most [`COOKIE_ATTEMPTS`] names. The error is the last
    /// attempt's.
    async fn write_cookie(&self, root: &FileUri, stamp: Stamp) -> Result<(), SourceTreeError> {
        let mut taken = SourceTreeError::Io(std::io::ErrorKind::InvalidInput);
        for attempt in 0..COOKIE_ATTEMPTS {
            let Some(name) = cookie_name(&self.config.owner, stamp.0, attempt) else {
                break;
            };
            match self.tree.write_cookie(root, &name).await {
                Err(error @ SourceTreeError::Io(std::io::ErrorKind::AlreadyExists)) => {
                    taken = error;
                }
                written => return written,
            }
        }
        Err(taken)
    }

    async fn wait_cookie(
        &mut self,
        id: RequestId,
        root: &FileUri,
        stamp: Stamp,
    ) -> Result<(), ServiceError> {
        let written = self.write_cookie(root, stamp).await;
        if let Some(opened) = self.views.get_mut(root) {
            // `NotFound` is a `.git` or a root away at that moment, not a worktree that takes no cookie:
            // it is back by the next request, or that one closes the view.
            opened.cookie_refused = !matches!(written, Ok(()) | Err(SourceTreeError::NotFound));
        }
        if written.is_err() {
            self.registry.cookie_lost(id)?;
            return Ok(());
        }
        let clock = self.clock.clone();
        let mut deadline = pin!(clock.deadline(self.config.cookie_deadline));
        loop {
            if self
                .registry
                .request(id)
                .is_none_or(|r| r.cookie != Cookie::Queued)
            {
                return Ok(());
            }
            let Some(watch) = self.views.get_mut(root).and_then(|o| o.watch.as_mut()) else {
                self.registry.cookie_lost(id)?;
                return Ok(());
            };
            // `next` before the deadline (`first` polls it first): a waiting hint is still taken
            // after the deadline, and a settle or mount read on the pool is bounded by it.
            let hint = match first(watch.next(), deadline.as_mut()).await {
                Either::Left(Some(hint)) => hint,
                Either::Left(None) => Hint::Rescan(Rescan {
                    reasons: RescanReasons::of(RescanReason::WatchEnded),
                    dropped: 0,
                }),
                Either::Right(()) => {
                    self.registry.cookie_lost(id)?;
                    return Ok(());
                }
            };
            self.taken.push_back((root.clone(), hint));
            self.apply_taken().await?;
        }
    }

    /// Reconciles `root` when a delivered event or a rescan waits: re-stat, re-read what changed,
    /// publish. On a rescan, the view is listed first, after its watch is up, and every path the
    /// listing (unioned with the tracked files) does not admit leaves the view; without one, a
    /// path the view never held (a request's stat of a new file) is left out and a rescan asked
    /// for, whose listing decides.
    ///
    /// The files an open deferred are left to the settle's slices (IDX-09d, IDX-09e): without a
    /// rescan a part takes only the other delivered files and the ones waiting requests need; a
    /// rescan delivers the deferred files (as the settle's first slice does) and leaves them
    /// unread, but for the ones waiting requests need, so it reads what changed elsewhere and
    /// never the rest of the view in one build.
    ///
    /// Pinned by: `tests/view_service.rs::should_leave_the_deferred_files_to_the_settle_when_a_request_finds_a_commit`
    /// and, for a deferred file a waiting request needs (read, never left),
    /// `tests/view_service.rs::should_read_the_requested_pending_file_and_leave_the_rest_when_a_request_finds_a_commit`.
    async fn reconcile(&mut self, root: &FileUri) -> Result<bool, ServiceError> {
        self.reconcile_with(root, false).await
    }

    /// [`ViewService::reconcile`], or with `whole` a rescan that builds everything delivered and changed,
    /// deferred files included (`sync`, whose barrier waits for them all). It is only asked on a rescan:
    /// `sync` begins with one, which leaves no file deferred, so what it then builds without one is all
    /// that is delivered.
    async fn reconcile_with(&mut self, root: &FileUri, whole: bool) -> Result<bool, ServiceError> {
        let Some(view) = self.registry.view(root) else {
            return Err(ServiceError::View(ViewError::UnknownView));
        };
        if !view.rescan && view.dirty.is_empty() {
            return Ok(false);
        }
        let rescan = view.rescan;
        if rescan && !whole {
            // The rescan leaves the deferred files delivered: deliver those the settle has not.
            let missing: Vec<RelPath> = self.views.get(root).map_or_else(Vec::new, |o| {
                o.deferred
                    .iter()
                    .filter(|p| !view.dirty.contains(*p))
                    .cloned()
                    .collect()
            });
            for path in missing {
                self.registry.deliver(Event::File {
                    view: root.clone(),
                    path,
                })?;
            }
            if let Some(opened) = self.views.get_mut(root) {
                opened.delivered = true;
            }
        }
        let Some(view) = self.registry.view(root) else {
            return Err(ServiceError::View(ViewError::UnknownView));
        };
        let needed = self.registry.needed(root);
        if !rescan {
            // Always a part, so that only a rescan builds without looking for a directory in the place
            // of a file it read ([`Self::replaced`]). Without a rescan, the deferred files a settle delivered stay for its slices: a
            // request reads the delivered files that are not deferred, and the ones a waiting
            // request needs (its own), never the rest of the view (IDX-09d).
            let deferred = self.views.get(root).map(|o| &o.deferred);
            // While a settle runs, every deferred file is delivered: when the delivered files
            // are no more than them, none is a request's to take (a walk of the view spared).
            let only_deferred =
                deferred.is_some_and(|d| view.dirty.len() <= d.len() && view.dirty.is_subset(d));
            let mut take: BTreeSet<RelPath> = if only_deferred {
                BTreeSet::new()
            } else {
                view.dirty
                    .iter()
                    .filter(|p| !deferred.is_some_and(|d| d.contains(*p)))
                    .cloned()
                    .collect()
            };
            take.extend(needed);
            return self.reconcile_part(root, take, &[]).await;
        }
        let dirty: Vec<RelPath> = view.dirty.iter().cloned().collect();
        let indexed: Vec<RelPath> = view.published.index.keys().cloned().collect();
        let Some(worktree) = self.views.get(root).map(|o| o.worktree.clone()) else {
            return Err(ServiceError::View(ViewError::UnknownView));
        };
        let git = self.git(&worktree).await;
        let at = self.clock.now();
        let mut stats: BTreeMap<RelPath, FileSeen> = BTreeMap::new();
        let mut listed = None;
        let mut leave = BTreeSet::new();
        let mut wanted = dirty;
        if let Some(scan) = self.scan(&worktree, at, git.head.names).await {
            for (path, stat) in scan.stats {
                stats.insert(path, self.seen(Some(stat), at));
            }
            wanted.extend(scan.paths.iter().cloned());
            listed = Some(scan.paths);
            if let Some(opened) = self.views.get_mut(root) {
                opened.scan_gaps = scan.gaps;
                opened.lasting_gaps = scan.lasting_gaps;
                opened.unknown_ignores = scan.unknown_ignores;
                opened.unlisted_others = scan.unlisted_others;
                opened.settings_above = Arc::new(scan.settings_above);
                opened.settings_hidden = scan.settings_hidden;
                opened.linked_builds = Arc::new(scan.linked_builds);
                opened.nested = scan.nested;
                opened.unheard = scan.unheard;
                if let Some(watch) = &opened.watch {
                    opened.unheard.uncovered = watch.uncovered(&scan.dirs);
                }
            }
        }
        // The deferred files this rescan leaves: delivered, listed (a file the listing does
        // not admit leaves the view now), and needed by no waiting request.
        if !whole && let Some(opened) = self.views.get(root) {
            leave = opened
                .deferred
                .iter()
                .filter(|p| !needed.contains(*p))
                .filter(|p| {
                    listed
                        .as_ref()
                        .is_none_or(|l: &BTreeSet<RelPath>| l.contains(*p))
                })
                .cloned()
                .collect();
        }
        wanted.extend(indexed);
        wanted.retain(|path| !stats.contains_key(path) && !leave.contains(path));
        wanted.sort_unstable();
        wanted.dedup();
        let more = self.stat_all(root, wanted, at).await;
        stats.extend(more);
        let reread = self.views.get(root).is_some_and(|o| o.reread);
        let proven = |path: &RelPath| stats.get(path).copied().filter(|_| !reread);
        let mut todo = self.registry.reconcile_start_leaving(
            root,
            listed.as_ref(),
            &leave,
            |p| proven(p).unwrap_or(UNKNOWN),
            || git,
        )?;
        let (excluded, escalate) = self.inadmissible(root, listed.as_ref(), &todo);
        for path in &excluded {
            self.registry.exclude(root, path)?;
            todo.remove(path);
        }
        let files = todo
            .into_iter()
            .map(|path| {
                let known = stats.get(&path).copied();
                (path, known)
            })
            .collect();
        let read = self.summarise_all(root, files, &[]).await;
        for file in read {
            let stamp = self.tick();
            self.registry
                .summarised(root, &file.path, file.seen, file.summary, stamp)?;
        }
        self.registry.publish(root, &Held)?;
        if reread && let Some(opened) = self.views.get_mut(root) {
            opened.reread = false;
        }
        self.recount(root);
        if escalate {
            self.registry.deliver(Event::Git { view: root.clone() })?;
        }
        Ok(true)
    }

    /// Asks, just before a pin, for what no event told of request `id` ([`Unheard`]): a held file, an
    /// ignore file or a nested root's `.git` whose stat does not prove it unchanged is delivered as
    /// a file event or a rescan, and an admitted directory the watch still does not cover is a lost
    /// watch (watched again, then scanned). The events are this shell's, not a watcher's, as the
    /// settle's are: an extra path read again, never a change missed.
    ///
    /// Why an equal stat is enough: it holds at the pin, `ctime` included, so the file has not
    /// changed since it was read and was what the generation holds when the cookie was written, as
    /// every watched file was.
    ///
    /// Why coverage is asked here and not when the scan ends: a directory made since the watch
    /// looked is covered once its hint is taken, and the cookie's return means every hint of a
    /// change before it was taken. Without the cookie the answer is incomplete anyway and the
    /// question waits for the next request.
    ///
    /// The snapshot of Git's files that the pin is to take is asked for at the same time, and given back: it is as good as
    /// one asked for later, since a change of either after it is after the request.
    ///
    /// Pinned by: `tests/view_service.rs::should_hear_later_changes_when_an_ignored_directory_joins_the_view`,
    /// `tests/view_service.rs::should_answer_from_a_tracked_file_of_the_same_size_and_mtime_when_it_is_edited`,
    /// `tests/view_service.rs::should_list_again_when_an_ignore_file_changes_under_another_name`,
    /// `tests/view_service.rs::should_read_the_settings_again_when_a_config_above_the_root_changes`,
    /// `tests/view_service.rs::should_see_a_link_when_it_comes_where_an_answer_saw_the_config_gone`,
    /// `tests/view_service.rs::should_see_a_link_when_the_config_went_between_a_listing_and_its_read`,
    /// `tests/view_service.rs::should_notice_the_last_of_several_nested_roots_when_its_git_entry_is_removed`
    /// and `tests/view_service.rs::should_never_answer_complete_from_half_a_change_when_one_file_is_heard_and_one_is_not`.
    async fn untold(
        &mut self,
        id: RequestId,
        worktree: &Worktree,
    ) -> Result<(Untold, Option<GitLook>), ServiceError> {
        let root = &worktree.root;
        let told = self
            .registry
            .request(id)
            .is_some_and(|r| r.cookie == Cookie::Delivered);
        let lost = match self.views.get_mut(root) {
            Some(opened) if told => match &opened.watch {
                Some(watch) => {
                    let asked = core::mem::take(&mut opened.unheard.uncovered);
                    !asked.is_empty() && !watch.uncovered(&asked).is_empty()
                }
                None => return Ok((NOTHING_UNTOLD, None)),
            },
            Some(opened) if opened.watch.is_some() => false,
            _ => return Ok((NOTHING_UNTOLD, None)),
        };
        if lost {
            let reasons = RescanReasons::of(RescanReason::WatcherError(WatchErrorKind::Other));
            self.rescan_hint(
                root,
                Rescan {
                    reasons,
                    dropped: 0,
                },
            )
            .await?;
            let lost = Untold {
                changed: true,
                over_limit: None,
            };
            return Ok((lost, None));
        }
        let (Some(opened), Some(view)) = (self.views.get(root), self.registry.view(root)) else {
            return Ok((NOTHING_UNTOLD, None));
        };
        let unheard = &opened.unheard;
        let over_limit = unheard.over_limit();
        let (paths, from) = (unheard.len(), unheard.next);
        // Past the cap, as many as the cap from where the last pin stopped.
        let checks: Vec<Check<'_>> = if over_limit.is_some() {
            let (all, from) = (unheard.checks().chain(unheard.checks()), from);
            all.skip(from).take(UNHEARD_CAP).collect()
        } else {
            unheard.checks().collect()
        };
        let mut files = BTreeSet::new();
        let mut appeared = Vec::new();
        let held_absent = |path: &RelPath| {
            let held = view.published.index.get(path);
            held.is_none_or(|entry| entry.seen.stat.is_none())
        };
        let mut gone_configs = Vec::new();
        // A held file behind a link is gone from the view; a `.git` that is one still marks a root.
        let (held, rest): (Vec<_>, Vec<_>) = checks
            .into_iter()
            .partition(|check| matches!(check, Check::File(_)));
        let asked = |checks: &[Check<'_>]| -> Vec<RelPath> {
            let path = |check: &Check<'_>| match check {
                Check::File(path) | Check::Git { path, .. } | Check::Ignore { path, .. } => {
                    (*path).clone()
                }
            };
            checks.iter().map(path).collect()
        };
        let (asked_rest, asked_held) = (asked(&rest), asked(&held));
        let at = self.clock.now();
        let stats = both(
            self.stat_batches(root, &asked_rest, Links::Keep),
            self.stat_batches(root, &asked_held, Links::Refuse),
        );
        // No watch is above the root.
        let look = self.tree.look_above(root, CONFIG_FILE, MAX_CONFIG_BYTES);
        let look = self.probe.snapshot_and(worktree, look);
        let ((found_rest, found_held), (snapshot, above)) = both(stats, look).await;
        let above = above.unwrap_or(Err(SourceTreeError::Interrupted));
        let mut rescan = above != *opened.settings_above;
        for (checks, found) in [(rest, found_rest), (held, found_held)] {
            for (check, now) in checks.into_iter().zip(found) {
                let now = now.map(|now| self.seen(now, at));
                match check {
                    Check::Ignore { was, .. } => rescan |= !same_rules(was, &now),
                    Check::Git { there, .. } => {
                        rescan |= !now.is_ok_and(|now| now.stat.is_some() == there);
                    }
                    Check::File(path) => {
                        let unchanged = match (view.published.index.get(path), &now) {
                            (Some(entry), Ok(now)) => entry.seen.proves_unchanged(now),
                            // Absent when the view opened, which holds no entry for it.
                            (None, Ok(now)) => now.stat.is_none(),
                            (_, Err(_)) => false,
                        };
                        let is_away = now.is_ok_and(|now| now.stat.is_none());
                        if is_away && held_absent(path) && is_settings_name(path.file_name()) {
                            gone_configs.push(path.clone());
                        }
                        if !unchanged
                            && !view.dirty.contains(path)
                            && !opened.deferred.contains(path)
                        {
                            if held_absent(path) {
                                appeared.push(path.clone());
                            } else {
                                files.insert(path.clone());
                            }
                        }
                    }
                }
            }
        }
        // A `lombok.config` held as absent, gone since a request or between a listing and its read, may be a link
        // now: that counts, and a held file's stat takes it for nothing. Where there is one, a rescan says what it is.
        let links = self.stat_batches(root, &gone_configs, Links::Keep).await;
        rescan |= links.iter().any(|there| !matches!(there, Ok(None)));
        // Something is where the view holds no file. The batch does not say what: a directory in the
        // place of a tracked file stays there, and is no change of each request (IDX-49).
        for path in appeared {
            if !matches!(self.stat(root, &path).await, Ok(None)) {
                files.insert(path);
            }
        }
        if over_limit.is_some()
            && let Some(opened) = self.views.get_mut(root)
        {
            let next = from.saturating_add(UNHEARD_CAP);
            opened.unheard.next = next.checked_rem(paths).unwrap_or(0);
        }
        let changed = rescan || !files.is_empty();
        if rescan {
            // What Git leaves out may be another, and a look asks Git.
            self.registry
                .deliver(Event::Inputs { view: root.clone() })?;
            self.registry.deliver(Event::Git { view: root.clone() })?;
        }
        for path in files {
            // That it is held says that it is a file.
            let listed = self
                .registry
                .view(root)
                .is_some_and(|view| view.published.index.contains_key(&path));
            self.tell_the_look(root, &path, listed).await?;
            self.registry.deliver(Event::File {
                view: root.clone(),
                path,
            })?;
        }
        let untold = Untold {
            changed,
            over_limit,
        };
        Ok((untold, Some((at, snapshot))))
    }

    /// The paths of `root`'s build the view does not admit, and whether a rescan must decide
    /// some of them. With a listing: every path outside it (a nested root's, a `.gitignore`d
    /// one's, one that leaked in before). Without: each path to read that lies under a nested
    /// root, or that the published generation never held (a rescan decides those).
    fn inadmissible(
        &self,
        root: &FileUri,
        listed: Option<&BTreeSet<RelPath>>,
        todo: &BTreeSet<RelPath>,
    ) -> (Vec<RelPath>, bool) {
        let Some(view) = self.registry.view(root) else {
            return (Vec::new(), false);
        };
        if let Some(listed) = listed {
            let outside = view
                .build
                .iter()
                .flat_map(|b| b.index.keys())
                .filter(|p| !listed.contains(*p))
                .cloned()
                .collect();
            return (outside, false);
        }
        let mut escalate = false;
        let mut out = Vec::new();
        for path in todo {
            if self.nested(root, path) {
                out.push(path.clone());
            } else if !view.published.index.contains_key(path) {
                escalate = true;
                out.push(path.clone());
            }
        }
        (out, escalate)
    }

    /// Answers a request on `file`: bind, stat, cookie, reconcile, second cookie, pin. The answer
    /// holds the pinned generation until [`ViewService::finish`].
    ///
    /// Cancellation: a dropped call loses no hint it took (they wait in the service until
    /// applied, pinned by `tests/view_service.rs::should_answer_fresh_or_incomplete_when_a_request_is_dropped_while_it_takes_hints`
    /// and `..._while_it_applies_a_hint`); nothing else about a drop part-way is claimed (a
    /// reconcile or a cookie in flight). The daemon never drops one: its serve loop awaits it in
    /// a `select!` arm's body (`jfl-composition`'s `daemon/run.rs`), and a caller that would
    /// must first show the rest of the call safe to drop (fnd §4.4 rule 2).
    pub async fn request(&mut self, file: &FileUri) -> Result<Answer, ServiceError> {
        self.answer(file, true).await
    }

    /// Answers a request that names no file (workspace symbols, LSP-10) on the view of the
    /// worktree holding `within`: any name below its root, which is not stat'ed and need not
    /// exist. As [`ViewService::request`], but for the file's stat: a change is known by its
    /// event before the cookie, by `HEAD`'s and the index's stat, or by `ViewService::untold`, so
    /// an unchanged view is answered from the generation it has, with no listing and no build.
    /// A view that is unwatched or uncertain (the registry's rule), or whose last scan left gaps that
    /// another may not have, rescans first, as `sync` does. A name of which Git's spelling is not known is no
    /// such gap: a change of it, or of a rule, is known as any other is.
    ///
    /// Pinned by: `tests/view_service.rs::should_publish_nothing_when_an_unchanged_view_is_asked_without_a_file`
    /// and `tests/view_service.rs::should_hold_each_change_when_a_view_is_asked_without_a_file_right_after_it`
    /// and `tests/view_service.rs::should_list_no_more_when_a_name_stays_unsure_and_again_when_a_file_joins`.
    ///
    /// Cancellation: as [`ViewService::request`]'s.
    pub async fn request_on_view(&mut self, within: &FileUri) -> Result<Answer, ServiceError> {
        self.answer(within, false).await
    }

    /// [`ViewService::request`] on `file`, or with `names_file` false
    /// [`ViewService::request_on_view`].
    async fn answer(&mut self, file: &FileUri, names_file: bool) -> Result<Answer, ServiceError> {
        self.names.retain(|_, seen| seen.names.is_some());
        let (worktree, path) = self.enter(file).await?;
        let root = worktree.root.clone();
        if self.registry.bind(file).map(|(r, _)| r) != Some(&root) {
            // A deeper view is open for a worktree `resolve` does not name, and its root could not
            // be looked at.
            return Err(ServiceError::NotInWorktree);
        }
        self.drain().await?;
        let id = RequestId(self.next_request);
        self.next_request = self.next_request.saturating_add(1);
        if let Some(opened) = self.views.get_mut(&root) {
            opened.asked = id.0;
        }
        let started = if names_file {
            let at = self.clock.now();
            let seen = match self.stat(&root, &path).await {
                Ok(stat) => self.seen(stat, at),
                Err(()) => UNKNOWN,
            };
            let git = self.git(&worktree).await;
            let stamp = self.tick();
            (
                stamp,
                self.registry.request_start(id, file, &seen, &git, stamp)?,
            )
        } else {
            // A listing that failed in part may succeed now, and nothing else asks for one; and
            // past the cap only a rescan sees what no event tells of.
            if self
                .views
                .get(&root)
                .is_some_and(|o| o.scan_gaps > o.lasting_gaps || o.unheard.len() > UNHEARD_CAP)
            {
                self.registry.deliver(Event::Git { view: root.clone() })?;
            }
            let git = self.git(&worktree).await;
            let stamp = self.tick();
            (
                stamp,
                self.registry
                    .request_start_on_view(id, &root, &git, stamp)?,
            )
        };
        let (stamp, started) = started;
        let mut round_trips = Vec::new();
        if started.write_cookie {
            round_trips.extend(self.cookie(id, &root, stamp).await?);
        }
        let mut voluntary = false;
        for _ in 0..MAX_ROUNDS {
            self.drain().await?;
            let (pinnable, due, cookies) = self.progress(id, &root)?;
            if !pinnable || (due && !voluntary) {
                voluntary |= pinnable;
                self.reconcile(&root).await?;
                continue;
            }
            if cookies < 2 {
                let stamp = self.tick();
                match self.registry.request_recookie(id, stamp) {
                    Ok(_) => {
                        round_trips.extend(self.cookie(id, &root, stamp).await?);
                        continue;
                    }
                    Err(ViewError::NoRecookie) => {}
                    Err(error) => return Err(error.into()),
                }
            }
            // Whatever it found is delivered, so even with no round left for it the pin below sees
            // it due and is not complete.
            let (untold, look) = self.untold(id, &worktree).await?;
            if untold.changed && !voluntary {
                continue;
            }
            let git = match look {
                Some(look) => self.observed(&worktree, look).await,
                None => self.git(&worktree).await,
            };
            let opened = self.views.get(&root).map(|o| (o.counts, o.scan_gaps));
            let progress = self.views.get(&root).map_or(
                Progress {
                    indexing: false,
                    cookies: false,
                },
                |o| Progress {
                    indexing: !o.deferred.is_empty(),
                    cookies: !o.cookie_refused,
                },
            );
            let unlisted_others = self.views.get(&root).map_or(0, |o| o.unlisted_others);
            let linked_builds = self.views.get(&root).map(|o| Arc::clone(&o.linked_builds));
            let (settings_above, settings_unseen) = self.views.get(&root).map_or_else(
                || (Arc::new(Ok(Vec::new())), true),
                |o| {
                    let unseen = o.settings_hidden
                        || o.unlisted_others > 0
                        // A file whose spelling is not sure is listed: it hides none.
                        || o.scan_gaps > o.lasting_gaps;
                    (Arc::clone(&o.settings_above), unseen)
                },
            );
            let pin = self.registry.request_pin(id, &git)?;
            let mut completeness = pin.completeness.clone();
            let (files, indexed) = match opened {
                Some(((generation, files, indexed), _))
                    if generation == pin.generation.generation =>
                {
                    (files, indexed)
                }
                Some((_, gaps)) => count(&pin.generation, gaps),
                None => count(&pin.generation, 1),
            };
            let over_limit = untold.over_limit.is_some();
            if let Some(reason) = untold.over_limit {
                completeness = completeness.and(reason);
            }
            if indexed < files {
                completeness = completeness.and(IncompleteReason::ModulePartlyIndexed {
                    module: ModuleName::worktree(),
                    indexed,
                    files,
                });
            }
            return Ok(Answer {
                id,
                view: root,
                path,
                generation: Arc::clone(&pin.generation),
                completeness,
                progress,
                complete_view: pin.complete_view.clone(),
                unlisted_others,
                settings_above,
                settings_unseen,
                linked_builds: linked_builds.unwrap_or_default(),
                cookie_round_trips: round_trips,
                // Past the cap a source may have changed that nothing told of.
                look: pin.look.filter(|_| !over_limit),
                source_sets: None,
            });
        }
        Err(ServiceError::NoProgress)
    }

    /// Whether request `id` may pin, whether a reconcile of `root` is due, and how many cookies
    /// it wrote.
    fn progress(&self, id: RequestId, root: &FileUri) -> Result<(bool, bool, u8), ServiceError> {
        let request = self.registry.request(id).ok_or(ViewError::UnknownRequest)?;
        let view = self.registry.view(root).ok_or(ViewError::UnknownView)?;
        let pinnable = view.published.generation >= request.need;
        let due = view.rescan || !view.dirty.is_empty();
        Ok((pinnable, due, request.cookies))
    }

    /// The request answered: its pin is dropped, so its generation is freed once no other
    /// request holds it.
    pub fn finish(&mut self, id: RequestId) -> Result<(), ServiceError> {
        self.registry.finish(id)?;
        self.registry.forget(id)?;
        Ok(())
    }

    /// `sync` on the view of `file`'s worktree: returns once a rescan started after the call has
    /// published (plan §4.3).
    ///
    /// Cancellation: as [`ViewService::request`]'s.
    pub async fn sync(&mut self, file: &FileUri) -> Result<Generation, ServiceError> {
        self.names.retain(|_, seen| seen.names.is_some());
        let root = self.enter(file).await?.0.root;
        self.drain().await?;
        self.registry.sync_start(&root)?;
        for _ in 0..MAX_ROUNDS {
            // Whole: the barrier waits for every file the settle has yet to read, so the rescan
            // reads them rather than leaving them for slices this call would wait for anyway.
            self.reconcile_with(&root, true).await?;
            if self.registry.view(&root).is_some_and(|v| v.sync.scanned) {
                match self.registry.sync_done(&root) {
                    Ok(()) => {
                        let generation = self
                            .registry
                            .view(&root)
                            .map_or(Generation(0), |v| v.published.generation);
                        return Ok(generation);
                    }
                    // A delivered file still waits for a build: the next round takes it.
                    Err(ViewError::SyncState) => {}
                    Err(error) => return Err(error.into()),
                }
            }
            self.drain().await?;
        }
        Err(ServiceError::NoProgress)
    }

    /// Reads and publishes `take`, a part of `root`'s delivered events (the model's
    /// `reconcilePart`: no rescan due, every path a waiting request needs taken): the rest stay
    /// delivered. Nothing to take is no build. A path to read under a nested root leaves the
    /// build; one the published generation never held asks for a rescan, as in
    /// [`ViewService::reconcile`].
    async fn reconcile_part(
        &mut self,
        root: &FileUri,
        mut take: BTreeSet<RelPath>,
        ahead: &[RelPath],
    ) -> Result<bool, ServiceError> {
        if let Some(view) = self.registry.view(root) {
            take.retain(|p| view.dirty.contains(p));
        }
        if take.is_empty() {
            return Ok(false);
        }
        let before = self
            .registry
            .view(root)
            .map(|v| Arc::clone(&v.published))
            .ok_or(ViewError::UnknownView)?;
        let mut todo = self.registry.reconcile_part(root, &take, |_| UNKNOWN)?;
        let (excluded, escalate) = self.inadmissible(root, None, &todo);
        for path in &excluded {
            self.registry.exclude(root, path)?;
            todo.remove(path);
        }
        let files = todo.into_iter().map(|path| (path, None)).collect();
        let read = self.summarise_all(root, files, ahead).await;
        let escalate = escalate || self.replaced(root, &read).await;
        for file in read {
            let stamp = self.tick();
            self.registry
                .summarised(root, &file.path, file.seen, file.summary, stamp)?;
        }
        self.registry.publish(root, &Held)?;
        self.recount_part(root, &before, &take);
        if escalate {
            self.registry.deliver(Event::Git { view: root.clone() })?;
        }
        Ok(true)
    }

    /// How many files of `root`'s view that may write `name` are not indexed yet, those not looked at
    /// included: 0 once every place of the name is in the generation, though the view may still be
    /// partly indexed (LSP-09). Looks through the files the open deferred ([`SourceTree::may_write`])
    /// until `deadline`, one batch at least, and goes on where it stopped when asked again. The settle
    /// reads the files it found first. A file of another JVM language is not looked at but counted: it may
    /// use a declaration by a name of its own (`url` for `getURL`), and its names are quick to read.
    ///
    /// Pinned by: `tests/view_service.rs::should_read_the_files_that_write_the_name_first_when_a_view_is_partly_indexed`
    /// and `tests/view_service.rs::should_look_at_a_file_again_when_it_changes_before_it_is_indexed`.
    ///
    /// Cancellation: a look dropped starts again.
    pub async fn unread_naming<D: crate::queries::Deadline>(
        &mut self,
        root: &FileUri,
        name: &str,
        deadline: &D,
    ) -> usize {
        let Some(opened) = self.views.get_mut(root) else {
            return 0;
        };
        if opened.deferred.is_empty() {
            opened.searches.clear();
            return 0;
        }
        let at = opened.searches.iter().position(|s| s.name == name);
        let mut search = at.map_or_else(
            || Search::new(name, &opened.deferred),
            |at| opened.searches.remove(at).over(&opened.deferred),
        );
        let width = self.config.parallelism.max(1);
        let limit = MAX_SOURCE_BYTES.saturating_add(4);
        loop {
            let mut batches: Vec<Vec<RelPath>> = Vec::new();
            while batches.len() < width {
                let batch = core::iter::from_fn(|| search.pop());
                let batch: Vec<RelPath> = batch.take(SEARCH_BATCH).collect();
                if batch.is_empty() {
                    break;
                }
                batches.push(batch);
            }
            if batches.is_empty() {
                break;
            }
            let tree = &self.tree;
            let looked = bounded(width, batches, |batch| async move {
                let may = tree.may_write(root, batch.clone(), name, limit).await;
                batch.into_iter().zip(may)
            })
            .await;
            let named = looked.into_iter().flatten().filter(|(_, may)| *may);
            search.found.extend(named.map(|(path, _)| path));
            if deadline.passed() {
                break;
            }
        }
        let left = search.left();
        if let Some(opened) = self.views.get_mut(root) {
            opened.keep(search);
        }
        left
    }

    /// How many files of `root`'s view that are called by `name` (`name.java`) are not indexed yet: a type of
    /// that name is most likely declared in one, and no file has to be opened to know them (LSP-21). The settle
    /// reads them before every other. A symbol search waits for them, and then only when it did not find the
    /// name.
    ///
    /// Pinned by: `tests/view_service.rs::should_read_the_file_called_by_the_name_first_when_a_symbol_is_searched`.
    pub fn unread_called(&mut self, root: &FileUri, name: &str) -> usize {
        let Some(opened) = self.views.get_mut(root) else {
            return 0;
        };
        let called = opened.deferred.iter().filter(|p| is_file_of(p, name));
        let called = called.count();
        if called > 0 && opened.searches.iter().all(|s| s.name != name) {
            let search = Search::new(name, &opened.deferred);
            opened.keep(search);
        }
        called
    }

    /// How many files of `answer`'s generation that may write one of `names` cannot be indexed ([`Summary::Gap`]: not
    /// UTF-8, too large, unreadable), those not looked at before `deadline` included: a use in one is in no
    /// list, now or later (LSP-09).
    ///
    /// Pinned by: `tests/view_service.rs::should_count_the_files_that_cannot_be_indexed_when_they_may_write_the_name`.
    ///
    /// Cancellation: reads only.
    pub async fn unindexable_naming<D: crate::queries::Deadline>(
        &self,
        answer: &Answer,
        names: &[String],
        deadline: &D,
    ) -> usize {
        let gaps = answer.generation.index.iter();
        let gaps = gaps.filter(|(_, e)| matches!(e.summary, Some(Summary::Gap)));
        let mut without: Vec<RelPath> = gaps.map(|(path, _)| path.clone()).collect();
        let mut naming = 0_usize;
        for name in names {
            let looked = self.naming(&answer.view, without, name, deadline).await;
            naming = naming.saturating_add(looked.0);
            without = looked.1;
        }
        naming
    }

    /// How many files of `answer`'s generation may declare `name` though a symbol search does not list it: those
    /// that cannot be indexed, or that do not parse and so may have lost a declaration, when they may write the
    /// name; and those of other JVM languages that hold it (LSP-21). Files not looked at before `deadline` are
    /// included. A file that is read for the build's tools alone declares nothing.
    ///
    /// Pinned by: `tests/view_service.rs::should_count_the_files_that_are_not_searched_when_they_may_write_the_name`
    /// and `..::should_count_no_file_of_a_build_tool_when_it_writes_the_name_searched`.
    ///
    /// Cancellation: reads only.
    pub async fn unsearched_naming<D: crate::queries::Deadline>(
        &self,
        answer: &Answer,
        name: &str,
        deadline: &D,
    ) -> usize {
        let mut unseen = Vec::new();
        let mut holding = 0_usize;
        for (path, entry) in &answer.generation.index {
            match &entry.summary {
                Some(Summary::Gap) => unseen.push(path.clone()),
                Some(Summary::Indexed { summary, .. }) if summary.syntax_errors() => {
                    unseen.push(path.clone());
                }
                // It names nothing that a source declares.
                Some(Summary::Other { names, .. }) if names.reading().tells_tools_only() => {}
                // Its names could not be read: its bytes can.
                Some(Summary::Other { names, .. }) if names.is_hidden() => {
                    unseen.push(path.clone());
                }
                Some(Summary::Other { names, .. }) => {
                    // The class of `Ledger.kt`'s functions is `LedgerKt`, which the file does not write.
                    let facade = names.reading() == Reading::Kotlin
                        && name
                            .strip_suffix("Kt")
                            .is_some_and(|file| alike(file, stem(path)));
                    if facade || names.has(name) {
                        holding = holding.saturating_add(1);
                    }
                }
                Some(
                    Summary::Indexed { .. }
                    | Summary::Settings(_)
                    | Summary::Absent
                    | Summary::Pending,
                )
                | None => {}
            }
        }
        let (naming, _) = self.naming(&answer.view, unseen, name, deadline).await;
        holding.saturating_add(naming)
    }

    /// How many of `unseen` may write `name`, those not looked at before `deadline` included, and the rest, which do not.
    async fn naming<D: crate::queries::Deadline>(
        &self,
        root: &FileUri,
        mut unseen: Vec<RelPath>,
        name: &str,
        deadline: &D,
    ) -> (usize, Vec<RelPath>) {
        let limit = MAX_SOURCE_BYTES.saturating_add(4);
        let (mut naming, mut without) = (0_usize, Vec::new());
        while !unseen.is_empty() && !deadline.passed() {
            let batch = unseen.split_off(unseen.len().saturating_sub(SEARCH_BATCH));
            let may = self.tree.may_write(root, batch.clone(), name, limit).await;
            for (path, may) in batch.into_iter().zip(may) {
                if may {
                    naming = naming.saturating_add(1);
                } else {
                    without.push(path);
                }
            }
        }
        (naming.saturating_add(unseen.len()), without)
    }

    /// Every open view as it stands. It asks no disk and no Git, takes no hint and publishes nothing. The files that an open left
    /// to the settle are not read yet, and none of them counts as changed.
    ///
    /// Pinned by: `tests/view_service.rs::should_say_how_a_view_stands_and_look_at_nothing_when_no_question_is_asked`.
    #[must_use]
    pub fn standing(&self) -> Vec<Standing> {
        let views = self.views.iter().filter_map(|(root, opened)| {
            let view = self.registry.view(root)?;
            let published = &view.published;
            let (files, indexed) = match opened.counts {
                (generation, files, indexed) if generation == published.generation => {
                    (files, indexed)
                }
                _ => count(published, opened.scan_gaps),
            };
            let known = || {
                view.dirty
                    .iter()
                    .filter(move |path| !opened.deferred.contains(*path))
            };
            let read = |path: &&RelPath| published.index.get(*path).is_some_and(|e| tally(e).1 > 0);
            let to_u32 = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
            let stale = to_u32(known().filter(read).count());
            let due = usize::from(view.rescan).saturating_add(usize::from(view.build.is_some()));
            let pending = to_u32(known().count().saturating_add(due));
            let module = ModuleName::worktree;
            let broken = Broken::of(published);
            let because = [
                (indexed < files).then(|| IncompleteReason::ModulePartlyIndexed {
                    module: module(),
                    indexed,
                    files,
                }),
                (stale > 0).then(|| IncompleteReason::ModuleStale {
                    module: module(),
                    stale,
                }),
                (pending > 0).then_some(IncompleteReason::PendingChanges { events: pending }),
                (!view.watched).then_some(IncompleteReason::NotWatched),
                (!view.certain).then_some(IncompleteReason::WatcherLostEvents),
                (broken.files > 0).then_some(IncompleteReason::SyntaxErrors {
                    files: broken.files,
                }),
            ];
            Some(Standing {
                root: root.clone(),
                generation: published.generation,
                files,
                indexed,
                stale,
                pending,
                because: because.into_iter().flatten().collect(),
                broken,
            })
        });
        views.collect()
    }

    /// How many files of `root`'s view the open left to the settle and no step has read yet.
    #[must_use]
    pub fn unread(&self, root: &FileUri) -> usize {
        self.views.get(root).map_or(0, |o| o.deferred.len())
    }

    /// One slice of the settle (IDX-09d): reads at most `slice` of the files an open left
    /// [`Summary::Pending`], in the view asked about last of those that have one (IDX-56: who waits
    /// for a view is served before who left it), those that may write a name asked about first
    /// ([`ViewService::unread_naming`]), as one build of file events (the
    /// model's `deliver` for every deferred file, then `reconcilePart`, `summarise` and
    /// `publish`), and publishes it. Whether a deferred file remains in any view. The daemon
    /// calls it once a request that opened a view has its answer, one slice per step between
    /// requests, so its loop is held for one slice at a time; until the last slice publishes,
    /// every answer of the view is incomplete (the deferred files are delivered and unpublished,
    /// and partly indexed). A rescan due runs in the step instead and leaves the deferred files to
    /// the next steps (IDX-09e, [`ViewService::reconcile`]). While a slice is read, its files and
    /// the next slice's are prefetched ([`SourceTree::prefetch`]), which changes no answer.
    ///
    /// Pinned by: `tests/view_service.rs::should_answer_partly_indexed_and_then_complete_when_the_open_defers_the_rest`,
    /// `tests/view_service.rs::should_publish_a_generation_per_slice_and_answer_between_them_when_settled_in_slices`,
    /// `tests/view_service.rs::should_prefetch_the_slice_and_the_next_when_settling`
    /// and `tests/view_service.rs::should_read_a_slice_of_the_view_asked_about_last_when_two_have_deferred_files`.
    ///
    /// Cancellation: as [`ViewService::request`]'s.
    pub async fn settle(&mut self, slice: usize) -> Result<bool, ServiceError> {
        self.drain().await?;
        let next = self
            .views
            .iter()
            .filter(|(_, opened)| !opened.deferred.is_empty())
            .max_by_key(|(_, opened)| opened.asked)
            .map(|(root, _)| root.clone());
        if let Some(root) = next
            && let Some(opened) = self.views.get(&root)
        {
            // The first slice delivers every deferred file; later ones deliver what of their
            // part is not delivered (nothing, unless a build took a file it did not read).
            let undelivered: Vec<RelPath> = if opened.delivered {
                Vec::new()
            } else {
                opened.deferred.iter().cloned().collect()
            };
            // This slice's files and the next one's are prefetched: the disk reads ahead of the
            // parse, and the next slice's first reads find their files on the way (IDX-19).
            let ahead = opened.next(slice.max(1).saturating_mul(2));
            let take: BTreeSet<RelPath> = ahead.iter().take(slice.max(1)).cloned().collect();
            let dirty = self.registry.view(&root).map(|v| &v.dirty);
            let missing: Vec<RelPath> = take
                .iter()
                .filter(|p| !dirty.is_some_and(|d| d.contains(*p)))
                .cloned()
                .collect();
            for path in undelivered.into_iter().chain(missing) {
                self.registry.deliver(Event::File {
                    view: root.clone(),
                    path,
                })?;
            }
            if let Some(opened) = self.views.get_mut(&root) {
                opened.delivered = true;
            }
            let needed = self.registry.needed(&root);
            let part = self
                .registry
                .view(&root)
                .is_some_and(|v| !v.rescan && needed.is_subset(&v.dirty));
            if part {
                let mut take = take;
                take.extend(needed);
                self.reconcile_part(&root, take, &ahead).await?;
            } else {
                self.reconcile(&root).await?;
            }
            return Ok(self.views.values().any(|o| !o.deferred.is_empty()));
        }
        Ok(false)
    }

    /// Writes at most `budget` of the summaries the indexer made to the store, [`WRITERS`] at a
    /// time; how many wait still (at most [`ServiceConfig::unwritten_cap`] wait: past it a new
    /// summary is not kept for the store, and the next open that finds nothing holding its content
    /// re-indexes it). A generation holds its own summaries, so nothing waits for these writes
    /// but the next open of the same content: they run after the publish (a
    /// cold open's writes cost as much as its parse on four threads, and do not scale across
    /// threads: `doc/bench/README.md`). A failed write leaves the store without the summary,
    /// which the next open re-indexes.
    ///
    /// Pinned by: `tests/view_service.rs::should_store_the_summaries_only_when_written_back`.
    pub async fn write_back(&mut self, budget: usize) -> usize {
        let mut batch = Vec::new();
        while batch.len() < budget {
            let Some(entry) = self.unwritten.pop_first() else {
                break;
            };
            batch.push(entry);
        }
        let store = &self.store;
        bounded(WRITERS, batch, |(key, summary)| async move {
            // A failed write leaves the store without it: the next open re-indexes the file.
            let _ = store.put(key, summary).await;
        })
        .await;
        self.unwritten.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repo_probe::StatRecord;

    fn stat(secs: i64) -> StatRecord {
        let at = MTime { secs, nanos: 0 };
        StatRecord {
            dev: 1,
            inode: 2,
            size: 3,
            mtime: at,
            ctime: at,
        }
    }

    fn snapshot(branch: i64) -> Result<GitSnapshot, RepoProbeError> {
        let uri = FileUri::from_path("/r/.git/HEAD").map_err(|_| RepoProbeError::NotFound)?;
        let entry = |file, secs| GitStat {
            file,
            path: uri.clone(),
            stat: Some(stat(secs)),
        };
        Ok(GitSnapshot {
            head: HeadState::Symbolic("refs/heads/main".to_owned()),
            files: vec![
                entry(GitFile::Head, 1),
                entry(GitFile::Ref, branch),
                entry(GitFile::PackedRefs, 1),
                entry(GitFile::Index, 1),
            ],
        })
    }

    /// Polls `future` with a no-op waker until it is ready, at most `polls` times.
    fn run<F: Future>(future: F, polls: usize) -> Option<F::Output> {
        let mut future = pin!(future);
        let mut cx = core::task::Context::from_waker(Waker::noop());
        (0..polls).find_map(|_| match future.as_mut().poll(&mut cx) {
            Poll::Ready(out) => Some(out),
            Poll::Pending => None,
        })
    }

    #[test]
    fn should_keep_at_most_width_jobs_in_flight_and_return_each_output_once_when_jobs_stay_pending()
    {
        // given
        let active = core::sync::atomic::AtomicUsize::new(0);
        let peak = core::sync::atomic::AtomicUsize::new(0);
        let job = |i: usize| {
            let (active, peak) = (&active, &peak);
            let mut started = false;
            core::future::poll_fn(move |cx| {
                if started {
                    active.fetch_sub(1, core::sync::atomic::Ordering::Relaxed);
                    return Poll::Ready(i);
                }
                started = true;
                let now = active.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
                peak.fetch_max(now.saturating_add(1), core::sync::atomic::Ordering::Relaxed);
                cx.waker().wake_by_ref();
                Poll::Pending
            })
        };

        // when
        let mut out = run(bounded(3, 0..10, job), 100).unwrap();

        // then
        out.sort_unstable();
        assert_eq!(out, (0..10).collect::<Vec<_>>());
        assert_eq!(peak.load(core::sync::atomic::Ordering::Relaxed), 3);
    }

    #[test]
    fn should_hold_at_most_the_budget_when_reads_ask_for_more() {
        // given
        let budget = ReadBudget::new(10);
        let first = budget.try_acquire(6, None).unwrap();

        // when
        let refused = budget.try_acquire(6, None).is_none();
        let fits = budget.try_acquire(4, None).unwrap();
        drop(first);
        let after = budget.try_acquire(6, None);
        drop((fits, after));
        let alone = budget.try_acquire(25, None);

        // then
        assert!(refused);
        assert!(
            alone.is_some(),
            "a file larger than the budget is read alone"
        );
        drop(alone);
        assert_eq!(budget.lock().0, 0);
    }

    #[test]
    fn should_wake_a_waiting_read_when_a_permit_is_released() {
        // given
        let budget = ReadBudget::new(10);
        let held = budget.try_acquire(8, None).unwrap();
        let woken = Arc::new(Flag::default());
        let waker = Waker::from(Arc::clone(&woken));
        let mut cx = core::task::Context::from_waker(&waker);
        let mut waiting = pin!(budget.acquire(5));

        // when
        let before = waiting.as_mut().poll(&mut cx).is_pending();
        drop(held);

        // then
        assert!(before);
        assert!(woken.0.load(core::sync::atomic::Ordering::Relaxed));
        assert!(waiting.as_mut().poll(&mut cx).is_ready());
    }

    #[derive(Default)]
    struct Flag(core::sync::atomic::AtomicBool);

    impl std::task::Wake for Flag {
        fn wake(self: Arc<Self>) {
            self.0.store(true, core::sync::atomic::Ordering::Relaxed);
        }
    }

    #[test]
    fn should_cover_the_branch_ref_when_head_is_observed() {
        // given
        let at = MTime {
            secs: 100,
            nanos: 0,
        };
        let granularity = Duration::from_millis(10);
        let names = Some(NameRules::BYTES);
        let before = observe_git(snapshot(2), at, granularity, names);

        // when
        let committed = observe_git(snapshot(3), at, granularity, names);
        let same = observe_git(snapshot(2), at, granularity, names);
        let failed = observe_git(
            Err(RepoProbeError::Io(std::io::ErrorKind::Other)),
            at,
            granularity,
            names,
        );
        let renamed = observe_git(
            snapshot(2),
            at,
            granularity,
            Some(crate::NameCase::Ignored.into()),
        );

        // then
        assert!(!before.head.proves_unchanged(&renamed.head));
        assert!(!before.head.proves_unchanged(&committed.head));
        assert!(before.index.proves_unchanged(&committed.index));
        assert!(before.head.proves_unchanged(&same.head));
        assert!(!failed.head.proves_unchanged(&failed.head));
        let racy = observe_git(snapshot(2), MTime { secs: 2, nanos: 0 }, granularity, names);
        assert!(!racy.head.proves_unchanged(&same.head));
    }
}
