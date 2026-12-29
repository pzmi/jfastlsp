//! Bounded reads and stats of one file under a root.
//!
//! Neither goes through a symbolic link below the root, at the file itself or at any directory on
//! its path ([`crate::beneath`]): nothing is there, however the path was found (plan §11, IDX-39).
//! Both refuse anything but a regular file. A read opens the file with
//! `O_NONBLOCK` and checks the opened file's type before reading, so a FIFO, which would block an
//! ordinary open until a writer comes, is refused even when it replaces the file between a stat and
//! the open (a regular file ignores the flag).

use std::fs::Metadata;
use std::io::{self, Read};
use std::os::unix::fs::MetadataExt;
use std::path::Path;

use jfl_application::source_tree::{FileStat, Links, MTime, ReadBytes, SourceTreeError};
use jfl_domain::RelPath;
use memchr::memmem;
use rustix::fs::{FileType, Mode, OFlags, Stat};
use rustix::io::Errno;

use crate::FsConfig;
use crate::beneath::{READ, Root};

/// Maps an I/O error to the port's error. A missing component or a component that is a file is
/// `NotFound`: either way nothing is at the path.
#[must_use]
pub fn map_io(error: &io::Error) -> SourceTreeError {
    match error.kind() {
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory => SourceTreeError::NotFound,
        io::ErrorKind::PermissionDenied => SourceTreeError::PermissionDenied,
        other => SourceTreeError::Io(other),
    }
}

/// The port's stat of a metadata record.
#[must_use]
pub fn file_stat(meta: &Metadata) -> FileStat {
    FileStat {
        size: meta.size(),
        mtime: MTime {
            secs: meta.mtime(),
            nanos: u32::try_from(meta.mtime_nsec()).unwrap_or(0),
        },
        inode: meta.ino(),
        ctime: MTime {
            secs: meta.ctime(),
            nanos: u32::try_from(meta.ctime_nsec()).unwrap_or(0),
        },
        links: meta.nlink(),
    }
}

/// [`file_stat`] of a stat taken below an open directory, whose fields' types differ by platform.
pub fn below_stat(stat: &Stat) -> FileStat {
    let unsigned = |n: i128| u64::try_from(n).unwrap_or(0);
    let time = |secs: i128, nanos: i128| MTime {
        secs: i64::try_from(secs).unwrap_or(0),
        nanos: u32::try_from(nanos).unwrap_or(0),
    };
    FileStat {
        size: unsigned(stat.st_size.into()),
        mtime: time(stat.st_mtime.into(), stat.st_mtime_nsec.into()),
        inode: unsigned(stat.st_ino.into()),
        ctime: time(stat.st_ctime.into(), stat.st_ctime_nsec.into()),
        links: unsigned(stat.st_nlink.into()),
    }
}

/// Stats whatever is at each of `root/paths`, in order: `None` when nothing is, as `links` has it.
///
/// Pinned by the `source_tree` contract suite (`stats_a_batch`, `reaches_nothing_through_a_link`).
pub fn stat_any(
    root: &Path,
    paths: &[RelPath],
    links: Links,
    config: &FsConfig,
) -> Vec<Result<Option<FileStat>, SourceTreeError>> {
    let root = match Root::open(root, config) {
        Ok(root) => root,
        Err(error) => return vec![nothing(&error); paths.len()],
    };
    paths
        .iter()
        .map(|path| match root.stat(path.as_str()) {
            Ok(stat) if links == Links::Refuse && is(&stat, FileType::Symlink) => Ok(None),
            Ok(stat) => Ok(Some(below_stat(&stat))),
            Err(error) => nothing(&error),
        })
        .collect()
}

/// A failed stat: nothing there, or it could not be told.
fn nothing(error: &io::Error) -> Result<Option<FileStat>, SourceTreeError> {
    match map_io(error) {
        SourceTreeError::NotFound => Ok(None),
        error => Err(error),
    }
}

fn is(stat: &Stat, kind: FileType) -> bool {
    FileType::from_raw_mode(stat.st_mode) == kind
}

/// Refuses what is not a regular file.
pub fn regular(meta: &Metadata) -> Result<(), SourceTreeError> {
    if meta.is_file() {
        Ok(())
    } else {
        Err(SourceTreeError::NotAFile)
    }
}

/// Stats the regular file `path` below `root`.
///
/// Pinned by the `source_tree` contract suite (`stat_reflects_writes`,
/// `reaches_nothing_through_a_link`) and `tests/files.rs`.
pub fn stat(root: &Root, path: &RelPath) -> Result<FileStat, SourceTreeError> {
    let stat = root.stat(path.as_str()).map_err(|e| map_io(&e))?;
    if is(&stat, FileType::RegularFile) {
        Ok(below_stat(&stat))
    } else if is(&stat, FileType::Symlink) {
        Err(SourceTreeError::NotFound)
    } else {
        Err(SourceTreeError::NotAFile)
    }
}

