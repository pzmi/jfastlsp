//! The walk: `ignore`'s parallel walker with the exclusions of plan §4.2.
//!
//! Each walker thread collects into its own [`Listing`] and merges it once, when the walker drops
//! the thread's visitor, so threads never contend per file. The exclusion rules run in
//! `filter_entry`, before the walker reads a directory, so a skipped subtree costs one or two
//! `lstat`s and is never read.
//!
//! What is left out, and why:
//! - `.gitignore` (every level below the root) and `$GIT_DIR/info/exclude` apply, without needing
//!   a `.git` here; ignore files above the root, the user's global gitignore and ripgrep's `.ignore`
//!   files do not, so a listing depends on the worktree alone. A file that is tracked and also
//!   matches a `.gitignore` pattern is left out, where Git keeps it (`just bench-fs` compares the
//!   listing with `git ls-files` on the corpus to catch that).
//! - The rules are read and applied here ([`crate::rules`]), not by `ignore`: a `.gitignore` that is a
//!   symbolic link holds none, as Git from 2.32 has it (IDX-41), and is named
//!   ([`Listing::linked_ignores`]). `$GIT_DIR/info/exclude` is followed, as every Git follows it.
//! - A Mac's Git composes the names it reads before its rules see them ([`jfl_application::names`], IDX-46). So
//!   do the rules here, and the listing keeps the disk's spelling.
//! - A `lombok.config` that they hide is listed all the same: Lombok reads it (IDX-68).
//! - Hidden directories are walked: Git tracks them.
//! - `jfl_application::source_tree::exclusion`'s rules, and `.git` itself.
//! - Symbolic links are never followed; one to a directory or to a `.java` file is reported as
//!   skipped (plan §11).
//!
//! Gaps (an unreadable directory, a `.java` name that is not UTF-8 or too long, a stat that fails,
//! the file cap, a file on whose path a name is of which it is not known what Git's rules see) are recorded in [`Listing::unlisted`], never dropped. Other JVM languages' sources
//! and build scripts are recorded in [`Listing::other`], stat'ed as `.java` files are (IDX-16,
//! IDX-34), under a cap of their own and never against the file cap.

use std::ffi::OsStr;
use std::fs;
use std::mem;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use ignore::{DirEntry, ParallelVisitor, ParallelVisitorBuilder, WalkBuilder, WalkState};
use jfl_application::NameRules;
use jfl_application::languages::indexed_language_of_bytes;
use jfl_application::source_tree::{
    BUILD_FILES, Exclusion, GitEntry, GitMarker, ListMode, ListedFile, Listing, NameCase,
    SETTINGS_FILES, Skipped, Unlisted, UnlistedReason, exclusion, is_git_metadata,
    is_other_source_name, is_settings_name, nested_root,
};
use jfl_domain::RelPath;

use crate::FsConfig;
use crate::file::file_stat;
use crate::rules::{IgnoreFile, Rules, Verdict};

/// Lists the `.java` files under `root`, a directory, and counts the other JVM languages' sources
/// and build scripts beside them; `names` is how names are compared with ignore patterns.
/// Whichever spelling of a name that takes, the one listed is the disk's.
///
/// Pinned by the `source_tree` contract suite (`tests/contract.rs`), `tests/worktrees.rs` and
/// `tests/symlinks.rs`.
#[must_use]
pub fn list(root: &Path, mode: ListMode, names: NameRules, config: &FsConfig) -> Listing {
    list_on(root, mode, names, config, device_of)
}

/// The device `path` lives on, links not followed.
fn device_of(path: &Path) -> Option<u64> {
    fs::symlink_metadata(path).ok().map(|meta| meta.dev())
}

/// [`list`], with `device` telling which device a directory lives on (`lstat`'s `st_dev` in
/// [`list`]; a test stands in a mount point with it). A directory on another device than the
/// root is a mount point: it is not walked and is reported as a gap
/// ([`UnlistedReason::OtherFilesystem`]), since the root's filesystem type, which decides whether
/// the view is watched, says nothing about it (a network or FUSE mount inside a worktree).
///
/// Pinned by: `tests/files.rs::should_report_a_gap_and_not_walk_it_when_a_directory_is_another_filesystem`.
pub fn list_on(
    root: &Path,
    mode: ListMode,
    names: NameRules,
    config: &FsConfig,
    device: fn(&Path) -> Option<u64>,
) -> Listing {
    let (mut listing, crowded) = walk(root, mode, names, config, config.walk_threads, device);
    if crowded {
        // What the threads held together decided some of it. One thread's listing follows from the tree, so it
        // is made once more and no more.
        (listing, _) = walk(root, mode, names, config, 1, device);
    }
    #[cfg(target_os = "linux")]
    mounted_files(root, device(root), &mut listing);
    listing.sort();
    listing
}

