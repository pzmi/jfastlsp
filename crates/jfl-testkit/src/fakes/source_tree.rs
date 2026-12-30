//! An in-memory `SourceTree`: a tree of files, directories and links under one root, with the
//! same exclusion rules as the filesystem adapter (`jfl_application::source_tree::exclusion`).
//!
//! It is not looser than the adapter (ver §5): it can hold what makes a real walk fail or skip
//! (an unreadable directory, a `.java` name that is not UTF-8, links inside and outside the root)
//! and reports each the same way. Its `.gitignore` support is the subset the contract suite uses:
//! one name per line, `name/` for directories only, matched at any depth below the file (as Git
//! matches a pattern without a slash). Its clock is logical: each write moves a file's mtime one
//! second on and gives a new file a new inode.
//!
//! A watch is the adapter's on Linux: it covers the directories the exclusion rules accept when it
//! starts and each accepted one made in a covered directory later, and a write, removal or creation
//! hints it only from a covered directory, unless `hint_excluded` leaves the path out. It stays on the
//! directory it was set on: once that is removed or moved away it says so and then nothing, also
//! of another directory made at the path.
//!
//! Pinned by the `source_tree` contract suite (`contracts::source_tree::tests`).

use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, Weak};

use jfl_application::hints::{HintQueue, HintSink, hint_queue};
use jfl_application::names::composed;
use jfl_application::source_tree::{
    Above, BUILD_FILES, Exclusion, FileStat, FsKind, GitEntry, HintSubject, Links, ListMode,
    ListedFile, Listing, LookAbove, MTime, NameCase, ReadBytes, RescanReason, RootsSeen,
    SETTINGS_FILES, Skipped, SourceTree, SourceTreeError, Unlisted, UnlistedReason, WatchErrorKind,
    exclusion, hint_excluded, hint_outside, hinted_path, is_cookie_name, is_git_metadata,
    is_indexed_file_name, is_other_source_name, is_settings_name,
};
use jfl_application::{DirId, NameForm, NameRules, RootSeen};
use jfl_domain::{FileUri, RelPath};

#[derive(Debug, Clone)]
enum Entry {
    File {
        bytes: Vec<u8>,
        stat: FileStat,
    },
    Dir {
        unreadable: bool,
        /// Told apart from every other directory, whatever its path.
        inode: u64,
    },
    Link {
        to_dir: bool,
    },
    NonUtf8Java,
}

/// One live watch: its root, its queue and the directories it covers (its root included).
#[derive(Debug)]
struct Watching {
    base: String,
    sink: HintSink,
    covered: BTreeSet<String>,
    /// The directory it was set on: it stays on that one, wherever it goes.
    on: Option<u64>,
    /// Gone once the watch is dropped.
    live: Weak<()>,
}

#[derive(Debug)]
struct State {
    /// Keyed by the path under the root; every file's parents are `Dir` entries.
    entries: BTreeMap<String, Entry>,
    next_inode: u64,
    clock: i64,
    /// Each live watch's sink, with the tree path of the root it watches.
    sinks: Vec<Watching>,
    /// What [`SourceTree::filesystem`] answers.
    kind: FsKind,
    /// Whether a cookie's events are lost ([`FakeSourceTree::lose_cookies`]).
    lose_cookies: bool,
    /// Whether a cookie cannot be written ([`FakeSourceTree::refuse_cookies`]).
    refuse_cookies: bool,
    /// Directories on another filesystem than the tree's ([`FakeSourceTree::mount`]).
    mounts: Vec<String>,
    /// Directories no hint is raised in ([`FakeSourceTree::deafen`]).
    deaf: Vec<String>,
    /// Paths a batch's stat is refused ([`FakeSourceTree::deny`]).
    denied: Vec<String>,
    /// The listings taken ([`FakeSourceTree::listings`]).
    listings: usize,
    /// The files read ([`FakeSourceTree::reads`]).
    reads: usize,
    /// What [`SourceTree::root_seen`] answers in place of the tree ([`FakeSourceTree::hide_roots`]).
    roots: Option<Result<RootSeen, SourceTreeError>>,
}

/// The fake tree; clones share it.
#[derive(Debug, Clone)]
pub struct FakeSourceTree {
    root: FileUri,
    hint_capacity: usize,
    state: Arc<Mutex<State>>,
}

fn parent_of(path: &str) -> Option<&str> {
    path.rsplit_once('/').map(|(parent, _)| parent)
}

fn name_of(path: &str) -> &str {
    path.rsplit_once('/').map_or(path, |(_, name)| name)
}

fn join(dir: &str, name: &str) -> String {
    if dir.is_empty() {
        name.to_owned()
    } else {
        format!("{dir}/{name}")
    }
}

