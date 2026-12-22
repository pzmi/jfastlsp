//! `install [--to DIR]`: builds the release `jfl` with `--locked`, puts it on the caller's PATH and
//! says how to start Claude Code with it (EVAL-13). Not part of the gate: it builds with the
//! caller's own cargo configuration and environment (a linker, a compiler wrapper), so the
//! preflight, which judges what may steer the gate, does not run.
//!
//! The default directory is cargo's own `bin` (`$CARGO_HOME/bin`, else `~/.cargo/bin`): rustup's
//! installer puts it on the PATH, so whoever can build `jfl` can run it from there. The binary is
//! copied beside its final name and renamed over it, so a running `jfl` keeps its own file.
//!
//! A daemon that is already running is named, never stopped: the handshake accepts any daemon of the
//! same protocol major (plan §6.6), so the new `jfl` would go on using the old daemon's code. SIGTERM
//! is the daemon's clean stop, and the open sessions start a new one (plan §5.2).

use std::path::{Path, PathBuf};

use regex::Regex;

use crate::process::{Call, Context, on_path};

/// Installs `jfl` from `root` into `to` (made absolute; default: cargo's `bin`); the exit code.
pub(crate) fn install(root: &Path, to: Option<&Path>) -> i32 {
    match try_install(root, to) {
        Ok(()) => 0,
        Err(message) => {
            eprintln!("install: {message}");
            1
        }
    }
}

fn try_install(root: &Path, to: Option<&Path>) -> Result<(), String> {
    let context = Context {
        root: root.to_path_buf(),
        removed: Vec::new(),
        path: None,
    };
    let dir = match to {
        Some(dir) => std::fs::create_dir_all(dir)
            .and_then(|()| std::fs::canonicalize(dir))
            .map_err(|e| format!("{}: {e}", dir.display()))?,
        None => cargo_bin().ok_or("neither CARGO_HOME nor HOME is set: pass --to DIR")?,
    };
    let built = build(root, &context)?;
    let installed = put(&built, &dir)?;
    let version = output(&Call::new(&installed.to_string_lossy(), &[]), &context)?;
    println!("installed {}: {}", installed.display(), version.trim());

    let path = std::env::var_os("PATH").unwrap_or_default();
    if let Some(warning) = path_warning(&installed, std::env::split_paths(&path)) {
        println!("warning: {warning}");
    }
    // `-x` without `-a`: the caller's own processes, with no terminal too; `-ww`: never cut.
    let processes = output(
        &Call::new("ps", &["-ww", "-x", "-o", "pid=,args="]),
        &context,
    );
    let daemons = processes.map(|ps| daemons(&ps)).unwrap_or_default();
    if !daemons.is_empty() {
        println!(
            "warning: a jfl daemon started before this install still runs, and the new jfl would use it. \
             Stop it (a clean stop: open sessions start a new daemon, which indexes again):\n  kill {}",
            daemons.join(" ")
        );
    }
    println!(
        "start Claude Code in your Java repository with:\n  claude --plugin-dir {}",
        quoted(&root.join("plugin/lsp").to_string_lossy())
    );
    Ok(())
}

/// Builds the release binary and returns where cargo says it is, whatever target directory or
/// target triple the caller's configuration names.
fn build(root: &Path, context: &Context) -> Result<PathBuf, String> {
    let mut call = Call::new(
        "cargo",
        &[
            "build",
            "--release",
            "--locked",
            "--package=jfl-cli",
            "--bin=jfl",
            "--message-format=json-render-diagnostics",
        ],
    )
    .in_dir(root);
    if let Some(commit) = commit(root, context) {
        call = call.env("JFL_COMMIT", &commit);
    }
    let messages = output(&call, context).map_err(|e| {
        format!("{e}\nthe build needs a C compiler (macOS: `xcode-select --install`)")
    })?;
    executable(&messages).ok_or_else(|| "cargo named no jfl binary".to_owned())
}

/// The commit of the checkout, `-dirty` when a tracked file differs; `None` outside Git.
fn commit(root: &Path, context: &Context) -> Option<String> {
    let args = [
        "describe",
        "--always",
        "--dirty",
        "--abbrev=12",
        "--exclude=*",
    ];
    let commit = output(&Call::new("git", &args).in_dir(root), context).ok()?;
    Some(commit.trim().to_owned()).filter(|c| !c.is_empty())
}

