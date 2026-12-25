//! A worktree's ignore rules as Git reads them, for the walk (IDX-41).
//!
//! A line is read as Git reads it by [`crate::pattern`] (one that Gits read in two ways, so that it
//! hides only what all of them hide) and matched by `ignore` ([`Gitignore`]); what is here is which
//! files the lines come from and which file's count, in Git's order: the `.gitignore` nearest the path first, then
//! those above it up to the root, then `$GIT_DIR/info/exclude`, and the first that has a match
//! decides. A path below an ignored directory is never asked about, since the walk does not enter
//! one. `ignore`'s own walk is not used for this. It follows a `.gitignore` that is a link, where Git
//! from 2.32 reads no rules from it; it reads whatever the name leads to, without a bound; and it
//! drops `info/exclude` where Git applies it, when the `.git` file's path is relative or its
//! directory has no `commondir` (a submodule).
//!
//! A rule file is untrusted input (plan §11): at most [`MAX_BYTES`] of a regular file, opened
//! without blocking, a `.gitignore` never through a link, and no more than [`MAX_HELD`] of all of them
//! at a time. Which files are too many follows from the tree alone: a directory's own and those above it
//! have to fit. Threads may hold others besides, in an order that differs from walk to walk; when that is
//! too much, the walk says so ([`Rules::crowded`]) and is made again by one thread, which never does.
//! One Git would read and this does not (too long, one too many, a read that failed, a `!` line no glob
//! is known for) could show what the files above it hide, so below it nothing those say counts: the listing holds more, never less, and says how many there were
//! ([`Listing::unknown_ignores`](jfl_application::Listing::unknown_ignores)).
//!
//! A Mac's Git composes the names it reads (`core.precomposeUnicode`; [`jfl_application::names`], IDX-46) and not the
//! patterns. So with [`NameForm::Composed`] a path is matched with everything below the root composed, and
//! a name of which that is not known is [`Verdict::Unsure`], as is everything below a directory with one: a
//! pattern with a slash may name that directory.
//!
//! Each rule file is read once per walk; one that changes meanwhile raises an event the watch hears.
//!
//! Pinned by: `tests/ignores.rs`, against the installed Git; that threads change nothing, by
//! `rules::tests::should_decide_the_same_when_another_thread_is_still_in_a_directory_above`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::ffi::{OsStr, OsString};
use std::fs::{self, File};
use std::io::Read as _;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};

use ignore::Match;
use ignore::gitignore::{Gitignore, GitignoreBuilder};
use jfl_application::names::composed;
use jfl_application::source_tree::NameCase;
use jfl_application::{NameForm, NameRules};
use rustix::fs::{Mode, OFlags};
use rustix::io::Errno;

use crate::pattern::{self, Line};

/// The longest file read here, `.git` and `commondir` included.
const MAX_BYTES: u64 = 256 * 1024;

/// The most bytes of ignore files whose rules one walk holds at a time, and so the most that a directory
/// and those above it may have. A matcher takes some 500 times its file's length, so many files, each
/// short enough, could take the daemon's memory.
const MAX_HELD: u64 = 2 * MAX_BYTES;

/// The rules of one worktree, for one walk by `ignore`'s parallel walker.
///
/// The walker visits a directory, asks its filter about each entry on the same thread, and queues
/// those let through. So [`Rules::enter`] leaves the directory's rules to the thread, which takes no
/// lock for a name, and a queued directory is in the shared map with what decides around it: rules are
/// dropped once nothing below their directory is left to walk. The root's own are kept, and a
/// directory with only those around it, as nearly all are, is not in the map: its lock, taken twice for
/// every directory, made four threads 7 % slower. Were the walker to ask in another order, a name would
/// find no rules and be listed.
#[derive(Debug)]
pub(crate) struct Rules {
    /// How every pattern is compared.
    names: NameRules,
    /// The worktree's root.
    root_dir: PathBuf,
    /// `info/exclude`'s, which decide last.
    outermost: Arc<Layer>,
    /// What decides in the root, the first directory entered.
    root: OnceLock<Arc<Layer>>,
    /// What decides around each queued directory, where that is not `root` alone.
    queued: Mutex<HashMap<OsString, Arc<Layer>>>,
    /// How many `queued` holds. A directory's is counted before the walker can enter it.
    queued_count: AtomicUsize,
    /// The bytes of the files whose rules are held.
    held: Arc<AtomicU64>,
    /// How many files have rules that are not known.
    unknown: AtomicU64,
    /// Whether rules of other directories left no room for some that had to fit.
    crowded: AtomicBool,
}

