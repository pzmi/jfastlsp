//! What is at a view's root, and whether the view is still of it (IDX-30; plan §4.1, §4.2; the
//! `turnView` of `formal/views.qnt`). A view is of the directory it was opened on, not of its path:
//! agents delete worktrees and make others at the same paths, and one may be moved away and another
//! put in its place.
//!
//! **Gone is proven, never assumed.** A path with nothing at it is a deleted worktree only when the
//! filesystem the root was on is still mounted there; under an unmounted one, or one mounted over
//! it, the worktree is only out of sight. So [`RootSeen`] holds the mount beside the directory, and
//! what could not be asked (permissions, an I/O error, no answer) is no [`RootSeen`] at all.
//!
//! **Neither an inode nor a path names a directory**: ext4 gives the inode of a directory just
//! removed to the next one made, so the birth time is compared too where the filesystem keeps one.

use crate::source_tree::MTime;

/// The directory at a path, told apart from every other that was or will be there.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct DirId {
    /// Its device.
    pub dev: u64,
    /// Its inode.
    pub inode: u64,
    /// When it was made; `None` when the filesystem does not say.
    pub born: Option<MTime>,
}

/// What is at a worktree's root ([`crate::SourceTree::root_seen`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RootSeen {
    /// The mount the root is on or, with nothing at the path, the mount of the nearest directory
    /// above it.
    pub mount: u64,
    /// The directory there (a link is none).
    pub dir: Option<DirId>,
    /// Whether it holds a `.git` of any kind: without one it is no worktree's root.
    pub marked: bool,
}

/// What became of the root a view was opened on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootFate {
    /// The same directory is there.
    Same,
    /// It is a worktree's root there no more: deleted, moved away, replaced, or its `.git` gone.
    Gone,
    /// Another filesystem shows a worktree at the path: a lost watch, as any mount under a view is
    /// (IDX-22), and the view goes on.
    Remounted,
    /// Its filesystem is not there to say.
    OutOfSight,
}

impl RootSeen {
    /// What became of the root seen as `self` when the view opened, now that `now` is seen.
    ///
    /// Pinned by: `root::tests::should_call_a_root_gone_only_when_its_filesystem_is_still_there`.
    #[must_use]
    pub fn fate(&self, now: &Self) -> RootFate {
        let same_dir = match (self.dir, now.dir) {
            (Some(was), Some(is)) => {
                (was.dev, was.inode) == (is.dev, is.inode)
                    && (was.born == is.born || was.born.is_none() || is.born.is_none())
            }
            _ => false,
        };
        match (same_dir, self.mount == now.mount, now.marked) {
            (true, true, true) => RootFate::Same,
            (true, _, false) | (false, true, _) => RootFate::Gone,
            (_, false, true) => RootFate::Remounted,
            (false, false, false) => RootFate::OutOfSight,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn seen(mount: u64, inode: u64, born: Option<i64>) -> RootSeen {
        RootSeen {
            mount,
            dir: Some(DirId {
                dev: 1,
                inode,
                born: born.map(|secs| MTime { secs, nanos: 0 }),
            }),
            marked: true,
        }
    }

    #[test]
    fn should_call_a_root_gone_only_when_its_filesystem_is_still_there() {
        // given
        let was = seen(7, 100, Some(5));
        let nothing = |mount| RootSeen {
            mount,
            dir: None,
            marked: false,
        };
        let unmarked = |seen| RootSeen {
            marked: false,
            ..seen
        };
        let cases = [
            ("unchanged", was, RootFate::Same),
            ("deleted", nothing(7), RootFate::Gone),
            ("replaced", seen(7, 101, Some(9)), RootFate::Gone),
            (
                "made again in its inode",
                seen(7, 100, Some(9)),
                RootFate::Gone,
            ),
            ("its .git removed", unmarked(was), RootFate::Gone),
            (
                "unmounted, nothing beneath",
                nothing(3),
                RootFate::OutOfSight,
            ),
            (
                "unmounted, the mount point beneath",
                unmarked(seen(3, 2, Some(1))),
                RootFate::OutOfSight,
            ),
            ("mounted again", seen(8, 100, Some(5)), RootFate::Remounted),
            (
                "another worktree mounted there",
                seen(8, 2, Some(1)),
                RootFate::Remounted,
            ),
            ("no birth time kept", seen(7, 100, None), RootFate::Same),
        ];

        for (case, now, want) in cases {
            // when
            let fate = was.fate(&now);
            // then
            assert_eq!(fate, want, "{case}");
        }
    }
}