fn rel(path: &str) -> Option<RelPath> {
    RelPath::new(path).ok()
}

/// The `.gitignore` patterns in force: each file's lines, and how names are compared with them.
struct Ignores {
    lines: Vec<Vec<String>>,
    names: NameRules,
}

fn ignored(ignores: &Ignores, name: &str, is_dir: bool) -> bool {
    let is_name = |pattern: &str| match ignores.names.case {
        NameCase::Exact => pattern == name,
        NameCase::Ignored => pattern.eq_ignore_ascii_case(name),
    };
    ignores.lines.iter().any(|lines| {
        lines.iter().any(|line| match line.strip_suffix('/') {
            Some(dir_name) => is_dir && is_name(dir_name),
            None => is_name(line),
        })
    })
}

impl FakeSourceTree {
    /// An empty tree rooted at `root`, whose watches queue at most `hint_capacity` paths.
    #[must_use]
    pub fn new(root: FileUri, hint_capacity: usize) -> Self {
        let mut entries = BTreeMap::new();
        entries.insert(
            String::new(),
            Entry::Dir {
                unreadable: false,
                inode: 1,
            },
        );
        Self {
            root,
            hint_capacity,
            state: Arc::new(Mutex::new(State {
                entries,
                next_inode: 1,
                clock: 1_700_000_000,
                sinks: Vec::new(),
                kind: FsKind::Local,
                lose_cookies: false,
                refuse_cookies: false,
                mounts: Vec::new(),
                deaf: Vec::new(),
                denied: Vec::new(),
                listings: 0,
                reads: 0,
                roots: None,
            })),
        }
    }

    /// The root the tree answers for.
    #[must_use]
    pub fn root(&self) -> &FileUri {
        &self.root
    }

