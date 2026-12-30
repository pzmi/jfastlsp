//! `SourceTree` over the filesystem: scanning with nested-worktree exclusion, reading, stat and
//! watcher hints. Role: adapter.
//!
//! - The walk ([`walk`]) is `ignore`'s parallel walker (ripgrep's): `.gitignore`, `.git/info/exclude`
//!   and nothing outside the root (no parent directories' ignore files, no global gitignore, no
//!   `.ignore`), each read here and never a `.gitignore` that is a link (`rules`), hidden directories
//!   walked, symbolic links never followed, and the exclusions of
//!   `jfl_application::source_tree::exclusion` (plan §4.2).
//! - Reads are bounded and refuse anything but a regular file; the file is opened non-blocking, so
//!   a FIFO cannot block a read ([`file`]). No read or stat of a view's file goes through a symbolic
//!   link below the root, whatever named the path ([`beneath`]).
//! - The watcher ([`watch`]) is `notify`'s recommended backend: on Linux one inotify watch per
//!   directory the exclusion rules accept, added before a new directory's hint is handed out
//!   (watch, then hint); on macOS one recursive FSEvents stream. Its hints go through a bounded,
//!   coalescing `HintQueue`; what it reports and what it cannot are in [`watch`]'s doc (plan
//!   §4.3). On Linux each watch also reads the process's mount table before it hands out a hint,
//!   so a filesystem mounted inside a view is a lost watch (`mounts`, IDX-22).
//! - The JARs of a build tool's cache are listed and opened by the same rule ([`FsLibraryFiles`], PROJ-11).
//!
//! Every blocking job runs on the [`BlockingPool`] composition gives the adapter (fnd §4.4); the
//! `*_blocking` methods are the same jobs for callers already off the runtime (the benchmark).
//!
//! What it does is the `source_tree` contract suite, run against it in `tests/contract.rs`.

use std::path::{Path, PathBuf};

use jfl_application::source_tree::{
    Above, FileStat, FsKind, Links, ListMode, Listing, LookAbove, MTime, ReadBytes, RootsSeen,
    SourceTree, SourceTreeError, is_cookie, is_cookie_name,
};
use jfl_application::{BlockingPool, DEFAULT_HINT_CAPACITY, NameRules, RootSeen};
use jfl_domain::{FileUri, RelPath};

pub mod beneath;
pub mod file;
mod library;
#[cfg(target_os = "linux")]
pub mod mounts;
mod pattern;
pub mod root;
mod rules;
pub mod walk;
pub mod watch;

use beneath::Root;
pub use library::{FsLibraryFile, FsLibraryFiles};
pub use watch::{FsWatch, LATE_EVENTS};

/// The most files one listing holds before it stops and reports `TooManyFiles`: ten times the
/// largest corpus repository (elasticsearch, 33.9k files), far past any real worktree, so only a
/// pathological tree is cut.
pub const DEFAULT_MAX_FILES: usize = 1_000_000;

/// How the adapter walks and watches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FsConfig {
    /// The walker's threads; 0 lets `ignore` choose (the available parallelism, at most 12).
    pub walk_threads: usize,
    /// Each watch's hint queue capacity (`jfl_application::hints`).
    pub hint_capacity: usize,
    /// The file cap of one listing.
    pub max_files: usize,
    /// What `openat2` answers in the kernel's place: `None` asks the kernel. A test stands in a
    /// sandbox that refuses the call with it ([`beneath`]).
    #[cfg(target_os = "linux")]
    pub openat2_refused: Option<rustix::io::Errno>,
}

impl Default for FsConfig {
    fn default() -> Self {
        Self {
            walk_threads: 0,
            hint_capacity: DEFAULT_HINT_CAPACITY,
            max_files: DEFAULT_MAX_FILES,
            #[cfg(target_os = "linux")]
            openat2_refused: None,
        }
    }
}

/// The filesystem `SourceTree`.
#[derive(Debug, Clone)]
pub struct FsSourceTree<P> {
    pool: P,
    config: FsConfig,
}

