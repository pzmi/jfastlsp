//! The mount table a watch checks before it hands out a hint (IDX-22; plan §4.3).
//!
//! inotify has no mount event, and a watch on a directory stays on that directory when a
//! filesystem is mounted over it: the new filesystem's files are hidden from every watch, and
//! edits inside it raise nothing. Linux reports a change of the process's mount table only on a
//! descriptor of `/proc/self/mountinfo`, which `poll(2)` wakes with `POLLPRI` (and `POLLERR`)
//! once per change since the descriptor's last poll (proc(5), "/proc/pid/mountinfo"). So each
//! Linux watch holds one such descriptor, opened before its first `inotify_add_watch`, with the
//! mounts that bear on its root as it read them then: every mount whose mount point is the root,
//! below it or above it (a mount over an ancestor hides the whole tree).
//!
//! [`MountTable::signalled`] polls the descriptor with a zero timeout and reads nothing; only when
//! the kernel says the table changed is the table read again ([`read_bearing`], a fresh open, at
//! most [`MAX_TABLE`]) and compared ([`MountTable::commit`]), so a mount namespace change outside
//! every view costs one read of the table per open view and nothing else. `FsWatch::next` reads it
//! on the watch's blocking pool; `FsWatch::try_next` reads it inline, as it runs `settle`, and the
//! daemon calls `try_next` on its runtime thread, so there the read runs on that thread, only on
//! a signal (IDX-28 moves it off). The watch polls after it takes each hint and before it hands it out (`watch::FsWatch`):
//! the check is atomic with the take, as the views model's `deliver` is (it waits for
//! `mountNoticed`), so a cookie written after a mount is never handed out before the mount is a
//! lost watch, whatever thread wrote the cookie. When the mounts bearing on the root changed, the
//! taken hint is handed out as a `Rescan` holding `WatcherError(Other)`, a lost watch: the view
//! service re-watches (a new descriptor, the table read afresh) and rescans, and its listing
//! records the mounted filesystem as `UnlistedReason::OtherFilesystem`, so no answer over it is
//! complete.
//!
//! Anything this cannot read is a change, never quiet: a poll or a read that fails, or a table
//! larger than [`MAX_TABLE`], is a change (the next watch then fails to open and the view stays
//! unwatched), and `open` refuses the watch.
//!
//! Not measured: the cost of the poll per hint (one syscall), and the read and parse of a
//! container host's table (thousands of mounts); `just bench-fs` measures the watch's start on a
//! sandbox's table of a few dozen.
//!
//! Rejected alternatives: a periodic `statfs` or `st_dev` probe of every watched directory (no
//! sync point: a probe cannot say a mount happened before a cookie, so it cannot certify a view,
//! and it costs one call per directory); `notify`, which has no mount watch; a thread of our own
//! blocked in `poll` (the crate holds no `spawn` grant, fnd §2.4, and the check at each hint is
//! the order the model needs); checking before the take (a mount and a cookie between the check
//! and the take would hand the cookie out first).
//!
//! Pinned by: `mounts::tests` (the parse, the escapes, which mounts bear on a root) and
//! `crates/jfl-composition/tests/mounts.rs` (a mount under the root, over an ancestor, or an
//! unmount, is a lost watch handed out before a later write, one beside it is not; a tmpfs
//! mounted inside a watched view, and the unmount, re-watch, remount sequence; they mount, so
//! they need root or a user namespace: `just mount-tests`).

use std::ffi::OsStr;
use std::fs::File;
use std::io::{self, Read};
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use rustix::event::{PollFd, PollFlags, Timespec};

/// The process's mount table.
const MOUNTINFO: &str = "/proc/self/mountinfo";

/// How many times a poll interrupted by a signal is tried again before it counts as a change.
const POLL_ATTEMPTS: usize = 3;

/// The largest table read: about a hundred thousand mounts. A larger one is not read, and counts
/// as a change (or, at a watch's start, refuses the watch).
pub const MAX_TABLE: u64 = 16 << 20;

/// One mount, as far as it bears on a root: its id, its parent's, its device, the root of the
/// mount within its filesystem and its mount point (the first five fields of a mountinfo line).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Mount {
    /// The mount id.
    pub id: u64,
    /// The parent mount's id.
    pub parent: u64,
    /// `major:minor`.
    pub device: String,
    /// The directory of the filesystem mounted, unescaped.
    pub source_root: PathBuf,
    /// Where it is mounted, unescaped.
    pub point: PathBuf,
}

/// Why a mount table could not be read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TableError {
    /// Larger than [`MAX_TABLE`].
    TooLarge,
    /// A line without the five fields, or a number that is not one.
    Malformed,
}