/// The `executable` of cargo's JSON messages. A path JSON would escape (a quote, a backslash) is
/// not read, so it fails rather than names another file.
fn executable(messages: &str) -> Option<PathBuf> {
    let shape = Regex::new(r#""executable":"([^"\\]+)""#).ok()?;
    let found = shape.captures_iter(messages).last()?;
    found.get(1).map(|m| PathBuf::from(m.as_str()))
}

/// Copies `built` to `dir/jfl` through a rename.
fn put(built: &Path, dir: &Path) -> Result<PathBuf, String> {
    let installed = dir.join("jfl");
    let staged = dir.join(format!(".jfl-{}", std::process::id()));
    let done = std::fs::create_dir_all(dir)
        .and_then(|()| std::fs::copy(built, &staged))
        .and_then(|_| std::fs::rename(&staged, &installed));
    if let Err(error) = done {
        let _ = std::fs::remove_file(&staged);
        return Err(format!("cannot write {}: {error}", installed.display()));
    }
    Ok(installed)
}

/// `$CARGO_HOME/bin`, else `$HOME/.cargo/bin`.
fn cargo_bin() -> Option<PathBuf> {
    let set = |name| std::env::var_os(name).filter(|v| !v.is_empty());
    set("CARGO_HOME")
        .map(PathBuf::from)
        .or_else(|| set("HOME").map(|home| PathBuf::from(home).join(".cargo")))
        .map(|home| home.join("bin"))
}

/// What to say when `jfl` on the PATH is not the one installed.
fn path_warning(installed: &Path, path: impl Iterator<Item = PathBuf>) -> Option<String> {
    let mut path = path;
    let first = path
        .find(|dir| on_path("jfl", Some(dir.as_os_str())))
        .map(|dir| dir.join("jfl"));
    let dir = installed.parent().unwrap_or(installed);
    match first {
        None => Some(format!(
            "{} is not on the PATH; Claude Code would not find jfl. Add it:\n  export PATH={}:\"$PATH\"",
            dir.display(),
            quoted(&dir.to_string_lossy())
        )),
        Some(first) if real(&first) != real(installed) => Some(format!(
            "another jfl comes first on the PATH: {}. Remove it, or put {} before it",
            first.display(),
            dir.display()
        )),
        Some(_) => None,
    }
}

fn real(path: &Path) -> PathBuf {
    std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}

/// The pids of the `jfl daemon` processes in `ps`'s `pid args` lines.
fn daemons(ps: &str) -> Vec<String> {
    let Ok(shape) = Regex::new(r"(?m)^\s*(\d+)\s+(?:\S*/)?jfl daemon(?:\s|$)") else {
        return Vec::new();
    };
    shape
        .captures_iter(ps)
        .filter_map(|c| c.get(1).map(|m| m.as_str().to_owned()))
        .collect()
}

/// `text` as one word of a POSIX shell.
fn quoted(text: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "/._-+@".contains(c);
    if text.chars().all(plain) {
        text.to_owned()
    } else {
        format!("'{}'", text.replace('\'', r"'\''"))
    }
}

/// The call's stdout, or what failed.
fn output(call: &Call, context: &Context) -> Result<String, String> {
    match call.output(context)? {
        (0, stdout) => Ok(String::from_utf8_lossy(&stdout).into_owned()),
        (code, _) => Err(format!("`{}` failed with exit code {code}", call.display())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A directory of one test, removed when dropped.
    struct Scratch(PathBuf);

    impl Scratch {
        fn new(case: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("xtask-install-{}-{case}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            std::fs::create_dir_all(&dir).unwrap();
            Self(dir)
        }

        /// An executable `<name>/jfl`.
        fn jfl(&self, name: &str) -> PathBuf {
            use std::os::unix::fs::PermissionsExt as _;
            let file = self.0.join(name).join("jfl");
            std::fs::create_dir_all(self.0.join(name)).unwrap();
            std::fs::write(&file, name).unwrap();
            std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o755)).unwrap();
            file
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn should_replace_the_binary_and_leave_nothing_else_when_one_is_installed() {
        // given
        let scratch = Scratch::new("put");
        let built = scratch.jfl("new");
        let old = scratch.jfl("bin");

        // when
        let installed = put(&built, &scratch.0.join("bin")).unwrap();

        // then
        assert_eq!(installed, old);
        assert_eq!(std::fs::read_to_string(&installed).unwrap(), "new");
        assert!(on_path("jfl", Some(scratch.0.join("bin").as_os_str())));
        assert_eq!(std::fs::read_dir(scratch.0.join("bin")).unwrap().count(), 1);
    }

    #[test]
    fn should_warn_when_the_path_finds_another_jfl_or_none() {
        // given
        let scratch = Scratch::new("path");
        let (mine, other) = (scratch.jfl("mine"), scratch.jfl("other"));
        let dir = |name: &str| scratch.0.join(name);

        // when
        let first = path_warning(&mine, [dir("mine"), dir("other")].into_iter());
        let second = path_warning(&mine, [dir("other"), dir("mine")].into_iter());
        let none = path_warning(&mine, [dir("empty")].into_iter());

        // then
        assert_eq!(first, None);
        assert!(second.unwrap().contains(&*other.to_string_lossy()));
        assert!(none.unwrap().contains("not on the PATH"));
    }

    #[test]
    fn should_name_only_daemons_when_ps_lists_other_processes() {
        // given
        let ps = "    7 /Users/a/.cargo/bin/jfl daemon --state-dir /s --notify /n\n   \
                  8 /Users/a/.cargo/bin/jfl lsp\n  91 jfl daemon\n   \
                  92 vim /x/jfl daemon.rs\n   93 grep jfl daemon\n";

        // when
        let found = daemons(ps);

        // then
        assert_eq!(found, ["7", "91"]);
    }

    #[test]
    fn should_read_the_binary_s_path_when_cargo_reports_it() {
        // given
        let messages = "{\"reason\":\"compiler-artifact\",\"executable\":null}\n\
                        {\"reason\":\"compiler-artifact\",\"executable\":\"/t dir/release/jfl\"}\n\
                        {\"reason\":\"build-finished\",\"success\":true}\n";

        // when
        let found = executable(messages);

        // then
        assert_eq!(found, Some(PathBuf::from("/t dir/release/jfl")));
        assert_eq!(executable("{\"executable\":null}"), None);
    }

    #[test]
    fn should_quote_a_path_when_a_shell_would_split_it() {
        // given
        let paths = ["/a/plugin/lsp", "/a b/lsp", "/it's"];

        // when
        let words = paths.map(quoted);

        // then
        assert_eq!(words, ["/a/plugin/lsp", "'/a b/lsp'", r"'/it'\''s'"]);
    }
}