/// Reads at most `limit` bytes of the file `name` in each directory above `root`, the nearest first: `None` for one
/// that is there and is a link, is no regular file, is longer, or cannot be read. A directory where nothing is
/// gives nothing.
///
/// A refusal of permission is about the file, not about a directory: to look a name up in one takes the right to search it, and
/// the path to the root goes through each of them, so who can reach the root can tell that no file is there, in a
/// directory it may not list too. What refuses is then there, and a build of another user may read it: `None`.
///
/// Pinned by the `source_tree` contract suite (`reads_what_is_above_the_root`),
/// `tests/files.rs::should_tell_a_file_it_may_not_read_from_none_when_it_looks_above_the_root` and
/// `tests/files.rs::should_not_block_or_follow_when_what_is_above_the_root_is_no_plain_file`.
#[must_use]
pub fn read_above(root: &Path, name: &str, limit: usize) -> Vec<Option<Vec<u8>>> {
    let one = |dir: &Path| {
        let flags = READ.union(OFlags::NOFOLLOW);
        let file = match rustix::fs::open(dir.join(name), flags, Mode::empty()) {
            Ok(file) => std::fs::File::from(file),
            Err(Errno::NOENT | Errno::NOTDIR) => return None,
            Err(_) => return Some(None),
        };
        if !file.metadata().is_ok_and(|meta| meta.is_file()) {
            return Some(None);
        }
        let mut bytes = Vec::new();
        let most = u64::try_from(limit).unwrap_or(u64::MAX).saturating_add(1);
        let read = file.take(most).read_to_end(&mut bytes);
        Some((read.is_ok() && bytes.len() <= limit).then_some(bytes))
    };
    root.ancestors().skip(1).filter_map(one).collect()
}

/// Starts the kernel reading the first `limit` bytes of each regular file `root/path` into the
/// page cache (`posix_fadvise(WILLNEED)` over that range, which queues the reads and returns
/// before they finish), so a later [`read`] of at most `limit` bytes finds its pages there or on
/// their way rather than waiting on the disk alone. The bound is ours, not the kernel's: nothing
/// past what a read would take is asked for.
/// Opened as [`read`] opens (non-blocking, so a FIFO cannot block it) and closed at once;
/// anything that is not a regular file, or cannot be opened, is passed over. Elsewhere than
/// Linux it does nothing.
///
/// Pinned by the `source_tree` contract suite (`prefetch_is_only_a_hint`) and
/// `tests/files.rs::should_pass_over_a_fifo_without_blocking_when_it_is_prefetched`.
pub fn prefetch(root: &Root, paths: &[RelPath], limit: usize) {
    #[cfg(target_os = "linux")]
    for path in paths {
        let Ok(file) = root.file(path.as_str()) else {
            continue;
        };
        let length = core::num::NonZeroU64::new(u64::try_from(limit).unwrap_or(u64::MAX));
        if length.is_some() && file.metadata().is_ok_and(|meta| meta.is_file()) {
            let _ = rustix::fs::fadvise(&file, 0, length, rustix::fs::Advice::WillNeed);
        }
    }
    #[cfg(not(target_os = "linux"))]
    let _ = (root, paths, limit);
}

/// [`SourceTree::may_write`](jfl_application::SourceTree::may_write) of `path`: `name`, or a Unicode
/// escape, found in its bytes.
///
/// Pinned by: the `source_tree` contract's `misses_no_file_that_may_write_a_name` (`tests/contract.rs`).
pub fn may_write(root: &Root, path: &RelPath, name: &memmem::Finder<'_>, limit: usize) -> bool {
    let Ok(ReadBytes { bytes, truncated }) = read(root, path, limit) else {
        return true;
    };
    // Letters beyond ASCII are not told apart here: next to one, the name may be a word of its own.
    let inside =
        |at: Option<&u8>| at.is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'$'));
    let word = |at: usize| {
        let before = at.checked_sub(1).and_then(|i| bytes.get(i));
        let after = at.checked_add(name.needle().len());
        !inside(before) && !inside(after.and_then(|i| bytes.get(i)))
    };
    truncated || name.find_iter(&bytes).any(word) || memmem::find(&bytes, b"\\u").is_some()
}

/// Reads at most `limit` bytes of the regular file `root/path`. The buffer grows to the smaller
/// of the file's size and the limit, never to a size the caller did not allow.
///
/// Pinned by the `source_tree` contract suite (`read_bounded`, `read_refuses_what_is_not_a_file`,
/// `reaches_nothing_through_a_link`) and `tests/files.rs` (a FIFO).
pub fn read(root: &Root, path: &RelPath, limit: usize) -> Result<ReadBytes, SourceTreeError> {
    let file = root.file(path.as_str()).map_err(|e| map_io(&e))?;
    let meta = file.metadata().map_err(|e| map_io(&e))?;
    regular(&meta)?;
    let limit_bytes = u64::try_from(limit).unwrap_or(u64::MAX);
    let expected = usize::try_from(meta.len().min(limit_bytes)).unwrap_or(limit);
    let mut bytes = Vec::with_capacity(expected);
    file.take(limit_bytes.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|e| map_io(&e))?;
    let truncated = bytes.len() > limit;
    bytes.truncate(limit);
    Ok(ReadBytes { bytes, truncated })
}