    fn lock(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn hint(state: &mut State, key: &str) {
        let unnamed = matches!(state.entries.get(key), Some(Entry::NonUtf8Java));
        let subject = match state.entries.get(key) {
            Some(Entry::File { .. }) => HintSubject::File,
            Some(Entry::Dir { .. }) => HintSubject::Directory,
            _ => HintSubject::Unknown,
        };
        if state
            .deaf
            .iter()
            .any(|dir| key == dir || under(dir, key).is_some())
        {
            return;
        }
        let mut sinks = core::mem::take(&mut state.sinks);
        for watching in &mut sinks {
            if inode_at(state, &watching.base) != watching.on {
                // Its directory went: `IN_DELETE_SELF` or `IN_MOVE_SELF`, once, then nothing.
                if !watching.covered.is_empty() {
                    watching.covered.clear();
                    let went = RescanReason::WatcherError(WatchErrorKind::Other);
                    watching.sink.rescan(went);
                }
                continue;
            }
            if !watching.covered.contains(parent_of(key).unwrap_or("")) {
                continue;
            }
            // What was at or below the path is gone from it; a directory there now is new.
            watching
                .covered
                .retain(|dir| dir != key && under(key, dir).is_none());
            if subject == HintSubject::Directory {
                watching
                    .covered
                    .extend(accepted_dirs(state, &watching.base, key));
            }
            if unnamed {
                watching.sink.rescan(RescanReason::Unnamed);
            } else if let Some(path) = under(&watching.base, key).map(hinted_path)
                && !hint_outside(&path)
            {
                if hint_excluded(&path, subject) {
                    watching.sink.beside(path);
                } else {
                    watching.sink.changed(path);
                }
            }
        }
        state.sinks = sinks;
    }

    fn make_parents(state: &mut State, path: &str) -> Result<(), String> {
        let mut dir = String::new();
        let Some(parent) = parent_of(path) else {
            return Ok(());
        };
        for component in parent.split('/') {
            dir = join(&dir, component);
            match state.entries.get(&dir) {
                Some(Entry::Dir { .. }) => {}
                Some(_) => return Err(format!("{dir} is not a directory")),
                None => {
                    let made = Self::new_dir(state);
                    state.entries.insert(dir.clone(), made);
                    Self::hint(state, &dir);
                }
            }
        }
        Ok(())
    }

    fn new_dir(state: &mut State) -> Entry {
        state.next_inode = state.next_inode.saturating_add(1);
        Entry::Dir {
            unreadable: false,
            inode: state.next_inode,
        }
    }

    fn put(&self, path: &str, entry: Entry) -> Result<(), String> {
        rel(path).ok_or_else(|| format!("{path:?} is not a relative path"))?;
        let mut state = self.lock();
        Self::make_parents(&mut state, path)?;
        state.entries.insert(path.to_owned(), entry);
        Self::hint(&mut state, path);
        Ok(())
    }

    /// Gives the file at `path` a second name, `other`: one inode, two links.
    pub fn hard_link(&self, path: &str, other: &str) -> Result<(), String> {
        self.write(other, b"")?;
        self.set_links(path, 2)?;
        let mut state = self.lock();
        let file = state.entries.get(path).cloned();
        let file = file.ok_or_else(|| format!("{path} is not a file"))?;
        state.entries.insert(String::from(other), file);
        Ok(())
    }

    /// Writes a file, creating its parents; a rewrite keeps the inode and moves the mtime on.
    pub fn write(&self, path: &str, bytes: &[u8]) -> Result<(), String> {
        let stat = {
            let mut state = self.lock();
            state.clock = state.clock.saturating_add(1);
            let inode = match state.entries.get(path) {
                Some(Entry::File { stat, .. }) => stat.inode,
                Some(_) => return Err(format!("{path} is not a file")),
                None => {
                    state.next_inode = state.next_inode.saturating_add(1);
                    state.next_inode
                }
            };
            FileStat {
                size: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
                mtime: MTime {
                    secs: state.clock,
                    nanos: 0,
                },
                inode,
                ctime: MTime {
                    secs: state.clock,
                    nanos: 0,
                },
                links: match state.entries.get(path) {
                    Some(Entry::File { stat, .. }) => stat.links,
                    _ => 1,
                },
            }
        };
        self.put(
            path,
            Entry::File {
                bytes: bytes.to_vec(),
                stat,
            },
        )
    }

    /// Creates a directory and its parents.
    pub fn mkdir(&self, path: &str) -> Result<(), String> {
        if matches!(self.lock().entries.get(path), Some(Entry::Dir { .. })) {
            return Ok(());
        }
        let made = Self::new_dir(&mut self.lock());
        self.put(path, made)
    }

    /// Removes a path and everything below it.
    pub fn remove(&self, path: &str) -> Result<(), String> {
        let mut state = self.lock();
        let below = format!("{path}/");
        let before = state.entries.len();
        state
            .entries
            .retain(|key, _| key != path && !key.starts_with(&below));
        if state.entries.len() == before {
            return Err(format!("{path} does not exist"));
        }
        Self::hint(&mut state, path);
        Ok(())
    }

    /// Renames `from` (and everything below it) to `to`, hinting both names.
    pub fn rename(&self, from: &str, to: &str) -> Result<(), String> {
        rel(to).ok_or_else(|| format!("{to:?} is not a relative path"))?;
        let mut state = self.lock();
        let below = format!("{from}/");
        let moved: Vec<(String, Entry)> = state
            .entries
            .iter()
            .filter(|(key, _)| *key == from || key.starts_with(&below))
            .map(|(key, entry)| (key.clone(), entry.clone()))
            .collect();
        if moved.is_empty() {
            return Err(format!("{from} does not exist"));
        }
        Self::make_parents(&mut state, to)?;
        for (key, entry) in moved {
            state.entries.remove(&key);
            let suffix = key.get(from.len()..).unwrap_or_default();
            state.entries.insert(format!("{to}{suffix}"), entry);
        }
        // A root carried along by a directory above it says nothing.
        for watching in &mut state.sinks {
            if watching.base.starts_with(&below) {
                watching.covered.clear();
            }
        }
        Self::hint(&mut state, from);
        Self::hint(&mut state, to);
        Ok(())
    }

    /// A symbolic link at `path`, to a directory (`to_dir`) or a file, inside or outside the root.
    pub fn link(&self, path: &str, to_dir: bool) -> Result<(), String> {
        self.put(path, Entry::Link { to_dir })
    }

    /// A symbolic link at `path` to `target`, a path under the root. Nothing goes through it, an
    /// ignore rule neither, and no entry lies below it.
    pub fn link_to(&self, path: &str, target: &str) -> Result<(), String> {
        let to_dir = matches!(self.lock().entries.get(target), Some(Entry::Dir { .. }));
        self.link(path, to_dir)
    }

    /// Changes the file `path` and raises no hint, as a write through another of its names does,
    /// or one where a watch is not.
    pub fn write_unheard(&self, path: &str, bytes: &[u8]) -> Result<(), String> {
        let mut state = self.lock();
        state.clock = state.clock.saturating_add(1);
        let now = MTime {
            secs: state.clock,
            nanos: 0,
        };
        match state.entries.get_mut(path) {
            Some(Entry::File { bytes: held, stat }) => {
                *held = bytes.to_vec();
                stat.size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
                stat.mtime = now;
                stat.ctime = now;
                Ok(())
            }
            _ => Err(format!("{path} is not a file")),
        }
    }

    /// Gives the file `path` `links` names in all, as `ln` elsewhere does: no hint.
    pub fn set_links(&self, path: &str, links: u64) -> Result<(), String> {
        let mut state = self.lock();
        state.clock = state.clock.saturating_add(1);
        let now = MTime {
            secs: state.clock,
            nanos: 0,
        };
        match state.entries.get_mut(path) {
            Some(Entry::File { stat, .. }) => {
                stat.links = links;
                stat.ctime = now;
                Ok(())
            }
            _ => Err(format!("{path} is not a file")),
        }
    }

    /// A `.java` file in `dir` whose name is not UTF-8.
    pub fn non_utf8_java(&self, dir: &str) -> Result<(), String> {
        self.put(&join(dir, "\u{fffd}-not-utf-8.java"), Entry::NonUtf8Java)
    }

    /// Answers `kind` to [`SourceTree::filesystem`] from now on (a new tree is
    /// [`FsKind::Local`]).
    pub fn set_filesystem(&self, kind: FsKind) {
        self.lock().kind = kind;
    }

    /// Writes cookies without their events reaching any watch, as an event lost before the
    /// kernel queued it would: a waiter's deadline passes.
    pub fn lose_cookies(&self, lose: bool) {
        self.lock().lose_cookies = lose;
    }

    /// Refuses to write cookies, as a read-only worktree does.
    pub fn refuse_cookies(&self, refuse: bool) {
        self.lock().refuse_cookies = refuse;
    }

    /// Makes `dir` a mount point of another filesystem: a listing does not walk it and reports
    /// it as a gap ([`UnlistedReason::OtherFilesystem`]), as the adapter's walk does.
    pub fn mount(&self, dir: &str) -> Result<(), String> {
        self.mkdir(dir)?;
        self.lock().mounts.push(dir.to_owned());
        Ok(())
    }

    /// The tree's clock, in seconds: when it was last changed.
    #[must_use]
    pub fn now(&self) -> i64 {
        self.lock().clock
    }

    /// How many listings were taken.
    #[must_use]
    pub fn listings(&self) -> usize {
        self.lock().listings
    }

    /// How many files were read.
    #[must_use]
    pub fn reads(&self) -> usize {
        self.lock().reads
    }

    /// Makes a batch's stat of `path` fail for want of permission, or not.
    pub fn deny(&self, path: &str, denied: bool) {
        let mut state = self.lock();
        state.denied.retain(|p| p != path);
        if denied {
            state.denied.push(path.to_owned());
        }
    }

    /// Answers `seen` to every [`SourceTree::root_seen`] from now on, or with `None` what is there:
    /// a root that cannot be reached, or whose filesystem is not mounted.
    pub fn hide_roots(&self, seen: Option<Result<RootSeen, SourceTreeError>>) {
        self.lock().roots = seen;
    }

    /// Gives the file `path` another text of the same length, its stat untouched and no hint raised:
    /// what a directory made again shows where inodes are given out again and stamps are whole seconds.
    pub fn swap_unseen(&self, path: &str, text: &[u8]) -> Result<(), String> {
        match self.lock().entries.get_mut(path) {
            Some(Entry::File { bytes, .. }) if bytes.len() == text.len() => {
                *bytes = text.to_vec();
                Ok(())
            }
            _ => Err(format!("no file of {} bytes at {path}", text.len())),
        }
    }

    fn above(&self, root: &FileUri, name: &str, limit: usize) -> Above {
        let base = self.key(root).ok_or(SourceTreeError::RootNotFound)?;
        let state = self.lock();
        let mut found = Vec::new();
        let mut at = base.as_str();
        while !at.is_empty() {
            at = parent_of(at).unwrap_or("");
            let key = join(at, name);
            found.extend(state.entries.get(&key).map(|entry| match entry {
                Entry::File { bytes, .. }
                    if bytes.len() <= limit && !state.denied.contains(&key) =>
                {
                    Some(bytes.to_vec())
                }
                _ => None,
            }));
        }
        Ok(found)
    }

    /// What is at `root` now.
    fn root_now(&self, root: &FileUri) -> Result<RootSeen, SourceTreeError> {
        let key = self.key(root).ok_or(SourceTreeError::RootNotFound)?;
        let state = self.lock();
        if let Some(seen) = state.roots {
            return seen;
        }
        let dir = inode_at(&state, &key).map(|inode| DirId {
            dev: 1,
            inode,
            // The fake never gives an inode twice, so it stands for the birth time.
            born: i64::try_from(inode)
                .ok()
                .map(|secs| MTime { secs, nanos: 0 }),
        });
        Ok(RootSeen {
            mount: 1,
            dir,
            marked: dir.is_some() && state.entries.contains_key(&join(&key, ".git")),
        })
    }

    /// How many watches are live.
    #[must_use]
    pub fn live_watches(&self) -> usize {
        let state = self.lock();
        state
            .sinks
            .iter()
            .filter(|w| w.live.strong_count() > 0)
            .count()
    }

    /// How many watches were ever set up on the tree.
    #[must_use]
    pub fn watches(&self) -> usize {
        self.lock().sinks.len()
    }

    /// Raises no hint for a change at or below `dir` from now on, or raises them again: what the fs
    /// adapter's watch does where it holds no watch (a build's output, a nested root).
    pub fn deafen(&self, dir: &str, deaf: bool) {
        let mut state = self.lock();
        state.deaf.retain(|d| d != dir);
        if deaf {
            state.deaf.push(dir.to_owned());
        }
    }

    /// Whether `path` names an entry of the tree.
    #[must_use]
    pub fn exists(&self, path: &str) -> bool {
        self.lock().entries.contains_key(path)
    }

    /// Sets the mtime of the file `path`, as `touch -d` does: its ctime is the moment it does.
    pub fn set_mtime(&self, path: &str, secs: i64) -> Result<(), String> {
        let mut state = self.lock();
        state.clock = state.clock.saturating_add(1);
        let now = state.clock;
        match state.entries.get_mut(path) {
            Some(Entry::File { stat, .. }) => {
                stat.mtime = MTime { secs, nanos: 0 };
                stat.ctime = MTime {
                    secs: now,
                    nanos: 0,
                };
                Ok(())
            }
            _ => Err(format!("{path} is not a file")),
        }
    }

    /// Reports a watcher error to every live watch, as a directory the backend could not watch
    /// does: a rescan whose reason degrades the watch.
    pub fn break_watches(&self) {
        self.lose_watches(WatchErrorKind::Io);
    }

    /// Reports the loss of every live watch as a watcher error of `kind`, as the fs adapter does
    /// for a watched filesystem unmounted or the FSEvents root moved or deleted
    /// (`WatcherError(Other)`): a rescan whose reason degrades the watch.
    pub fn lose_watches(&self, kind: WatchErrorKind) {
        for Watching { sink, .. } in &self.lock().sinks {
            sink.rescan(RescanReason::WatcherError(kind));
        }
    }

    /// Reports to every live watch that the operating system's event queue overflowed: a rescan, the
    /// watch kept.
    pub fn overflow_watches(&self) {
        for Watching { sink, .. } in &self.lock().sinks {
            sink.rescan(RescanReason::WatcherOverflow);
        }
    }

    /// Reports a change at the root itself to every live watch, as FSEvents may for the root's
    /// own creation when its event is still in flight as the stream starts: a path with no
    /// `RelPath`, so an [`RescanReason::Unnamed`] rescan, into which every later path folds until
    /// it is taken.
    pub fn event_on_root(&self) {
        for Watching { sink, .. } in &self.lock().sinks {
            sink.rescan(RescanReason::Unnamed);
        }
    }

    /// Makes `dir` unreadable, as `chmod 000` does for a user other than root.
    pub fn unreadable(&self, dir: &str) -> Result<(), String> {
        let mut state = self.lock();
        match state.entries.get_mut(dir) {
            Some(Entry::Dir { unreadable, .. }) => {
                *unreadable = true;
                Ok(())
            }
            _ => Err(format!("{dir} is not a directory")),
        }
    }

    /// The tree's path for a root or a file under it: `Some("")` for the root itself.
    fn key(&self, uri: &FileUri) -> Option<String> {
        if uri == &self.root {
            return Some(String::new());
        }
        uri.relative_to(&self.root).map(|p| p.as_str().to_owned())
    }

    fn base(&self, root: &FileUri) -> Result<String, SourceTreeError> {
        let key = self.key(root).ok_or(SourceTreeError::RootNotFound)?;
        match self.lock().entries.get(&key) {
            Some(Entry::Dir { .. }) => Ok(key),
            Some(_) => Err(SourceTreeError::RootNotADirectory),
            None => Err(SourceTreeError::RootNotFound),
        }
    }

    fn file(&self, root: &FileUri, path: &RelPath) -> Result<(Vec<u8>, FileStat), SourceTreeError> {
        let base = self.base(root)?;
        let key = join(&base, path.as_str());
        let state = self.lock();
        match state.entries.get(&key) {
            Some(Entry::File { bytes, stat }) => Ok((bytes.clone(), *stat)),
            Some(Entry::Link { .. }) => Err(SourceTreeError::NotFound),
            Some(_) => Err(SourceTreeError::NotAFile),
            None => Err(SourceTreeError::NotFound),
        }
    }

    /// The listing, as the adapter's walk would produce it.
    pub fn list_now(
        &self,
        root: &FileUri,
        mode: ListMode,
        names: NameRules,
    ) -> Result<Listing, SourceTreeError> {
        let base = self.base(root)?;
        let mut state = self.lock();
        state.listings = state.listings.saturating_add(1);
        let mut listing = Listing::default();
        let mut ignores = Ignores {
            lines: Vec::new(),
            names,
        };
        walk(
            &state,
            &base,
            &base,
            &mut ignores,
            mode,
            &mut listing,
            false,
        );
        listing.sort();
        Ok(listing)
    }
}

/// The directory at `key`, if one is there.
fn inode_at(state: &State, key: &str) -> Option<u64> {
    match state.entries.get(key) {
        Some(Entry::Dir { inode, .. }) => Some(*inode),
        _ => None,
    }
}

fn children<'s>(state: &'s State, dir: &str) -> Vec<(&'s str, &'s Entry)> {
    let prefix = if dir.is_empty() {
        String::new()
    } else {
        format!("{dir}/")
    };
    state
        .entries
        .range(prefix.clone()..)
        .take_while(|(key, _)| key.starts_with(&prefix))
        .filter(|(key, _)| {
            key.len() > prefix.len() && key.get(prefix.len()..).is_some_and(|r| !r.contains('/'))
        })
        .map(|(key, entry)| (key.as_str(), entry))
        .collect()
}