impl<P: BlockingPool> FsSourceTree<P> {
    /// An adapter running its blocking jobs on `pool`.
    pub fn new(pool: P, config: FsConfig) -> Self {
        Self { pool, config }
    }

    /// [`SourceTree::list`], on the calling thread.
    pub fn list_blocking(
        &self,
        root: &FileUri,
        mode: ListMode,
    ) -> Result<Listing, SourceTreeError> {
        self.list_matching_blocking(root, mode, NameRules::BYTES)
    }

    /// [`SourceTree::list_matching`], on the calling thread.
    pub fn list_matching_blocking(
        &self,
        root: &FileUri,
        mode: ListMode,
        names: NameRules,
    ) -> Result<Listing, SourceTreeError> {
        let root = root_dir(root)?;
        Ok(walk::list(&root, mode, names, &self.config))
    }

    /// [`SourceTree::read`], on the calling thread.
    pub fn read_blocking(
        &self,
        root: &FileUri,
        path: &RelPath,
        limit: usize,
    ) -> Result<ReadBytes, SourceTreeError> {
        file::read(&open_root(root, &self.config)?, path, limit)
    }

    /// [`SourceTree::stat`], on the calling thread.
    pub fn stat_blocking(
        &self,
        root: &FileUri,
        path: &RelPath,
    ) -> Result<FileStat, SourceTreeError> {
        file::stat(&open_root(root, &self.config)?, path)
    }

    /// [`SourceTree::watch`], on the calling thread.
    pub fn watch_blocking(&self, root: &FileUri) -> Result<FsWatch<P>, SourceTreeError>
    where
        P: Clone,
    {
        watch::watch(
            &root_dir(root)?,
            self.config.hint_capacity,
            self.config.walk_threads,
            self.pool.clone(),
        )
    }
}

impl<P: BlockingPool + Clone> SourceTree for FsSourceTree<P> {
    type Watch = FsWatch<P>;

    async fn list(&self, root: &FileUri, mode: ListMode) -> Result<Listing, SourceTreeError> {
        self.list_matching(root, mode, NameRules::BYTES).await
    }

    async fn list_matching(
        &self,
        root: &FileUri,
        mode: ListMode,
        names: NameRules,
    ) -> Result<Listing, SourceTreeError> {
        let root = root.clone();
        let config = self.config;
        self.pool
            .run(move || {
                let root = root_dir(&root)?;
                Ok(walk::list(&root, mode, names, &config))
            })
            .await?
    }

    async fn read(
        &self,
        root: &FileUri,
        path: &RelPath,
        limit: usize,
    ) -> Result<ReadBytes, SourceTreeError> {
        let (root, path) = (root.clone(), path.clone());
        let config = self.config;
        self.pool
            .run(move || file::read(&open_root(&root, &config)?, &path, limit))
            .await?
    }

    async fn read_above(&self, root: &FileUri, name: &'static str, limit: usize) -> Above {
        let look = self.look_above(root, name, limit);
        self.pool.run(look).await?
    }

    fn look_above(&self, root: &FileUri, name: &'static str, limit: usize) -> LookAbove {
        let root = root.clone();
        Box::new(move || Ok(file::read_above(Path::new(root.path()), name, limit)))
    }

    async fn root_seen(&self, root: &FileUri) -> Result<RootSeen, SourceTreeError> {
        let root = root.clone();
        self.pool
            .run(move || root::root_seen(Path::new(root.path())))
            .await?
    }

    fn roots_seen(&self, roots: Vec<FileUri>) -> RootsSeen {
        let pool = self.pool.clone();
        Box::pin(async move {
            let look = move || {
                let seen = |root: &FileUri| root::root_seen(Path::new(root.path()));
                roots.iter().map(seen).collect()
            };
            pool.run(look).await.unwrap_or_default()
        })
    }

    async fn stat(&self, root: &FileUri, path: &RelPath) -> Result<FileStat, SourceTreeError> {
        let (root, path) = (root.clone(), path.clone());
        let config = self.config;
        self.pool
            .run(move || file::stat(&open_root(&root, &config)?, &path))
            .await?
    }

