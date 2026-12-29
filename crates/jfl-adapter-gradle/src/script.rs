//! The init script as shipped, its place in the state directory, and the command that runs it.
//!
//! The script is code that the user's own Gradle runs, so what lies at its path must be ours: it
//! is written to a new file of mode `0600` and renamed over whatever is there, a link included, and
//! is written again whenever what is there is not exactly it.

use std::fs::{self, OpenOptions};
use std::io::{self, Read as _, Write as _};
use std::os::unix::fs::{MetadataExt as _, OpenOptionsExt as _};
use std::path::{Path, PathBuf};

use crate::disk::open_plain;

/// The script.
pub const SCRIPT: &str = include_str!("../gradle/jfl-model.gradle");
/// Its file in the state directory.
pub const FILE: &str = "jfl-model.gradle";
/// The directory beside it that it writes the models to.
pub const MODELS: &str = "models";
/// What it is written to before the rename. One daemon owns the state directory, so one name does.
const TEMP: &str = "jfl-model.gradle.tmp";

/// Puts [`SCRIPT`] into `state_dir`, the daemon's own directory of mode `0700`, and gives its path.
/// Blocking.
///
/// Pinned by: `tests/model/script.rs`.
pub fn install(state_dir: &Path) -> io::Result<PathBuf> {
    let path = state_dir.join(FILE);
    if holds_script(&path) {
        return Ok(path);
    }
    let temp = state_dir.join(TEMP);
    match fs::remove_file(&temp) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    // `create_new` opens nothing that is there, a link included.
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)?;
    file.write_all(SCRIPT.as_bytes())?;
    drop(file);
    fs::rename(&temp, &path)?;
    Ok(path)
}

fn holds_script(path: &Path) -> bool {
    let Ok(file) = open_plain(path) else {
        return false;
    };
    if !file
        .metadata()
        .is_ok_and(|meta| meta.mode() & 0o777 == 0o600)
    {
        return false;
    }
    let most = u64::try_from(SCRIPT.len()).unwrap_or(u64::MAX);
    let mut found = Vec::new();
    let read = file.take(most.saturating_add(1)).read_to_end(&mut found);
    read.is_ok() && found == SCRIPT.as_bytes()
}

/// The command that makes the model, to be run in the build's root, or `None` when the script's
/// path is not UTF-8.
///
/// Pinned by: `script::tests`.
#[must_use]
pub fn command(script: &Path) -> Option<String> {
    let path = quoted(script.to_str()?);
    Some(format!(
        "./gradlew -I {path} --no-configuration-cache jflModel"
    ))
}

/// `text` as one word of a POSIX shell.
fn quoted(text: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "/._-+,:@%".contains(c);
    if !text.is_empty() && text.chars().all(plain) {
        return text.to_owned();
    }
    format!("'{}'", text.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_name_the_script_as_it_is_when_its_path_is_plain() {
        // given
        let script = Path::new("/Users/a/.local/state/jfl/jfl-model.gradle");

        // when
        let command = command(script);

        // then
        assert_eq!(
            command.as_deref(),
            Some(
                "./gradlew -I /Users/a/.local/state/jfl/jfl-model.gradle \
                 --no-configuration-cache jflModel"
            )
        );
    }

    #[test]
    fn should_quote_the_script_when_a_shell_would_split_or_expand_its_path() {
        // given
        let script = Path::new("/Volumes/my disk/$x/it's/jfl-model.gradle");

        // when
        let command = command(script);

        // then
        assert_eq!(
            command.as_deref(),
            Some(
                r"./gradlew -I '/Volumes/my disk/$x/it'\''s/jfl-model.gradle' --no-configuration-cache jflModel"
            )
        );
    }

    #[test]
    fn should_carry_the_versions_that_the_reader_knows_when_the_script_is_shipped() {
        // given
        let line = |name: &str, value: u32| format!("@Field final int {name} = {value}\n");

        // when
        let script = SCRIPT;

        // then
        assert!(script.contains(&line("FORMAT", crate::parse::FORMAT)));
        assert!(script.contains(&line("SCRIPT", crate::parse::SCRIPT)));
    }
}
