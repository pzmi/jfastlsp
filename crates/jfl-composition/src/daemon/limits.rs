//! The daemon's process resource limits, set once at its start, before [`super::run::run`] opens
//! anything (plan §5.9, §6.5; fnd §2.4's `rlimit` grant, which only this module uses, by review).
//!
//! **macOS.** `notify` 9 gives a process `floor(soft RLIMIT_NOFILE / 12)` FSEvents stream roots,
//! one per watched view, and reads the soft limit again at every watch; at macOS's default soft
//! limit of 256 that is 21 roots, shared by every view of every repository the one daemon serves,
//! and the daemon's own descriptors (stores, sockets) come out of the same 256. A view past the
//! budget opens unwatched and is never complete. So the daemon raises its soft limit to
//! `min(hard, OPEN_MAX)` (macOS refuses a soft `RLIMIT_NOFILE` above `OPEN_MAX`, even under an
//! unlimited hard limit: `setrlimit(2)`'s compatibility note), about 853 roots (unproven until `macos.yml` runs
//! `tests/daemon.rs`'s macOS test). XNU also refuses
//! (`EINVAL`) a value above `kern.maxfilesperproc`, which no safe binding reads (rustix has no
//! `sysctl`, and `sysctlbyname` through `libc` is `unsafe`), so an `EINVAL` halves the value and
//! tries again while it still raises the limit: at most five more calls from `OPEN_MAX`.
//! Pinned by `tests::should_halve_the_value_when_the_kernel_refuses_it_as_too_large`.
//!
//! **Elsewhere** nothing changes: Linux's inotify is one descriptor per watcher, whatever the
//! number of views.
//!
//! A refusal never stops the daemon: it goes on at the old limit, and its views past the budget
//! stay honest (`NotWatched`, never complete). [`raise_at_start`] writes the refusal to the
//! daemon's log (its stderr) itself, from this library, as a fixed `snake_case` event with the
//! limits in fields (fnd §5; no tracing subscriber is installed yet). Unlike
//! [`super::run::Warning`], which `run` returns for its caller to write, it is not handed back:
//! it happens before `run` starts, and both binaries that serve call this. Pinned by
//! `tests::should_keep_the_old_limit_and_name_the_errno_when_the_kernel_refuses`.
//!
//! **Children inherit the raised soft limit.** `jfl-process` neither restores nor changes it: a
//! restore would have to run between `fork` and `exec` (`CommandExt::pre_exec`, which is `unsafe`,
//! and `unsafe_code` is forbidden), or after the child's start (`prlimit(2)`, Linux only, racing
//! the child's own opens), and `posix_spawn` has no resource-limit attribute. The children lose
//! nothing by it: git and `javac` open few descriptors and use `poll` rather than `select` (the
//! `FD_SETSIZE` concern a higher limit raises), and the JVMs raise their own limit anyway
//! (`-XX:+MaxFDLimit`, on by default on macOS). Pinned by
//! `tests/limits.rs::should_give_a_child_the_parent_s_soft_limit_when_jfl_process_starts_it`.

/// macOS's `OPEN_MAX` (`<sys/syslimits.h>`): the highest soft `RLIMIT_NOFILE` `setrlimit(2)`
/// accepts there.
pub const OPEN_MAX: u64 = 10240;

/// What the start did to the soft `RLIMIT_NOFILE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OpenFiles {
    /// Left as it was: not macOS, or the soft limit (`None`: unlimited) is at the target already.
    Kept {
        /// The soft limit.
        soft: Option<u64>,
    },
    /// Raised.
    Raised {
        /// The soft limit before.
        from: u64,
        /// The soft limit now.
        to: u64,
    },
    /// Refused by the kernel: the daemon goes on at `soft`.
    NotRaised {
        /// The refusal's errno.
        errno: i32,
        /// The soft limit, unchanged.
        soft: u64,
        /// The hard limit (`None`: unlimited).
        hard: Option<u64>,
        /// The last value asked for.
        tried: u64,
    },
}

impl OpenFiles {
    /// The WARN line for the daemon's log, when the limit could not be raised: the event's fixed
    /// name, then its fields.
    #[must_use]
    pub fn warning(&self) -> Option<String> {
        match *self {
            Self::NotRaised {
                errno,
                soft,
                hard,
                tried,
            } => {
                let hard = hard.map_or_else(|| "unlimited".to_owned(), |hard| hard.to_string());
                Some(format!(
                    "nofile_limit_not_raised errno={errno} soft={soft} hard={hard} tried={tried}"
                ))
            }
            Self::Kept { .. } | Self::Raised { .. } => None,
        }
    }
}

/// Raises the soft `RLIMIT_NOFILE` toward `min(hard, OPEN_MAX)` (module doc) and says what it did.
#[cfg(target_os = "macos")]
#[must_use]
pub fn raise_open_files() -> OpenFiles {
    use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};
    let now = getrlimit(Resource::Nofile);
    raise(now.current, now.maximum, |soft| {
        setrlimit(
            Resource::Nofile,
            Rlimit {
                current: Some(soft),
                maximum: now.maximum,
            },
        )
    })
}

/// Leaves the soft `RLIMIT_NOFILE` as it is: only macOS's FSEvents budget needs it raised
/// (module doc).
#[cfg(not(target_os = "macos"))]
#[must_use]
pub fn raise_open_files() -> OpenFiles {
    OpenFiles::Kept {
        soft: rustix::process::getrlimit(rustix::process::Resource::Nofile).current,
    }
}