/// The patterns that decide for a directory's entries, and those that decide when these do not match.
#[derive(Debug)]
struct Layer {
    patterns: Gitignore,
    outer: Option<Arc<Layer>>,
    /// The bytes of the files from here up whose rules were read, those above an unknown one included:
    /// a directory beside it may still need them.
    above: u64,
    _held: Option<Held>,
}

/// A rule file's part of [`Rules::held`], given back when its rules are dropped.
#[derive(Debug)]
struct Held {
    all: Arc<AtomicU64>,
    bytes: u64,
}

impl Drop for Held {
    fn drop(&mut self) {
        self.all.fetch_sub(self.bytes, Ordering::Relaxed);
    }
}

/// The directory a walker's thread is in.
struct Current {
    /// Whose walk it is.
    outermost: Arc<Layer>,
    /// The directory's path, without a slash at its end.
    dir: Vec<u8>,
    seen: Seen,
    layer: Arc<Layer>,
}

thread_local! {
    static CURRENT: RefCell<Option<Current>> = const { RefCell::new(None) };
}

/// A directory's path as Git's rules see it ([`Rules::seen`]).
enum Seen {
    /// The disk's.
    AsIs,
    Composed(PathBuf),
    /// A name in it is composed into what is not known.
    Unsure,
}

/// What the rules say of a path.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// Git ignores it.
    Hidden,
    /// Git does not.
    Shown,
    /// Git compares another spelling of its path, and which is not known.
    Unsure,
}

/// What a directory's `.gitignore` is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum IgnoreFile {
    /// Absent, or nothing with a second name.
    Plain,
    /// A symbolic link, which has no rules.
    Link,
    /// A file with a second name (a hard link).
    SecondName,
}

/// What a rule file gave.
enum Found {
    /// Git reads no rules there.
    Nothing,
    Text(Vec<u8>),
    /// Git may read rules there, and they are not known.
    Unknown,
}

impl Rules {
    pub(crate) fn new(root: &Path, names: NameRules) -> Self {
        let exclude = common_dir(root).map(|dir| read(&dir.join("info/exclude"), OFlags::empty()));
        let found = match exclude {
            Some(read) => found(read),
            None => Found::Nothing,
        };
        let mut rules = Self {
            names,
            root_dir: root.to_path_buf(),
            outermost: Layer::unknown(0),
            root: OnceLock::new(),
            queued: Mutex::default(),
            queued_count: AtomicUsize::new(0),
            held: Arc::default(),
            unknown: AtomicU64::new(0),
            crowded: AtomicBool::new(false),
        };
        // Nothing decides after these, so unknown ones hide nothing.
        rules.outermost = rules.layer(root, found, None);
        rules
    }

    /// Reads the rules of `dir`, the root or a directory [`Rules::queue`] was told of, and makes it the
    /// one this thread is in.
    pub(crate) fn enter(&self, dir: &Path) -> IgnoreFile {
        // This thread is done with the directory it was in, whose rules may take the room of these.
        CURRENT.with(RefCell::take);
        let file = dir.join(".gitignore");
        // Most directories have none, and an open that finds nothing costs several times this stat. The
        // open refuses a link all the same: one can take the file's place in between.
        let (found, kind) = match fs::symlink_metadata(&file) {
            Ok(meta) if meta.is_symlink() => (Found::Nothing, IgnoreFile::Link),
            Ok(meta) if meta.is_file() => match read(&file, OFlags::NOFOLLOW) {
                Err(Errno::LOOP) => (Found::Nothing, IgnoreFile::Link),
                read if meta.nlink() > 1 => (found(read), IgnoreFile::SecondName),
                read => (found(read), IgnoreFile::Plain),
            },
            Ok(_) => (Found::Nothing, IgnoreFile::Plain),
            Err(error) => {
                let error = Errno::from_io_error(&error).unwrap_or(Errno::IO);
                (found(Err(error)), IgnoreFile::Plain)
            }
        };
        let outer = self.outer(dir);
        let seen = self.seen(dir);
        let seen_dir: &Path = match &seen {
            Seen::Composed(seen) => seen,
            Seen::AsIs | Seen::Unsure => dir,
        };
        let layer = self.layer(seen_dir, found, Some(outer));
        // Set once, by the root.
        self.root.get_or_init(|| Arc::clone(&layer));
        let dir = dir.as_os_str().as_bytes();
        let current = Current {
            outermost: Arc::clone(&self.outermost),
            dir: dir.strip_suffix(b"/").unwrap_or(dir).to_vec(),
            seen,
            layer,
        };
        CURRENT.with(|at| at.replace(Some(current)));
        kind
    }