/// The walk itself, by `threads`: what `ignore`'s walker comes by, and whether they left each other no room
/// for the ignore rules ([`Rules::crowded`]).
fn walk(
    root: &Path,
    mode: ListMode,
    names: NameRules,
    config: &FsConfig,
    threads: usize,
    device: fn(&Path) -> Option<u64>,
) -> (Listing, bool) {
    let rules = Arc::new(Rules::new(root, names));
    let skipped: Arc<Mutex<Vec<Skipped>>> = Arc::default();
    let gaps: Arc<Mutex<Listing>> = Arc::default();
    let root_device = device(root);
    let shared = Mutex::new(Listing::default());
    let files = AtomicUsize::new(0);

    let mut builder = WalkBuilder::new(root);
    builder
        .standard_filters(false)
        .follow_links(false)
        .threads(threads);
    let filter_root = root.to_path_buf();
    let filter_skipped = Arc::clone(&skipped);
    let filter_gaps = Arc::clone(&gaps);
    let filter_rules = Arc::clone(&rules);
    builder.filter_entry(move |entry| {
        let is_dir = entry.file_type().is_some_and(|t| t.is_dir());
        if entry.depth() > 0 && (is_dir || is_reported(entry)) {
            match filter_rules.verdict(entry.path(), is_dir) {
                Verdict::Hidden => return false,
                Verdict::Shown => {}
                // Kept, and so is what is below a directory: no file that Git shows is then missing for its
                // spelling. The gap says that Git may hide this one.
                Verdict::Unsure if entry.file_type().is_some_and(|t| t.is_file()) => filter_gaps
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .record_unlisted(Unlisted {
                        path: relative(&filter_root, entry.path()).ok(),
                        why: UnlistedReason::UnsureSpelling,
                    }),
                Verdict::Unsure => {}
            }
        }
        if entry.depth() > 0 && is_dir && device(entry.path()) != root_device {
            filter_gaps
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .record_unlisted(Unlisted {
                    path: relative(&filter_root, entry.path()).ok(),
                    why: UnlistedReason::OtherFilesystem,
                });
            return false;
        }
        let keep = keep(entry, &filter_root, names.case, &filter_skipped);
        if keep && is_dir {
            filter_rules.queue(entry.path());
        }
        keep
    });

    let mut visitors = Visitors {
        root,
        mode,
        max_files: config.max_files,
        files: &files,
        rules: &rules,
        shared: &shared,
    };
    builder.build_parallel().visit(&mut visitors);

    let mut listing = shared.into_inner().unwrap_or_else(PoisonError::into_inner);
    let skipped = mem::take(&mut *skipped.lock().unwrap_or_else(PoisonError::into_inner));
    listing.skipped = skipped;
    listing.unknown_ignores = rules.unknown();
    listing.take_unlisted(&mut gaps.lock().unwrap_or_else(PoisonError::into_inner));
    (listing, rules.crowded())
}

/// Records every mount point below `root` that is no directory: in [`Listing::mounted`] on the root's
/// own device, else as a gap, as a directory on another device is. A `.gitignore` among them is an
/// indirect ignore file. A mount table that cannot be read is a gap too. The table is read after
/// the walk: a mount made during it changes the table the watch polls, which is a lost watch.
///
/// Pinned by: `crates/jfl-composition/tests/mounts.rs`'s `should_hear_*_mounted_*` (they mount).
#[cfg(target_os = "linux")]
fn mounted_files(root: &Path, root_device: Option<u64>, listing: &mut Listing) {
    let real = fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let Ok(mounts) = crate::mounts::read_bearing(&real) else {
        listing.record_unlisted(Unlisted {
            path: None,
            why: UnlistedReason::Unreadable,
        });
        return;
    };
    let mut points: Vec<PathBuf> = mounts.into_iter().map(|m| m.point).collect();
    points.sort_unstable();
    points.dedup();
    for point in points {
        if point == real || !point.starts_with(&real) {
            continue;
        }
        let Ok(meta) = fs::symlink_metadata(&point) else {
            continue;
        };
        if meta.is_dir() {
            continue;
        }
        match relative(&real, &point) {
            Ok(path) if Some(meta.dev()) == root_device => {
                if path.file_name() == ".gitignore" {
                    listing.indirect_ignores.push(path);
                } else {
                    listing.mounted.push(path);
                }
            }
            path => listing.record_unlisted(Unlisted {
                path: path.ok(),
                why: UnlistedReason::OtherFilesystem,
            }),
        }
    }
    listing.indirect_ignores.sort_unstable();
    listing.indirect_ignores.dedup();
}