/// The exclusion rule for the directory `key` below `base`.
fn excluded(state: &State, base: &str, key: &str) -> Option<Exclusion> {
    let dir = parent_of(key).unwrap_or("");
    exclusion(
        (dir != base).then(|| name_of(dir)),
        name_of(key),
        || match state.entries.get(&join(key, ".git")) {
            Some(Entry::Dir { .. }) => Some(GitEntry::Dir),
            Some(_) => Some(GitEntry::File),
            None => None,
        },
        || {
            BUILD_FILES
                .iter()
                .any(|file| state.entries.contains_key(&join(dir, file)))
        },
    )
}

/// The directories at and below `start` a watch of `base` takes, ignored ones included.
fn accepted_dirs(state: &State, base: &str, start: &str) -> Vec<String> {
    let left_out = start != base
        && (is_git_metadata(name_of(start))
            || under(base, start).is_some_and(|p| hint_excluded(&p, HintSubject::Directory))
            || excluded(state, base, start).is_some());
    if left_out {
        return Vec::new();
    }
    let mut dirs = vec![start.to_owned()];
    for (key, entry) in children(state, start) {
        if matches!(entry, Entry::Dir { .. }) {
            dirs.extend(accepted_dirs(state, base, key));
        }
    }
    dirs
}

fn gitignore_lines(state: &State, dir: &str) -> Option<Vec<String>> {
    match state.entries.get(&join(dir, ".gitignore")) {
        Some(Entry::File { bytes, .. }) => Some(
            String::from_utf8_lossy(bytes)
                .lines()
                .map(str::trim)
                .filter(|line| !line.is_empty() && !line.starts_with('#'))
                .map(str::to_owned)
                .collect(),
        ),
        _ => None,
    }
}

