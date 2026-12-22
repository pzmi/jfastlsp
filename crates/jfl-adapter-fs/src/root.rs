//! What is at a worktree's root ([`RootSeen`], IDX-30): which directory, on which mount, and whether
//! it holds a `.git`.
//!
//! **The mount, not the device.** With nothing at the path, only the mount of the nearest directory
//! above it can say whether the root was deleted or its filesystem is not mounted there now. A bind
//! mount has its source's device, so its unmounting would look like a deletion; a btrfs subvolume has
//! a device of its own, so its deletion would look like an unmounting. Linux names the mount of
//! any path (`statx`'s `STATX_MNT_ID`, 5.8); an older kernel, and macOS, which has no bind mounts,
//! give the device instead.
//!
//! Nothing is held open meanwhile: a descriptor on the root, which would tell a removed directory
//! for certain, would also keep its filesystem from being unmounted.
//!
//! Pinned by: the `source_tree` contract's `tells_a_root_from_the_next_at_its_path`
//! (`tests/contract.rs`), `tests/files.rs` (a root that cannot be reached, a link in its place) and,
//! for the unmounted cases, `crates/jfl-composition/tests/mounts.rs`.

use std::io;
use std::path::Path;

use jfl_application::source_tree::{MTime, SourceTreeError};
use jfl_application::{DirId, RootSeen};

use crate::file::map_io;

/// One path's `lstat`, as far as a root is told by it.
struct Seen {
    mount: u64,
    is_dir: bool,
    dir: DirId,
}

/// `path`'s `lstat`: `None` when nothing is there.
fn lstat(path: &Path) -> Result<Option<Seen>, SourceTreeError> {
    match seen(path) {
        Ok(seen) => Ok(Some(seen)),
        Err(error) => match map_io(&error) {
            SourceTreeError::NotFound => Ok(None),
            other => Err(other),
        },
    }
}

#[cfg(target_os = "linux")]
fn seen(path: &Path) -> io::Result<Seen> {
    use rustix::fs::{AtFlags, CWD, FileType, StatxFlags, makedev, statx};

    let asked = StatxFlags::TYPE | StatxFlags::INO | StatxFlags::BTIME | StatxFlags::MNT_ID;
    let stat = statx(CWD, path, AtFlags::SYMLINK_NOFOLLOW, asked)?;
    let filled = |flag: StatxFlags| stat.stx_mask & flag.bits() != 0;
    let dev = makedev(stat.stx_dev_major, stat.stx_dev_minor);
    Ok(Seen {
        mount: if filled(StatxFlags::MNT_ID) {
            stat.stx_mnt_id
        } else {
            dev
        },
        is_dir: FileType::from_raw_mode(stat.stx_mode.into()) == FileType::Directory,
        dir: DirId {
            dev,
            inode: stat.stx_ino,
            born: filled(StatxFlags::BTIME).then_some(MTime {
                secs: stat.stx_btime.tv_sec,
                nanos: stat.stx_btime.tv_nsec,
            }),
        },
    })
}

#[cfg(not(target_os = "linux"))]
fn seen(path: &Path) -> io::Result<Seen> {
    use std::os::unix::fs::MetadataExt;

    let meta = std::fs::symlink_metadata(path)?;
    let born = meta
        .created()
        .ok()
        .and_then(|at| at.duration_since(std::time::UNIX_EPOCH).ok());
    Ok(Seen {
        mount: meta.dev(),
        is_dir: meta.is_dir(),
        dir: DirId {
            dev: meta.dev(),
            inode: meta.ino(),
            born: born.and_then(|at| {
                Some(MTime {
                    secs: i64::try_from(at.as_secs()).ok()?,
                    nanos: at.subsec_nanos(),
                })
            }),
        },
    })
}

/// What is at `root` now, by `lstat`: the root is a canonical path, so a link there is not the
/// directory it named.
pub fn root_seen(root: &Path) -> Result<RootSeen, SourceTreeError> {
    let Some(at_root) = lstat(root)? else {
        // `/` always answers, so the loop ends at the latest there.
        for above in root.ancestors().skip(1) {
            if let Some(above) = lstat(above)? {
                return Ok(RootSeen {
                    mount: above.mount,
                    dir: None,
                    marked: false,
                });
            }
        }
        return Err(SourceTreeError::RootNotFound);
    };
    Ok(RootSeen {
        mount: at_root.mount,
        dir: at_root.is_dir.then_some(at_root.dir),
        marked: at_root.is_dir && lstat(&root.join(".git"))?.is_some(),
    })
}