/// [`raise_open_files`], its refusal written to the daemon's log (its stderr, fnd §5): the first
/// act of `jfl daemon`, before [`super::run::run`] opens a descriptor.
pub fn raise_at_start() {
    if let Some(warning) = raise_open_files().warning() {
        eprintln!("jfl daemon: WARN {warning}");
    }
}

/// The decision over given limits (`None`: unlimited), `set` asking the kernel for a soft limit:
/// the target is `min(hard, OPEN_MAX)`; nothing is asked when the soft limit is there already; an
/// `EINVAL` halves the value while it still raises the limit; any other refusal, or the last
/// `EINVAL`, keeps the old limit.
#[cfg(any(target_os = "macos", test))]
fn raise(
    soft: Option<u64>,
    hard: Option<u64>,
    mut set: impl FnMut(u64) -> rustix::io::Result<()>,
) -> OpenFiles {
    let Some(soft) = soft else {
        return OpenFiles::Kept { soft: None };
    };
    let mut want = hard.map_or(OPEN_MAX, |hard| hard.min(OPEN_MAX));
    if want <= soft {
        return OpenFiles::Kept { soft: Some(soft) };
    }
    loop {
        match set(want) {
            Ok(()) => {
                return OpenFiles::Raised {
                    from: soft,
                    to: want,
                };
            }
            Err(e) => {
                let half = want / 2;
                if e == rustix::io::Errno::INVAL && half > soft {
                    want = half;
                    continue;
                }
                return OpenFiles::NotRaised {
                    errno: e.raw_os_error(),
                    soft,
                    hard,
                    tried: want,
                };
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{OPEN_MAX, OpenFiles, raise};
    use rustix::io::Errno;

    #[test]
    fn should_raise_the_soft_limit_to_open_max_when_the_hard_limit_is_unlimited() {
        // given: macOS's defaults, a soft limit of 256 under an unlimited hard one
        let mut asked = Vec::new();

        // when
        let done = raise(Some(256), None, |soft| {
            asked.push(soft);
            Ok(())
        });

        // then: OPEN_MAX, about 853 FSEvents roots
        assert_eq!(asked, [OPEN_MAX]);
        assert_eq!(
            done,
            OpenFiles::Raised {
                from: 256,
                to: OPEN_MAX
            }
        );
        assert_eq!(OPEN_MAX / 12, 853);
    }

    #[test]
    fn should_raise_the_soft_limit_to_the_hard_one_when_it_is_below_open_max() {
        // given
        let mut asked = Vec::new();

        // when
        let done = raise(Some(256), Some(4096), |soft| {
            asked.push(soft);
            Ok(())
        });

        // then
        assert_eq!(asked, [4096]);
        assert_eq!(
            done,
            OpenFiles::Raised {
                from: 256,
                to: 4096
            }
        );
    }

    #[test]
    fn should_ask_nothing_when_the_soft_limit_is_at_the_target_already() {
        // given: a soft limit at OPEN_MAX, one at the hard limit, and an unlimited one
        let cases = [
            (Some(OPEN_MAX), None),
            (Some(1024), Some(1024)),
            (None, None),
        ];

        for (soft, hard) in cases {
            // when
            let mut asked = Vec::new();
            let done = raise(soft, hard, |want| {
                asked.push(want);
                Ok(())
            });

            // then
            assert!(asked.is_empty(), "{soft:?} {hard:?}: {asked:?}");
            assert_eq!(done, OpenFiles::Kept { soft });
        }
    }

    #[test]
    fn should_halve_the_value_when_the_kernel_refuses_it_as_too_large() {
        // given: a kern.maxfilesperproc of 3000, above which XNU answers EINVAL
        let mut asked = Vec::new();

        // when
        let done = raise(Some(256), None, |soft| {
            asked.push(soft);
            if soft > 3000 {
                Err(Errno::INVAL)
            } else {
                Ok(())
            }
        });

        // then: 10240 and 5120 refused, 2560 taken
        assert_eq!(asked, [10240, 5120, 2560]);
        assert_eq!(
            done,
            OpenFiles::Raised {
                from: 256,
                to: 2560
            }
        );
    }

    #[test]
    fn should_keep_the_old_limit_and_name_the_errno_when_the_kernel_refuses() {
        // given: a refusal that halving cannot cure, and EINVAL down to the soft limit
        let mut asked = Vec::new();

        // when
        let perm = raise(Some(256), None, |_| Err(Errno::PERM));
        let inval = raise(Some(256), Some(1000), |soft| {
            asked.push(soft);
            Err(Errno::INVAL)
        });

        // then: the daemon goes on at 256, the refusal kept with its errno and the limits
        assert_eq!(
            perm,
            OpenFiles::NotRaised {
                errno: Errno::PERM.raw_os_error(),
                soft: 256,
                hard: None,
                tried: OPEN_MAX
            }
        );
        assert_eq!(asked, [1000, 500]);
        assert_eq!(
            inval,
            OpenFiles::NotRaised {
                errno: Errno::INVAL.raw_os_error(),
                soft: 256,
                hard: Some(1000),
                tried: 500
            }
        );
    }
}