fn under(base: &str, key: &str) -> Option<RelPath> {
    if base.is_empty() {
        return rel(key);
    }
    rel(key.strip_prefix(base)?.strip_prefix('/')?)
}

fn walk(
    state: &State,
    base: &str,
    dir: &str,
    ignores: &mut Ignores,
    mode: ListMode,
    listing: &mut Listing,
    unsure: bool,
) {
    let ignore = join(dir, ".gitignore");
    match state.entries.get(&ignore) {
        Some(Entry::Link { .. }) => listing.linked_ignores.extend(under(base, &ignore)),
        Some(Entry::File { stat, .. }) if stat.links > 1 => {
            listing.indirect_ignores.extend(under(base, &ignore));
        }
        _ => {}
    }
    if dir != base {
        listing.dirs.extend(under(base, dir));
    }
    let pushed = gitignore_lines(state, dir).map(|lines| ignores.lines.push(lines));
    for (key, entry) in children(state, dir) {
        let name = name_of(key);
        if is_git_metadata(name) {
            continue;
        }
        let is_dir = matches!(entry, Entry::Dir { .. });
        // What the rules see: the name composed, where that is asked for and known, here and above.
        let seen = match ignores.names.form {
            NameForm::AsIs => Some(Cow::Borrowed(name)),
            NameForm::Composed if unsure => None,
            NameForm::Composed => composed(name),
        };
        let unsure = seen.is_none();
        // Lombok reads its settings whether Git ignores them or not.
        let settings = !is_dir && is_settings_name(name);
        let is_source = matches!(entry, Entry::File { .. })
            && !settings
            && (is_indexed_file_name(name) || is_other_source_name(name));
        match seen {
            _ if settings => {}
            Some(seen) if ignored(ignores, &seen, is_dir) => continue,
            Some(_) => {}
            None if is_source => {
                listing.record_unlisted(Unlisted {
                    path: under(base, key),
                    why: UnlistedReason::UnsureSpelling,
                });
            }
            None => {}
        }
        match entry {
            Entry::File { stat, .. } => {
                if let Some(path) = under(base, key).filter(|_| is_indexed_file_name(name)) {
                    let stat = (mode == ListMode::PathsAndStat).then_some(*stat);
                    listing.files.push(ListedFile { path, stat });
                } else if is_other_source_name(name) {
                    let stat = (mode == ListMode::PathsAndStat).then_some(*stat);
                    listing.record_other(under(base, key).map(|path| ListedFile { path, stat }));
                }
            }
            Entry::NonUtf8Java => listing.record_unlisted(Unlisted {
                path: under(base, dir),
                why: UnlistedReason::NonUtf8Name,
            }),
            Entry::Link { to_dir, .. } => {
                if let Some(path) = under(base, key).filter(|_| {
                    *to_dir
                        || is_indexed_file_name(name)
                        || is_settings_name(name)
                        || SETTINGS_FILES.contains(&name)
                }) {
                    listing.skipped.push(Skipped {
                        path,
                        why: Exclusion::Symlink,
                    });
                }
            }
            Entry::Dir { unreadable, .. } => {
                let why = excluded(state, base, key);
                if state.mounts.iter().any(|m| m == key) {
                    listing.record_unlisted(Unlisted {
                        path: under(base, key),
                        why: UnlistedReason::OtherFilesystem,
                    });
                    continue;
                }
                match (why, under(base, key)) {
                    (Some(why), Some(path)) => listing.skipped.push(Skipped { path, why }),
                    (Some(_), None) => {}
                    (None, path) if *unreadable => listing.record_unlisted(Unlisted {
                        path,
                        why: UnlistedReason::Unreadable,
                    }),
                    (None, _) => walk(state, base, key, ignores, mode, listing, unsure),
                }
            }
        }
    }
    if pushed.is_some() {
        ignores.lines.pop();
    }
}