    /// What the rules say of `path`, in the directory this thread is in.
    pub(crate) fn verdict(&self, path: &Path, is_dir: bool) -> Verdict {
        self.around(path, |at, name| {
            let seen = match (self.names.form, &at.seen) {
                (NameForm::AsIs, _) => None,
                (NameForm::Composed, Seen::Unsure) => return Verdict::Unsure,
                (NameForm::Composed, Seen::AsIs) if name.is_ascii() => None,
                (NameForm::Composed, dir) => {
                    // A name that is not UTF-8 stays as it is: Git keeps one its `iconv` refuses.
                    let name = match std::str::from_utf8(name).map(composed) {
                        Ok(Some(name)) => PathBuf::from(&*name),
                        Ok(None) => return Verdict::Unsure,
                        Err(_) => PathBuf::from(OsStr::from_bytes(name)),
                    };
                    let dir: &Path = match dir {
                        Seen::Composed(dir) => dir,
                        Seen::AsIs | Seen::Unsure => Path::new(OsStr::from_bytes(&at.dir)),
                    };
                    Some(dir.join(name))
                }
            };
            let path = seen.as_deref().unwrap_or(path);
            let mut layer = Some(&at.layer);
            while let Some(at) = layer {
                match at.patterns.matched(path, is_dir) {
                    Match::Ignore(_) => return Verdict::Hidden,
                    Match::Whitelist(_) => return Verdict::Shown,
                    Match::None => layer = at.outer.as_ref(),
                }
            }
            Verdict::Shown
        })
        .unwrap_or(Verdict::Shown)
    }

    /// The path of the directory `dir` with each name below the root as Git's rules see it.
    fn seen(&self, dir: &Path) -> Seen {
        if self.names.form == NameForm::AsIs {
            return Seen::AsIs;
        }
        let Ok(below) = dir.strip_prefix(&self.root_dir) else {
            return Seen::AsIs;
        };
        if below.as_os_str().is_ascii() {
            return Seen::AsIs;
        }
        let mut seen = self.root_dir.clone();
        for name in below {
            match name.to_str().map(composed) {
                Some(Some(made)) => seen.push(&*made),
                Some(None) => return Seen::Unsure,
                // Not UTF-8: Git keeps it.
                None => seen.push(name),
            }
        }
        Seen::Composed(seen)
    }

    /// Notes that the walk will enter `dir`, which is in the directory this thread is in.
    pub(crate) fn queue(&self, dir: &Path) {
        let around = self.around(dir, |at, _| Arc::clone(&at.layer));
        let around = around.unwrap_or_else(|| Layer::unknown(0));
        if !self
            .root
            .get()
            .is_some_and(|root| Arc::ptr_eq(&around, root))
        {
            let mut queued = self.queued();
            queued.insert(dir.as_os_str().to_owned(), around);
            self.queued_count.store(queued.len(), Ordering::Release);
        }
    }

    /// What decides around `dir`.
    fn outer(&self, dir: &Path) -> Arc<Layer> {
        let queued = (self.queued_count.load(Ordering::Acquire) > 0).then(|| {
            let mut queued = self.queued();
            let around = queued.remove(dir.as_os_str());
            self.queued_count.store(queued.len(), Ordering::Release);
            around
        });
        let around = queued.flatten().or_else(|| self.root.get().cloned());
        around.unwrap_or_else(|| Arc::clone(&self.outermost))
    }