    async fn stat_batch(
        &self,
        root: &FileUri,
        paths: Vec<RelPath>,
        links: Links,
    ) -> Vec<Result<Option<FileStat>, SourceTreeError>> {
        let root = root.clone();
        let config = self.config;
        let asked = paths.len();
        self.pool
            .run(move || file::stat_any(Path::new(root.path()), &paths, links, &config))
            .await
            .unwrap_or_else(|_| vec![Err(SourceTreeError::Interrupted); asked])
    }

    async fn prefetch(&self, root: &FileUri, paths: &[RelPath], limit: usize) {
        let (root, paths) = (root.clone(), paths.to_vec());
        let config = self.config;
        let _ = self
            .pool
            .run(move || {
                if let Ok(root) = open_root(&root, &config) {
                    file::prefetch(&root, &paths, limit);
                }
            })
            .await;
    }

    async fn may_write(
        &self,
        root: &FileUri,
        paths: Vec<RelPath>,
        name: &str,
        limit: usize,
    ) -> Vec<bool> {
        let (root, name) = (root.clone(), name.to_owned());
        let config = self.config;
        let asked = paths.len();
        let look = move || {
            let root = open_root(&root, &config).ok()?;
            let name = memchr::memmem::Finder::new(&name);
            let look = |path| file::may_write(&root, path, &name, limit);
            Some(paths.iter().map(look).collect())
        };
        let seen = self.pool.run(look).await.ok().flatten();
        seen.unwrap_or_else(|| vec![true; asked])
    }

    async fn watch(&self, root: &FileUri) -> Result<FsWatch<P>, SourceTreeError> {
        let root = root.clone();
        let (capacity, threads) = (self.config.hint_capacity, self.config.walk_threads);
        let pool = self.pool.clone();
        self.pool
            .run(move || watch::watch(&root_dir(&root)?, capacity, threads, pool))
            .await?
    }

    async fn filesystem(&self, root: &FileUri) -> Result<FsKind, SourceTreeError> {
        let root = root.clone();
        self.pool.run(move || filesystem(&root_dir(&root)?)).await?
    }

    async fn sweep_cookies(&self, root: &FileUri, before: MTime) -> Result<u64, SourceTreeError> {
        let root = root.clone();
        self.pool
            .run(move || sweep_cookies(&root_dir(&root)?, before))
            .await?
    }

    async fn write_cookie(&self, root: &FileUri, name: &RelPath) -> Result<(), SourceTreeError> {
        let (root, name) = (root.clone(), name.clone());
        self.pool
            .run(move || write_cookie(&root_dir(&root)?, &name))
            .await?
    }
}

/// The kind of filesystem `dir` lives on, from `statfs(2)`'s `f_type` (every magic fits in 32
/// bits; a 32-bit `f_type` holds the larger ones as negative numbers, hence the mask).
///
/// Pinned by: the `source_tree` contract's `reports_a_local_filesystem` (`tests/contract.rs`).
#[cfg(target_os = "linux")]
fn filesystem(dir: &Path) -> Result<FsKind, SourceTreeError> {
    let stat = rustix::fs::statfs(dir).map_err(|e| file::map_io(&e.into()))?;
    let magic = u64::try_from(i128::from(stat.f_type) & 0xFFFF_FFFF).unwrap_or(0);
    Ok(FsKind::from_linux_magic(magic))
}

/// The kind of filesystem `dir` lives on, from `statfs(2)`'s `f_fstypename`.
///
/// Pinned by: the `source_tree` contract's `reports_a_local_filesystem` (`tests/contract.rs`).
#[cfg(target_os = "macos")]
fn filesystem(dir: &Path) -> Result<FsKind, SourceTreeError> {
    let stat = rustix::fs::statfs(dir).map_err(|e| file::map_io(&e.into()))?;
    let name: Vec<u8> = stat
        .f_fstypename
        .iter()
        .take_while(|c| **c != 0)
        .flat_map(|c| c.to_ne_bytes())
        .collect();
    Ok(core::str::from_utf8(&name).map_or(FsKind::Other, FsKind::from_bsd_name))
}

