//! Fixture builders: real files and real `git` in a caller's scratch directory.

pub mod git;
pub mod jar;
pub mod mount;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A fresh directory under a caller's base (the system's temporary directory, short, so socket
/// paths under it fit `sun_path`; this crate holds no env grant to read it), removed with
/// everything in it when dropped: for test crates that hold no `fs` grant of their own
/// (`jfl-cli`'s).
#[derive(Debug)]
pub struct ScratchDir(PathBuf);

static SCRATCH: AtomicUsize = AtomicUsize::new(0);

impl ScratchDir {
    /// `<base>/<prefix>-<pid>-<n>`, empty.
    pub fn new(base: &Path, prefix: &str) -> Result<Self, String> {
        let n = SCRATCH.fetch_add(1, Ordering::Relaxed);
        let path = base.join(format!("{prefix}-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(&path).map_err(|e| format!("mkdir {}: {e}", path.display()))?;
        Ok(Self(path))
    }

    /// Its path.
    #[must_use]
    pub fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The text of the file `path`.
pub fn text_of(path: &Path) -> Result<String, String> {
    std::fs::read_to_string(path).map_err(|e| format!("reading {}: {e}", path.display()))
}

/// Every file under `dir`, by its path relative to `dir` (`/`-separated), with its bytes: a
/// fixture tree to hand [`git::Repo::init`].
pub fn files_under(dir: &Path) -> Result<Vec<(String, Vec<u8>)>, String> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(next) = todo.pop() {
        let entries = std::fs::read_dir(&next).map_err(|e| format!("{}: {e}", next.display()))?;
        for entry in entries {
            let path = entry.map_err(|e| e.to_string())?.path();
            if path.is_dir() {
                todo.push(path);
            } else {
                let rel = path
                    .strip_prefix(dir)
                    .map_err(|e| e.to_string())?
                    .to_string_lossy()
                    .into_owned();
                let bytes = std::fs::read(&path).map_err(|e| format!("{rel}: {e}"))?;
                out.push((rel, bytes));
            }
        }
    }
    out.sort();
    Ok(out)
}

/// Makes a FIFO at `path` with `mkfifo` (the test crates hold no `libc` and forbid `unsafe`).
pub fn fifo(path: &Path) -> Result<(), String> {
    let status = Command::new("mkfifo")
        .arg(path)
        .status()
        .map_err(|e| format!("mkfifo: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("mkfifo exited with {status}"))
    }
}

/// Writes the script `text` to `path`, executable, so that it can be started at once whatever other
/// threads do. Linux refuses to start a file that any process has open for writing (`ETXTBSY`), and a
/// test that writes one itself can lose that race though it has closed it: another test's `fork` in
/// the same process copies the open descriptor and holds it until its `exec`. So a shell writes it,
/// and no other child can have that descriptor.
///
/// Pinned by: `fixtures::tests::should_start_a_script_when_it_was_never_open_in_this_process`.
pub fn executable(path: &Path, text: &str) -> Result<(), String> {
    let to = path.to_str().ok_or("not a UTF-8 path")?;
    let write = "printf '%s' \"$1\" > \"$2\" && chmod 755 \"$2\"";
    run(Path::new("/"), &["/bin/sh", "-c", write, "sh", text, to])
}

/// Makes a symbolic link at `link` to `target`, for a test crate that holds no fs grant (a
/// worktree spelled through a link, as macOS's temporary directory is).
pub fn symlink(target: &Path, link: &Path) -> Result<(), String> {
    std::os::unix::fs::symlink(target, link).map_err(|e| format!("symlink {}: {e}", link.display()))
}

/// Runs `argv` in `dir`, as an agent's shell edit does (`sed -i`, `rm`): argv only, no shell.
pub fn run(dir: &Path, argv: &[&str]) -> Result<(), String> {
    let (code, _, err) = output(dir, argv)?;
    if code == Some(0) {
        Ok(())
    } else {
        Err(format!("{argv:?}: {err}"))
    }
}

/// Runs `argv` in `dir`: its exit code, its stdout and its stderr.
pub fn output(dir: &Path, argv: &[&str]) -> Result<(Option<i32>, String, String), String> {
    let (program, args) = argv.split_first().ok_or("no command")?;
    let output = Command::new(program)
        .args(args)
        .current_dir(dir)
        .output()
        .map_err(|e| format!("{argv:?}: {e}"))?;
    let text = |bytes: &[u8]| String::from_utf8_lossy(bytes).into_owned();
    Ok((
        output.status.code(),
        text(&output.stdout),
        text(&output.stderr),
    ))
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use std::fs::{OpenOptions, Permissions};
    use std::io::ErrorKind;
    use std::os::unix::fs::PermissionsExt;
    use std::process::Stdio;

    use super::*;

    #[test]
    fn should_start_a_script_when_it_was_never_open_in_this_process() {
        // given: one written here, whose descriptor a child still has, as a `fork` has until its `exec`
        let scratch = ScratchDir::new(Path::new("/tmp"), "jfl-executable").unwrap();
        let (own, other) = (scratch.path().join("own"), scratch.path().join("other"));
        let text = "#!/bin/sh\nexit 7\n";
        std::fs::write(&own, text).unwrap();
        std::fs::set_permissions(&own, Permissions::from_mode(0o755)).unwrap();
        let writer = OpenOptions::new().append(true).open(&own).unwrap();
        let mut child = Command::new("cat")
            .stdin(Stdio::piped())
            .stdout(writer)
            .spawn()
            .unwrap();

        // when
        executable(&other, text).unwrap();
        let started = [&own, &other].map(|script| Command::new(script).status());
        drop(child.stdin.take());
        child.wait().unwrap();
        let after = Command::new(&own).status().unwrap();

        // then
        let [own, other] = started;
        assert_eq!(own.unwrap_err().kind(), ErrorKind::ExecutableFileBusy);
        assert_eq!(other.unwrap().code(), Some(7));
        assert_eq!(after.code(), Some(7));
    }
}