/// A watch on the fake.
#[derive(Debug)]
pub struct FakeWatch {
    queue: HintQueue,
    state: Arc<Mutex<State>>,
    base: String,
    /// Its place in [`State::sinks`].
    at: usize,
    /// What [`Watching::live`] watches.
    _live: Arc<()>,
}

impl jfl_application::source_tree::Hints for FakeWatch {
    fn try_next(&mut self) -> Option<jfl_application::Hint> {
        self.queue.try_next()
    }

    fn next_ready(&mut self) -> impl Future<Output = Option<jfl_application::Hint>> + Send {
        self.queue.next_ready()
    }

    fn next(&mut self) -> impl Future<Output = Option<jfl_application::Hint>> + Send {
        self.queue.next()
    }

    fn uncovered(&self, dirs: &[RelPath]) -> Vec<RelPath> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let covered = state.sinks.get(self.at).map(|w| &w.covered);
        dirs.iter()
            .filter(|dir| !covered.is_some_and(|c| c.contains(&join(&self.base, dir.as_str()))))
            .cloned()
            .collect()
    }
}

impl SourceTree for FakeSourceTree {
    type Watch = FakeWatch;

    async fn list(&self, root: &FileUri, mode: ListMode) -> Result<Listing, SourceTreeError> {
        self.list_now(root, mode, NameRules::BYTES)
    }