/// The path of `path` under `root`, when it is a valid [`RelPath`].
fn relative(root: &Path, path: &Path) -> Result<RelPath, UnlistedReason> {
    // The walker joins names onto the root, so the root's bytes and a slash come first: comparing
    // them costs a fraction of `strip_prefix`, which parses both paths' components.
    let bytes = path.as_os_str().as_bytes();
    let joined = bytes
        .strip_prefix(root.as_os_str().as_bytes())
        .and_then(|rest| rest.strip_prefix(b"/"));
    let below = match joined {
        Some(rest) => OsStr::from_bytes(rest),
        None => path
            .strip_prefix(root)
            .map_err(|_| UnlistedReason::Unreadable)?
            .as_os_str(),
    };
    let text = below.to_str().ok_or(UnlistedReason::NonUtf8Name)?;
    RelPath::new(text).map_err(|error| match error {
        jfl_domain::PathError::TooLong { .. } => UnlistedReason::PathTooLong,
        _ => UnlistedReason::Unreadable,
    })
}

/// `jfl_application::source_tree::nested_root` on what `lstat` finds at `dir/.git`: any entry,
/// links not followed (the same rule `jfl-adapter-git`'s root resolution applies).
fn git_entry(dir: &Path) -> Option<GitEntry> {
    let found = fs::symlink_metadata(dir.join(".git")).ok().map(|meta| {
        let kind = meta.file_type();
        GitMarker::of(kind.is_dir(), kind.is_file(), kind.is_symlink())
    });
    nested_root(found)
}

fn has_build_file(dir: &Path) -> bool {
    BUILD_FILES
        .iter()
        .any(|name| fs::symlink_metadata(dir.join(name)).is_ok())
}

/// Whether the registry gives this name an indexed language, by its bytes: a name that is not
/// UTF-8 is still listed, as a gap.
fn is_indexed_name(name: &OsStr) -> bool {
    indexed_language_of_bytes(name.as_bytes()).is_some()
}

/// Whether a listing names `entry`, no directory, when no rule ignores it. The rules are asked
/// about no other: most files of a tree are none of these. Nor about a `lombok.config`, which counts for Lombok
/// whether Git ignores it or not.
fn is_reported(entry: &DirEntry) -> bool {
    let name = entry.file_name();
    if name.to_str().is_some_and(is_settings_name) {
        return false;
    }
    is_indexed_name(name)
        || !entry.file_type().is_some_and(|t| t.is_file())
        || is_other_source_name(&name.to_string_lossy())
}

/// The exclusion rule for the directory `dir` strictly below `root`; `None` to walk into it.
fn dir_exclusion(root: &Path, dir: &Path) -> Option<Exclusion> {
    let name = dir.file_name()?.to_str()?;
    let parent = dir
        .parent()
        .filter(|parent| *parent != root)
        .and_then(Path::file_name)
        .and_then(OsStr::to_str);
    exclusion(
        parent,
        name,
        || git_entry(dir),
        || dir.parent().is_some_and(has_build_file),
    )
}