/// Elsewhere the type is not read: never watched.
#[cfg(not(any(target_os = "linux", target_os = "macos")))]
fn filesystem(dir: &Path) -> Result<FsKind, SourceTreeError> {
    let _ = dir;
    Ok(FsKind::Other)
}

/// Removes the stale cookies directly in `root`: regular files (by `lstat`: a link is never
/// followed or removed) whose name is exactly a cookie's and whose mtime is before `before`.
///
/// Pinned by: `tests/files.rs::should_sweep_only_stale_regular_cookies_when_a_view_opens`.
fn sweep_cookies(root: &Path, before: MTime) -> Result<u64, SourceTreeError> {
    let mut removed = 0_u64;
    for entry in std::fs::read_dir(root).map_err(|e| file::map_io(&e))? {
        let Ok(entry) = entry else {
            continue;
        };
        let name = entry.file_name();
        if !name.to_str().is_some_and(is_cookie_name) {
            continue;
        }
        let path = entry.path();
        let Ok(meta) = std::fs::symlink_metadata(&path) else {
            continue;
        };
        let stale = meta.file_type().is_file() && file::file_stat(&meta).mtime < before;
        if stale && std::fs::remove_file(&path).is_ok() {
            removed = removed.saturating_add(1);
        }
    }
    Ok(removed)
}

/// Creates the cookie `root/name` (mode 0600, never over an existing file, which is left alone:
/// `Io(AlreadyExists)`, and the caller takes the next name) and removes it: its events reach the
/// root's watch in order with every earlier change (ADR 0037), as the cookie's hint or folded
/// into a rescan already waiting (FSEvents' event on the root, for one). Only a cookie name,
/// directly in the root, is written.
///
/// None is written once the root's `.git` is gone (`NotFound`): the worktree is being deleted, and a
/// file made between a deleting tool's last listing and its `rmdir` fails the deletion with "Directory
/// not empty" (IDX-30). What is left of that is a `.git` deleted between this `lstat` and the
/// cookie's removal.
///
/// Pinned by: the `source_tree` contract's `cookie_follows_earlier_changes` and
/// `writes_no_cookie_without_a_git_entry` (`tests/contract.rs`).
fn write_cookie(root: &Path, name: &RelPath) -> Result<(), SourceTreeError> {
    use std::os::unix::fs::OpenOptionsExt as _;

    if !is_cookie(name) {
        return Err(SourceTreeError::Io(std::io::ErrorKind::InvalidInput));
    }
    let path = root.join(name.as_str());
    std::fs::symlink_metadata(root.join(".git")).map_err(|e| file::map_io(&e))?;
    let create = || {
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
    };
    // `create_new` refuses an existing name, link or not, with `AlreadyExists`.
    drop(create().map_err(|e| file::map_io(&e))?);
    std::fs::remove_file(&path).map_err(|e| file::map_io(&e))
}

/// The root, open: refused as [`root_dir`] refuses it.
fn open_root(root: &FileUri, config: &FsConfig) -> Result<Root, SourceTreeError> {
    Root::open(Path::new(root.path()), config).map_err(|error| match root_dir(root) {
        Err(refusal) => refusal,
        Ok(_) => file::map_io(&error),
    })
}

/// The root as a directory path, refused when it is missing or not a directory.
fn root_dir(root: &FileUri) -> Result<PathBuf, SourceTreeError> {
    let path = Path::new(root.path());
    match std::fs::metadata(path) {
        Ok(meta) if meta.is_dir() => Ok(path.to_path_buf()),
        Ok(_) => Err(SourceTreeError::RootNotADirectory),
        Err(error) => Err(match file::map_io(&error) {
            SourceTreeError::NotFound => SourceTreeError::RootNotFound,
            other => other,
        }),
    }
}
