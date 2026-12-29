//! Paths below a root, opened and stat'ed with no symbolic link on the way (plan §11, IDX-39).
//!
//! A `RelPath` cannot name anything above its root, but a link at any of its components can lead
//! there. So every read and stat of a view's file goes through [`Root`], which refuses a link
//! wherever it is in the call that opens the path: there is no check for a change to race with, and
//! a directory replaced by a link a moment before the open is refused like one that always was.
//!
//! - Linux: `openat2(2)` with `RESOLVE_NO_SYMLINKS`. Where the call is refused (a sandbox's
//!   `seccomp` profile, a tracer that does not know it) the path is walked by hand, each component
//!   opened below the one before it and none through a link: the same answer for more calls (about
//!   10 µs for a path nine deep, against 2). The call is asked first every time.
//! - macOS 11 or later: `O_NOFOLLOW_ANY`. An older kernel does not know the flag; arm64, the one
//!   macOS platform supported (ADR 0006), starts at 11.
//! - Elsewhere: the walk by hand.
//!
//! The root itself may be spelled through a link: only what is below it is held to the rule. A
//! refused link is `NotFound`: nothing of the root's tree is at that path.

use std::fs::File;
use std::io;
use std::os::fd::OwnedFd;
use std::path::Path;

use rustix::fs::{AtFlags, Mode, OFlags, Stat};
use rustix::io::Errno;

use crate::FsConfig;

/// How a file is opened to be read: a FIFO never blocks the open.
pub const READ: OFlags = OFlags::RDONLY
    .union(OFlags::NONBLOCK)
    .union(OFlags::CLOEXEC);

/// How a directory is opened to look a name up in it. On Linux no right to read it is needed;
/// elsewhere a stat below one that may be searched and not read fails, and the answer is incomplete.
#[cfg(target_os = "linux")]
const DIR: OFlags = OFlags::PATH.union(OFlags::DIRECTORY).union(OFlags::CLOEXEC);
#[cfg(not(target_os = "linux"))]
const DIR: OFlags = OFlags::RDONLY
    .union(OFlags::DIRECTORY)
    .union(OFlags::CLOEXEC);

/// A link refused is nothing there.
fn refused(error: Errno) -> io::Error {
    match error {
        Errno::LOOP => io::ErrorKind::NotFound.into(),
        error => error.into(),
    }
}

/// An open root directory, which paths are looked up from.
#[derive(Debug)]
pub struct Root {
    dir: OwnedFd,
    #[cfg(target_os = "linux")]
    openat2_refused: Option<Errno>,
}

impl Root {
    /// Opens the directory `root`; a link on the way to it is followed.
    pub fn open(root: &Path, config: &FsConfig) -> io::Result<Self> {
        #[cfg(not(target_os = "linux"))]
        let _ = config;
        Ok(Self {
            dir: rustix::fs::open(root, DIR, Mode::empty())?,
            #[cfg(target_os = "linux")]
            openat2_refused: config.openat2_refused,
        })
    }

    /// Opens what is at `path` to read it, whatever its type.
    ///
    /// Pinned by the `source_tree` contract suite (`reaches_nothing_through_a_link`).
    pub fn file(&self, path: &str) -> io::Result<File> {
        self.open_below(path, READ).map(File::from).map_err(refused)
    }

    /// Opens the directory at `path` to list it; the root itself for an empty one.
    ///
    /// Pinned by the `library_files` contract suite (`follows_no_link_below_the_root`).
    pub fn directory(&self, path: &str) -> io::Result<OwnedFd> {
        let flags = READ.union(OFlags::DIRECTORY);
        let path = if path.is_empty() { "." } else { path };
        self.open_below(path, flags).map_err(refused)
    }

    /// Stats what is at `path`: a link there is stat'ed itself, one on the way is refused.
    ///
    /// Pinned by the `source_tree` contract suite (`stats_a_batch`,
    /// `reaches_nothing_through_a_link`).
    pub fn stat(&self, path: &str) -> io::Result<Stat> {
        let (dir, name) = match path.rsplit_once('/') {
            Some((dir, name)) => (Some(self.open_below(dir, DIR).map_err(refused)?), name),
            None => (None, path),
        };
        let dir = dir.as_ref().unwrap_or(&self.dir);
        Ok(rustix::fs::statat(dir, name, AtFlags::SYMLINK_NOFOLLOW)?)
    }

    /// Pinned by: `tests/contract.rs::should_pass_the_source_tree_contract_when_openat2_is_refused`.
    #[cfg(target_os = "linux")]
    fn open_below(&self, path: &str, flags: OFlags) -> rustix::io::Result<OwnedFd> {
        let links = rustix::fs::ResolveFlags::NO_SYMLINKS;
        let opened = match self.openat2_refused {
            Some(error) => Err(error),
            None => rustix::fs::openat2(&self.dir, path, flags, Mode::empty(), links),
        };
        match opened {
            Err(Errno::NOSYS | Errno::PERM) => self.walk(path, flags),
            opened => opened,
        }
    }

    #[cfg(target_os = "macos")]
    fn open_below(&self, path: &str, flags: OFlags) -> rustix::io::Result<OwnedFd> {
        let flags = flags.union(OFlags::NOFOLLOW_ANY);
        rustix::fs::openat(&self.dir, path, flags, Mode::empty())
    }

    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    fn open_below(&self, path: &str, flags: OFlags) -> rustix::io::Result<OwnedFd> {
        self.walk(path, flags)
    }

    /// Opens `path` one component at a time, each one refused when it is a link.
    #[cfg(not(target_os = "macos"))]
    fn walk(&self, path: &str, flags: OFlags) -> rustix::io::Result<OwnedFd> {
        let mut at: Option<OwnedFd> = None;
        let mut rest = path;
        while let Some((name, below)) = rest.split_once('/') {
            let dir = at.as_ref().unwrap_or(&self.dir);
            let next = rustix::fs::openat(dir, name, DIR.union(OFlags::NOFOLLOW), Mode::empty())?;
            at = Some(next);
            rest = below;
        }
        let dir = at.as_ref().unwrap_or(&self.dir);
        rustix::fs::openat(dir, rest, flags.union(OFlags::NOFOLLOW), Mode::empty())
    }
}
