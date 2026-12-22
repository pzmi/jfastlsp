//! A filesystem mounted over a directory for a test (IDX-22: a filesystem mounted inside a watched
//! view): a tmpfs, a directory bound over itself, or a file bound over another. `mount(8)` and `umount(8)` run as children of
//! the test, so the mount lands in the test process's own mount namespace, the one its watches
//! read. Mounting needs root or a user namespace (`CAP_SYS_ADMIN` in it); without either a mount
//! fails with a message saying so, never a skip (ver §2): the tests that use it run through
//! `just mount-tests`.

use std::path::{Path, PathBuf};
use std::process::Command;

/// What a mount failure tells the person running the test.
const NEEDS_ROOT: &str =
    "mounting needs root or a user namespace (`just mount-tests`), with CAP_SYS_ADMIN in it";

fn run(program: &str, args: &[&str], dir: &Path) -> Result<(), String> {
    let output = Command::new(program)
        .args(args)
        .arg(dir)
        .env_clear()
        .env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin")
        .output()
        .map_err(|e| format!("{program} {args:?}: {e} ({NEEDS_ROOT})"))?;
    if output.status.success() {
        Ok(())
    } else {
        Err(format!(
            "{program} {args:?} {}: {} ({NEEDS_ROOT})",
            dir.display(),
            String::from_utf8_lossy(&output.stderr).trim()
        ))
    }
}

/// A filesystem mounted at a directory; dropping it unmounts it (lazily, so a test that fails with
/// a descriptor still open below it leaves no mount behind).
#[derive(Debug)]
pub struct Mounted {
    point: PathBuf,
    mounted: bool,
}

impl Mounted {
    /// Mounts a small, empty tmpfs over `point`, an existing directory, hiding what it holds.
    ///
    /// # Errors
    ///
    /// `mount(8)` failed: without root or a user namespace, always.
    pub fn tmpfs(point: &Path) -> Result<Self, String> {
        run(
            "mount",
            &["-t", "tmpfs", "-o", "size=1m,mode=0755", "jfl-test"],
            point,
        )?;
        Ok(Self {
            point: point.to_path_buf(),
            mounted: true,
        })
    }

    /// Binds `point`, an existing directory, over itself: the same files and inodes (so inotify
    /// watches below it still report), and a new entry in the mount table.
    ///
    /// # Errors
    ///
    /// `mount(8)` failed: without root or a user namespace, always.
    pub fn bind_over_itself(point: &Path) -> Result<Self, String> {
        let source = point.to_string_lossy();
        run("mount", &["--bind", &source], point)?;
        Ok(Self {
            point: point.to_path_buf(),
            mounted: true,
        })
    }

    /// Binds the file `source` over `point`, an existing file: `point` then is `source`, whose
    /// directory inotify reports its writes under. Or a directory over a directory.
    ///
    /// # Errors
    ///
    /// `mount(8)` failed: without root or a user namespace, always.
    pub fn bind_file(source: &Path, point: &Path) -> Result<Self, String> {
        run("mount", &["--bind", &source.to_string_lossy()], point)?;
        Ok(Self {
            point: point.to_path_buf(),
            mounted: true,
        })
    }

    /// Where it is mounted.
    #[must_use]
    pub fn point(&self) -> &Path {
        &self.point
    }

    /// Unmounts it, showing again what it hid.
    ///
    /// # Errors
    ///
    /// `umount(8)` failed (the drop then tries a lazy unmount).
    pub fn unmount(mut self) -> Result<(), String> {
        run("umount", &[], &self.point)?;
        self.mounted = false;
        Ok(())
    }
}

impl Drop for Mounted {
    fn drop(&mut self) {
        if self.mounted {
            let _ = run("umount", &["-l"], &self.point);
        }
    }
}