/// The directories at and below `start` (`root` or a directory under it) that a watch covers:
/// every directory the exclusion rules accept, `.gitignore`d ones included (a `.gitignore` edit
/// can bring them back), never through a link. `start` itself is left out when it is a link, not
/// a directory, or excluded. The second value is each directory that could not be read (`NotFound`
/// left out: a directory removed meanwhile is hinted by its parent's watch).
///
/// The whole tree (`start` is `root`, a watch's start) is walked by `ignore`'s parallel walker on
/// `threads` threads (`FsConfig::walk_threads`; 0 lets `ignore` choose), as the listing is: after a page-cache drop each of medium's 2,800 directories is a wait on the
/// disk, and one thread waiting on each in turn took about 100 ms of the first answer
/// (`doc/bench/README.md`, IDX-19). A directory below the root (a new one, from a hint) is walked
/// on the calling thread.
///
/// Pinned by: `tests/watch.rs::should_watch_only_what_the_rules_accept_when_a_tree_is_walked`.
#[must_use]
pub fn watched_dirs(
    root: &Path,
    start: &Path,
    threads: usize,
) -> (Vec<PathBuf>, Vec<std::io::ErrorKind>) {
    if start != root {
        let is_dir = fs::symlink_metadata(start).is_ok_and(|m| m.is_dir());
        if !is_dir || dir_exclusion(root, start).is_some() || inside_excluded(root, start) {
            return (Vec::new(), Vec::new());
        }
    }
    let mut builder = WalkBuilder::new(start);
    builder.standard_filters(false).follow_links(false);
    let filter_root = root.to_path_buf();
    builder.filter_entry(move |entry| {
        if entry.depth() == 0 {
            return true;
        }
        let is_dir = entry.file_type().is_some_and(|t| t.is_dir());
        is_dir
            && !entry.file_name().to_str().is_some_and(is_git_metadata)
            && dir_exclusion(&filter_root, entry.path()).is_none()
    });
    let found: Mutex<(Vec<PathBuf>, Vec<std::io::ErrorKind>)> = Mutex::default();
    let take = |entry: Result<DirEntry, ignore::Error>| {
        let mut found = found.lock().unwrap_or_else(PoisonError::into_inner);
        match entry {
            Ok(entry) if entry.file_type().is_some_and(|t| t.is_dir()) => {
                found.0.push(entry.into_path());
            }
            Ok(_) => {}
            Err(error) => match error.io_error().map(std::io::Error::kind) {
                Some(std::io::ErrorKind::NotFound) | None => {}
                Some(kind) => found.1.push(kind),
            },
        }
    };
    if start == root {
        builder.threads(threads).build_parallel().run(|| {
            Box::new(|entry| {
                take(entry);
                WalkState::Continue
            })
        });
    } else {
        builder.build().for_each(take);
    }
    found.into_inner().unwrap_or_else(PoisonError::into_inner)
}

/// Whether `dir` lies under `.git` or `.claude/worktrees/` below `root`.
fn inside_excluded(root: &Path, dir: &Path) -> bool {
    relative(root, dir).is_ok_and(|path| {
        jfl_application::source_tree::hint_excluded(
            &path,
            jfl_application::source_tree::HintSubject::Directory,
        )
    })
}

/// `filter_entry`: whether the walker yields `entry` and, for a directory, reads it.
fn keep(entry: &DirEntry, root: &Path, case: NameCase, skipped: &Mutex<Vec<Skipped>>) -> bool {
    if entry.depth() == 0 {
        return true;
    }
    let name = entry.file_name();
    let is_git = |name: &str| match case {
        NameCase::Exact => is_git_metadata(name),
        NameCase::Ignored => is_git_metadata(&name.to_ascii_lowercase()),
    };
    if name.to_str().is_some_and(is_git) {
        return false;
    }
    let Some(file_type) = entry.file_type() else {
        return true;
    };
    let path = entry.path();
    let why = if file_type.is_symlink() {
        let reported = is_indexed_name(name)
            || name
                .to_str()
                .is_some_and(|name| is_settings_name(name) || SETTINGS_FILES.contains(&name))
            || fs::metadata(path).is_ok_and(|m| m.is_dir());
        if !reported {
            return false;
        }
        Some(Exclusion::Symlink)
    } else if file_type.is_dir() {
        dir_exclusion(root, path)
    } else {
        None
    };
    let Some(why) = why else {
        return true;
    };
    if let Ok(path) = relative(root, path) {
        skipped
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(Skipped { path, why });
    }
    false
}

struct Visitors<'s> {
    root: &'s Path,
    mode: ListMode,
    max_files: usize,
    files: &'s AtomicUsize,
    rules: &'s Rules,
    shared: &'s Mutex<Listing>,
}

impl<'s> ParallelVisitorBuilder<'s> for Visitors<'s> {
    fn build(&mut self) -> Box<dyn ParallelVisitor + 's> {
        Box::new(Visitor {
            root: self.root,
            mode: self.mode,
            max_files: self.max_files,
            files: self.files,
            rules: self.rules,
            shared: self.shared,
            local: Listing::default(),
        })
    }
}

/// One walker thread's collector; merges into the shared listing when the walker drops it.
struct Visitor<'s> {
    root: &'s Path,
    mode: ListMode,
    max_files: usize,
    files: &'s AtomicUsize,
    rules: &'s Rules,
    shared: &'s Mutex<Listing>,
    local: Listing,
}