    /// How many rule files Git may read have rules that are not known.
    pub(crate) fn unknown(&self) -> u64 {
        self.unknown.load(Ordering::Relaxed)
    }

    /// Whether rules that had to fit found no room, since other threads held theirs: another walk may give
    /// another listing. Never so when one thread walks. It takes the directory queued last, so what is still
    /// queued was found in the same directory or in one above it, and nothing else is held.
    ///
    /// Pinned by: `tests/ignores.rs::should_apply_the_rules_of_two_directories_when_threads_hold_both_at_once`.
    pub(crate) fn crowded(&self) -> bool {
        self.crowded.load(Ordering::Relaxed)
    }

    /// `ask` in the directory that `path` is in, with its name there; `None` when this thread is not in it.
    fn around<T>(&self, path: &Path, ask: impl FnOnce(&Current, &[u8]) -> T) -> Option<T> {
        CURRENT.with_borrow(|at| {
            let at = at.as_ref()?;
            let name = path.as_os_str().as_bytes().strip_prefix(&*at.dir)?;
            let name = name.strip_prefix(b"/")?;
            let within = !name.contains(&b'/');
            (within && Arc::ptr_eq(&at.outermost, &self.outermost)).then(|| ask(at, name))
        })
    }

    /// What decides in `dir`, as Git's rules see its path, whose rule file gave `found`, inside what `outer` decides.
    fn layer(&self, dir: &Path, found: Found, outer: Option<Arc<Layer>>) -> Arc<Layer> {
        let above = outer.as_ref().map_or(0, |outer| outer.above);
        let known = match found {
            Found::Nothing => Some((Gitignore::empty(), None)),
            Found::Text(bytes) => self
                .hold(above, bytes.len())
                .and_then(|held| Some((patterns(dir, &bytes, self.names.case)?, Some(held)))),
            Found::Unknown => None,
        };
        let Some((patterns, held)) = known else {
            self.unknown.fetch_add(1, Ordering::Relaxed);
            return Layer::unknown(above);
        };
        match outer {
            Some(outer) if patterns.is_empty() => outer,
            outer => Arc::new(Layer {
                patterns,
                outer,
                above: above.saturating_add(held.as_ref().map_or(0, |held| held.bytes)),
                _held: held,
            }),
        }
    }

    /// `bytes` more held, unless that and the `above` bytes of the files above are past [`MAX_HELD`], or all
    /// that is held is.
    fn hold(&self, above: u64, bytes: usize) -> Option<Held> {
        let bytes = u64::try_from(bytes).ok()?;
        if above.saturating_add(bytes) > MAX_HELD {
            return None;
        }
        let before = self.held.fetch_add(bytes, Ordering::Relaxed);
        let held = Held {
            all: Arc::clone(&self.held),
            bytes,
        };
        if before.saturating_add(bytes) > MAX_HELD {
            self.crowded.store(true, Ordering::Relaxed);
            return None;
        }
        Some(held)
    }

    fn queued(&self) -> MutexGuard<'_, HashMap<OsString, Arc<Layer>>> {
        self.queued.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Layer {
    /// Hides nothing, whatever the files above say; `above` is as [`Layer::above`].
    fn unknown(above: u64) -> Arc<Self> {
        Arc::new(Self {
            patterns: Gitignore::empty(),
            outer: None,
            above,
            _held: None,
        })
    }
}

/// The patterns of a rule file's `bytes`, relative to `dir`; `None` when one that could show a file
/// is not known.
fn patterns(dir: &Path, bytes: &[u8], case: NameCase) -> Option<Gitignore> {
    let mut builder = GitignoreBuilder::new(dir);
    builder.case_insensitive(case == NameCase::Ignored).ok()?;
    let bytes = bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes);
    for line in bytes.split(|byte| *byte == b'\n') {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        let known = match pattern::read(line, case) {
            Line::Nothing => true,
            Line::Globs(globs) => globs
                .iter()
                .all(|glob| builder.add_line(None, glob).is_ok()),
            Line::Unknown => false,
        };
        if !known && line.starts_with(b"!") {
            return None;
        }
    }
    builder.build().ok()
}