/// Decodes mountinfo's octal escapes (`\040` a space, `\011` a tab, `\012` a newline, `\134` a
/// backslash; proc(5)). A backslash not followed by three octal digits is malformed.
fn unescape(field: &[u8]) -> Result<Vec<u8>, TableError> {
    let mut out = Vec::with_capacity(field.len());
    let mut rest = field;
    while let Some((&byte, tail)) = rest.split_first() {
        if byte != b'\\' {
            out.push(byte);
            rest = tail;
            continue;
        }
        let Some((digits, after)) = tail.split_at_checked(3) else {
            return Err(TableError::Malformed);
        };
        let mut value: u32 = 0;
        for &d in digits {
            value = char::from(d)
                .to_digit(8)
                .and_then(|digit| value.checked_mul(8)?.checked_add(digit))
                .ok_or(TableError::Malformed)?;
        }
        out.push(u8::try_from(value).map_err(|_| TableError::Malformed)?);
        rest = after;
    }
    Ok(out)
}

fn number(field: &[u8]) -> Result<u64, TableError> {
    std::str::from_utf8(field)
        .ok()
        .and_then(|s| s.parse().ok())
        .ok_or(TableError::Malformed)
}

/// Parses a mountinfo table into its mounts, in its order.
///
/// # Errors
///
/// [`TableError::Malformed`] when a non-empty line lacks one of the five fields or holds a bad
/// number or escape.
pub fn parse(table: &[u8]) -> Result<Vec<Mount>, TableError> {
    let mut mounts = Vec::new();
    for line in table.split(|&b| b == b'\n') {
        if line.is_empty() {
            continue;
        }
        let mut fields = line.split(|&b| b == b' ');
        let mut next = || fields.next().ok_or(TableError::Malformed);
        let id = number(next()?)?;
        let parent = number(next()?)?;
        let device = String::from_utf8(next()?.to_vec()).map_err(|_| TableError::Malformed)?;
        let source_root = PathBuf::from(OsStr::from_bytes(&unescape(next()?)?));
        let point = PathBuf::from(OsStr::from_bytes(&unescape(next()?)?));
        mounts.push(Mount {
            id,
            parent,
            device,
            source_root,
            point,
        });
    }
    Ok(mounts)
}

/// The mounts that bear on `root` (a canonical path): those mounted at it, below it or above it,
/// sorted. A mount elsewhere changes nothing the root's watch sees.
#[must_use]
pub fn bearing_on(mounts: Vec<Mount>, root: &Path) -> Vec<Mount> {
    let mut bearing: Vec<Mount> = mounts
        .into_iter()
        .filter(|m| m.point.starts_with(root) || root.starts_with(&m.point))
        .collect();
    bearing.sort();
    bearing
}

/// A watch's descriptor of the mount table, polled for the kernel's change signal, and the
/// mounts bearing on its root as last read. The read itself opens the table afresh
/// ([`read_bearing`]), so it can run on a blocking pool while the descriptor stays with the watch:
/// the change signal is per open file, and a read after the poll sees the table at least as new
/// as the signal.
#[derive(Debug)]
pub struct MountTable {
    file: File,
    root: Arc<PathBuf>,
    seen: Vec<Mount>,
}

fn read_table(file: &mut File) -> io::Result<Vec<u8>> {
    let mut table = Vec::new();
    file.by_ref()
        .take(MAX_TABLE.saturating_add(1))
        .read_to_end(&mut table)?;
    if u64::try_from(table.len()).unwrap_or(u64::MAX) > MAX_TABLE {
        return Err(io::Error::other("the mount table is too large"));
    }
    Ok(table)
}

/// Reads the process's mount table afresh and keeps the mounts bearing on `root`: a blocking
/// read of up to [`MAX_TABLE`] bytes and its parse, so a watch runs it on its blocking pool.
///
/// # Errors
///
/// The table cannot be opened or read, is larger than [`MAX_TABLE`] or is malformed.
pub fn read_bearing(root: &Path) -> io::Result<Vec<Mount>> {
    let table = read_table(&mut File::open(MOUNTINFO)?)?;
    let mounts = parse(&table).map_err(|_| io::Error::other("a malformed mount table"))?;
    Ok(bearing_on(mounts, root))
}

impl MountTable {
    /// Opens the process's mount table for `root` (canonical) and reads the mounts bearing on it.
    /// Call it before the watch adds its first watch, so a mount after the read is a change.
    ///
    /// # Errors
    ///
    /// The table cannot be opened, read or parsed: the watch must be refused, since a mount inside
    /// the view could not be seen.
    pub fn open(root: &Path) -> io::Result<Self> {
        // The descriptor first: a mount between its open and the read is in what the read sees.
        let file = File::open(MOUNTINFO)?;
        let seen = read_bearing(root)?;
        Ok(Self {
            file,
            root: Arc::new(root.to_path_buf()),
            seen,
        })
    }

    /// The root the table is read for, to hand to [`read_bearing`] on another thread.
    #[must_use]
    pub fn root(&self) -> Arc<PathBuf> {
        Arc::clone(&self.root)
    }