impl Visitor<'_> {
    /// A directory the rules admitted: recorded, and its own rules read, before the walker asks about
    /// its entries.
    fn dir(&mut self, entry: &DirEntry) {
        if entry.depth() > 0
            && let Ok(path) = relative(self.root, entry.path())
        {
            self.local.dirs.push(path);
        }
        let named = match self.rules.enter(entry.path()) {
            IgnoreFile::Plain => return,
            IgnoreFile::Link => &mut self.local.linked_ignores,
            IgnoreFile::SecondName => &mut self.local.indirect_ignores,
        };
        named.extend(relative(self.root, &entry.path().join(".gitignore")));
    }

    fn gap(&mut self, path: Option<RelPath>, why: UnlistedReason) {
        self.local.record_unlisted(Unlisted { path, why });
    }

    /// A file of another language, stat'ed as a `.java` file is; `None` when it has no path or its
    /// stat failed, so that it is counted and not known.
    fn other(&self, entry: &DirEntry) -> Option<ListedFile> {
        let path = relative(self.root, entry.path()).ok()?;
        let stat = match self.mode {
            ListMode::Paths => None,
            ListMode::PathsAndStat => Some(file_stat(&entry.metadata().ok()?)),
        };
        Some(ListedFile { path, stat })
    }

    fn file(&mut self, entry: &DirEntry) -> WalkState {
        let path = match relative(self.root, entry.path()) {
            Ok(path) => path,
            Err(why) => {
                let parent = entry
                    .path()
                    .parent()
                    .and_then(|parent| relative(self.root, parent).ok());
                self.gap(parent, why);
                return WalkState::Continue;
            }
        };
        if self.files.fetch_add(1, Ordering::Relaxed) >= self.max_files {
            self.gap(None, UnlistedReason::TooManyFiles);
            return WalkState::Quit;
        }
        let stat = match self.mode {
            ListMode::Paths => None,
            ListMode::PathsAndStat => match entry.metadata() {
                Ok(meta) => Some(file_stat(&meta)),
                Err(_) => {
                    self.gap(Some(path), UnlistedReason::StatFailed);
                    return WalkState::Continue;
                }
            },
        };
        self.local.files.push(ListedFile { path, stat });
        WalkState::Continue
    }
}

/// The deepest path an `ignore` error names.
fn error_path(error: &ignore::Error) -> Option<&Path> {
    match error {
        ignore::Error::WithPath { path, .. } => Some(path),
        ignore::Error::WithDepth { err, .. } | ignore::Error::WithLineNumber { err, .. } => {
            error_path(err)
        }
        ignore::Error::Loop { child, .. } => Some(child),
        _ => None,
    }
}

impl ParallelVisitor for Visitor<'_> {
    fn visit(&mut self, entry: Result<DirEntry, ignore::Error>) -> WalkState {
        match entry {
            Ok(entry) => {
                if entry.file_type().is_some_and(|t| t.is_dir()) {
                    self.dir(&entry);
                    return WalkState::Continue;
                }
                let is_file = entry.file_type().is_some_and(|t| t.is_file());
                if is_file && is_indexed_name(entry.file_name()) {
                    return self.file(&entry);
                }
                if is_file && is_other_source_name(&entry.file_name().to_string_lossy()) {
                    let file = self.other(&entry);
                    self.local.record_other(file);
                }
                WalkState::Continue
            }
            Err(error) => {
                let path: Option<PathBuf> = error_path(&error).map(Path::to_path_buf);
                let path = path.and_then(|p| relative(self.root, &p).ok());
                self.gap(path, UnlistedReason::Unreadable);
                WalkState::Continue
            }
        }
    }
}

impl Drop for Visitor<'_> {
    fn drop(&mut self) {
        let mut local = mem::take(&mut self.local);
        let mut shared = self.shared.lock().unwrap_or_else(PoisonError::into_inner);
        shared.take_unlisted(&mut local);
        shared.files.extend(local.files);
        shared.dirs.extend(local.dirs);
        shared.indirect_ignores.extend(local.indirect_ignores);
        shared.linked_ignores.extend(local.linked_ignores);
        shared.other_count = shared.other_count.saturating_add(local.other_count);
        let room =
            jfl_application::source_tree::MAX_LISTED_OTHER.saturating_sub(shared.other.len());
        shared.other.extend(local.other.into_iter().take(room));
    }
}