/// The file at `path`, opened with `flags` besides.
fn read(path: &Path, flags: OFlags) -> rustix::io::Result<Found> {
    let flags = OFlags::RDONLY | OFlags::NONBLOCK | OFlags::CLOEXEC | flags;
    let file = File::from(rustix::fs::open(path, flags, Mode::empty())?);
    if !file.metadata().is_ok_and(|meta| meta.is_file()) {
        return Ok(Found::Nothing);
    }
    let mut bytes = Vec::new();
    let read = file.take(MAX_BYTES + 1).read_to_end(&mut bytes);
    let whole = read.is_ok_and(|read| u64::try_from(read).is_ok_and(|read| read <= MAX_BYTES));
    Ok(if whole {
        Found::Text(bytes)
    } else {
        Found::Unknown
    })
}

/// What `read` gave, a failure included: as in Git, a file that is not there or may not be read has no
/// rules.
fn found(read: rustix::io::Result<Found>) -> Found {
    match read {
        Ok(found) => found,
        Err(Errno::NOENT | Errno::ACCESS | Errno::LOOP | Errno::NOTDIR) => Found::Nothing,
        Err(_) => Found::Unknown,
    }
}

/// The repository's common directory, where `info/exclude` is: `.git`, or for a linked worktree the
/// one its `.git` file leads to.
fn common_dir(root: &Path) -> Option<PathBuf> {
    let git = root.join(".git");
    let meta = fs::metadata(&git).ok()?;
    if meta.is_dir() {
        return Some(git);
    }
    let pointer = pointer(&git)?;
    let git = root.join(pointer.strip_prefix("gitdir: ")?);
    Some(match self::pointer(&git.join("commondir")) {
        Some(common) => git.join(common),
        None => git,
    })
}

/// The first line of `file`.
fn pointer(file: &Path) -> Option<String> {
    let Ok(Found::Text(bytes)) = read(file, OFlags::empty()) else {
        return None;
    };
    let text = std::str::from_utf8(&bytes).ok()?;
    text.lines().next().map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use jfl_testkit::fixtures::ScratchDir;

    use super::*;

    /// Goes from the directory this thread is in down through `dirs`, each found in the one before, and
    /// says of each whether its `X.java` is hidden.
    fn down(rules: &Rules, dirs: &[PathBuf]) -> Vec<bool> {
        dirs.iter()
            .map(|dir| {
                rules.queue(dir);
                rules.enter(dir);
                rules.verdict(&dir.join("X.java"), false) == Verdict::Hidden
            })
            .collect()
    }

    #[test]
    fn should_decide_the_same_when_another_thread_is_still_in_a_directory_above() {
        // given: four directories, each in the one before, with rules of which two fit
        // Under `/tmp`: the crate holds no env grant to read `TMPDIR`.
        let scratch = ScratchDir::new(Path::new("/tmp"), "jfl-rules").unwrap();
        let root = scratch.path();
        let dirs: Vec<PathBuf> = ["d", "d/d", "d/d/d", "d/d/d/d"]
            .map(|dir| root.join(dir))
            .to_vec();
        let mut text = b"X.java\n".to_vec();
        text.resize(200 * 1024, b'#');
        for dir in &dirs {
            fs::create_dir(dir).unwrap();
            fs::write(dir.join(".gitignore"), &text).unwrap();
        }

        // when: one walk goes all the way; in the other a thread stays in the second directory, which means that
        // its rules are held, while the third and the fourth are read
        let one = Rules::new(root, NameRules::BYTES);
        one.enter(root);
        let by_one = down(&one, &dirs);
        let two = Rules::new(root, NameRules::BYTES);
        two.enter(root);
        let mut by_two = down(&two, &dirs[..2]);
        let still_there = two.around(&dirs[2], |at, _| Arc::clone(&at.layer));
        by_two.extend(down(&two, &dirs[2..]));

        // then
        assert_eq!(by_two, by_one);
        assert_eq!(by_one, [true, true, false, false]);
        assert!(still_there.is_some());
        assert_eq!((one.unknown(), two.unknown()), (2, 2));
        assert_eq!((one.crowded(), two.crowded()), (false, false));
    }
}