    async fn list_matching(
        &self,
        root: &FileUri,
        mode: ListMode,
        names: NameRules,
    ) -> Result<Listing, SourceTreeError> {
        self.list_now(root, mode, names)
    }

    async fn read(
        &self,
        root: &FileUri,
        path: &RelPath,
        limit: usize,
    ) -> Result<ReadBytes, SourceTreeError> {
        let (mut bytes, _) = self.file(root, path)?;
        let mut state = self.lock();
        state.reads = state.reads.saturating_add(1);
        drop(state);
        let truncated = bytes.len() > limit;
        bytes.truncate(limit);
        Ok(ReadBytes { bytes, truncated })
    }

    async fn may_write(
        &self,
        root: &FileUri,
        paths: Vec<RelPath>,
        name: &str,
        limit: usize,
    ) -> Vec<bool> {
        let may = |path: &RelPath| {
            let Ok((bytes, _)) = self.file(root, path) else {
                return true;
            };
            let text = String::from_utf8_lossy(&bytes);
            let word = |c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '$';
            bytes.len() > limit || text.contains("\\u") || text.split(word).any(|w| w == name)
        };
        paths.iter().map(may).collect()
    }

    fn look_above(&self, root: &FileUri, name: &'static str, limit: usize) -> LookAbove {
        let (tree, root) = (self.clone(), root.clone());
        Box::new(move || tree.above(&root, name, limit))
    }