    /// Whether the kernel says the table changed since the last poll: `poll(2)` with a zero
    /// timeout, so it never waits; it reads nothing. A failed poll counts as a signal.
    #[must_use]
    pub fn signalled(&self) -> bool {
        let mut polls = [PollFd::new(&self.file, PollFlags::PRI)];
        let now = Timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        for _ in 0..POLL_ATTEMPTS {
            match rustix::event::poll(&mut polls, Some(&now)) {
                Ok(0) => return false,
                Ok(_) => {
                    return polls
                        .iter()
                        .any(|p| p.revents().intersects(PollFlags::PRI | PollFlags::ERR));
                }
                Err(rustix::io::Errno::INTR) => {}
                Err(_) => return true,
            }
        }
        true
    }

    /// Takes a [`read_bearing`] made after a signal: whether the mounts bearing on the root
    /// changed since the last one taken. A failed read is a change.
    pub fn commit(&mut self, read: io::Result<Vec<Mount>>) -> bool {
        match read {
            Ok(now) if now == self.seen => false,
            Ok(now) => {
                self.seen = now;
                true
            }
            Err(_) => true,
        }
    }

    /// [`signalled`](Self::signalled), then, on a signal, the read on this thread and its
    /// [`commit`](Self::commit): a blocking read when signalled, so the caller decides whose
    /// thread pays for it.
    pub fn changed(&mut self) -> bool {
        self.signalled() && self.commit(read_bearing(&self.root))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE: &[u8] = b"\
22 1 0:21 / / rw,relatime shared:1 - ext4 /dev/vda rw
36 22 0:30 / /w/m/mnt rw shared:9 - tmpfs tmpfs rw
37 22 0:31 /sub /w/other rw - tmpfs tmpfs rw
38 22 0:32 / /w/m\\040b/x rw - tmpfs tmpfs rw
39 22 0:33 / /w rw - tmpfs tmpfs rw
";

    fn points(mounts: &[Mount]) -> Vec<&str> {
        mounts
            .iter()
            .map(|m| m.point.to_str().unwrap_or("?"))
            .collect()
    }

    #[test]
    fn should_read_the_first_five_fields_when_a_table_is_parsed() {
        // given: five mounts, the third a subdirectory of its filesystem
        let table = TABLE;

        // when
        let mounts = parse(table).unwrap();

        // then
        assert_eq!(mounts.len(), 5);
        assert_eq!(
            mounts.get(2),
            Some(&Mount {
                id: 37,
                parent: 22,
                device: "0:31".to_owned(),
                source_root: PathBuf::from("/sub"),
                point: PathBuf::from("/w/other"),
            })
        );
    }

    #[test]
    fn should_decode_octal_escapes_when_a_mount_point_has_a_space() {
        // given: a mount point with `\040`, and a field with a backslash and a tab
        let table = TABLE;
        let field = b"a\\134b\\011";

        // when
        let mounts = parse(table).unwrap();
        let unescaped = unescape(field);

        // then
        assert_eq!(
            mounts.get(3).map(|m| m.point.clone()),
            Some(PathBuf::from("/w/m b/x"))
        );
        assert_eq!(unescaped, Ok(b"a\\b\t".to_vec()));
    }

    #[test]
    fn should_refuse_the_table_when_a_line_or_an_escape_is_malformed() {
        // given: a missing field, a bad number, a short escape, a non-octal one, one past a byte
        let malformed: [&[u8]; 5] = [
            b"22 1 0:21 /\n",
            b"x 1 0:21 / /\n",
            b"22 1 0:21 / /a\\04\n",
            b"22 1 0:21 / /a\\089\n",
            b"22 1 0:21 / /a\\777\n",
        ];

        // when
        let parsed: Vec<_> = malformed.iter().map(|table| parse(table)).collect();

        // then: each refused; an empty table is no mounts, not malformed
        assert_eq!(parsed, vec![Err(TableError::Malformed); 5]);
        assert_eq!(parse(b""), Ok(Vec::new()));
    }

    #[test]
    fn should_keep_the_mounts_at_below_and_above_the_root_when_they_bear_on_it() {
        // given
        let mounts = parse(TABLE).unwrap();

        // when
        let bearing = bearing_on(mounts, Path::new("/w/m"));

        // then: `/w/m b/x` and `/w/other` are beside the root, never under it
        assert_eq!(
            points(&bearing),
            ["/", "/w/m/mnt", "/w"],
            "sorted by mount id"
        );
    }

    #[test]
    fn should_see_no_change_when_the_table_is_read_twice_unchanged() {
        // given: the sandbox's own table (Linux always has one)
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .canonicalize()
            .unwrap();
        let mut table = MountTable::open(&root).unwrap();

        // when
        let first = table.changed();
        let second = table.changed();

        // then
        assert!(!first);
        assert!(!second);
        assert!(!table.seen.is_empty(), "`/` bears on every root");
    }
}