    async fn root_seen(&self, root: &FileUri) -> Result<RootSeen, SourceTreeError> {
        self.root_now(root)
    }

    fn roots_seen(&self, roots: Vec<FileUri>) -> RootsSeen {
        let tree = self.clone();
        Box::pin(async move { roots.iter().map(|root| tree.root_now(root)).collect() })
    }

    async fn stat(&self, root: &FileUri, path: &RelPath) -> Result<FileStat, SourceTreeError> {
        self.file(root, path).map(|(_, stat)| stat)
    }

    async fn stat_batch(
        &self,
        root: &FileUri,
        paths: Vec<RelPath>,
        links: Links,
    ) -> Vec<Result<Option<FileStat>, SourceTreeError>> {
        let base = self.key(root).unwrap_or_default();
        let state = self.lock();
        let other = FileStat {
            size: 0,
            mtime: MTime { secs: 0, nanos: 0 },
            inode: 0,
            ctime: MTime { secs: 0, nanos: 0 },
            links: 1,
        };
        paths
            .iter()
            .map(|path| {
                let key = join(&base, path.as_str());
                if state.denied.contains(&key) {
                    return Err(SourceTreeError::PermissionDenied);
                }
                let entry = match links {
                    Links::Keep => state.entries.get(&key),
                    Links::Refuse => state
                        .entries
                        .get(&key)
                        .filter(|entry| !matches!(entry, Entry::Link { .. })),
                };
                Ok(entry.map(|entry| match entry {
                    Entry::File { stat, .. } => *stat,
                    _ => other,
                }))
            })
            .collect()
    }

    async fn watch(&self, root: &FileUri) -> Result<FakeWatch, SourceTreeError> {
        let base = self.base(root)?;
        let (sink, queue) = hint_queue(self.hint_capacity);
        let mut state = self.lock();
        let covered = accepted_dirs(&state, &base, &base).into_iter().collect();
        let on = inode_at(&state, &base);
        let at = state.sinks.len();
        let live = Arc::new(());
        state.sinks.push(Watching {
            base: base.clone(),
            sink,
            covered,
            on,
            live: Arc::downgrade(&live),
        });
        Ok(FakeWatch {
            queue,
            state: Arc::clone(&self.state),
            base,
            at,
            _live: live,
        })
    }

    async fn sweep_cookies(&self, root: &FileUri, before: MTime) -> Result<u64, SourceTreeError> {
        let base = self.base(root)?;
        let mut state = self.lock();
        let stale: Vec<String> = children(&state, &base)
            .into_iter()
            .filter(|(key, entry)| {
                is_cookie_name(name_of(key))
                    && matches!(entry, Entry::File { stat, .. } if stat.mtime < before)
            })
            .map(|(key, _)| key.to_owned())
            .collect();
        for key in &stale {
            state.entries.remove(key);
            Self::hint(&mut state, key);
        }
        Ok(u64::try_from(stale.len()).unwrap_or(u64::MAX))
    }

    async fn filesystem(&self, root: &FileUri) -> Result<FsKind, SourceTreeError> {
        self.base(root)?;
        Ok(self.lock().kind)
    }

    async fn write_cookie(&self, root: &FileUri, name: &RelPath) -> Result<(), SourceTreeError> {
        let key = join(&self.base(root)?, name.as_str());
        if self.lock().entries.contains_key(&key) {
            return Err(SourceTreeError::Io(std::io::ErrorKind::AlreadyExists));
        }
        let marker = join(&self.base(root)?, ".git");
        if !self.lock().entries.contains_key(&marker) {
            return Err(SourceTreeError::NotFound);
        }
        if self.lock().refuse_cookies {
            return Err(SourceTreeError::Io(std::io::ErrorKind::PermissionDenied));
        }
        if self.lock().lose_cookies {
            return Ok(());
        }
        self.write(&key, b"")
            .and_then(|()| self.remove(&key))
            .map_err(|_| SourceTreeError::NotAFile)
    }
}
