//! What `status` names of the caches (PREC-29): the JARs, links and directories for which an import that leaves its source
//! root is likely and not proved (PREC-26), so that a user can mend what is broken.
//!
//! **Every text here is hostile.** A path is a file's name that anybody may have chosen, and a class's name comes from a JAR: each
//! is written with the characters of an allowlist alone ([`shown`]) and cut, and only the [first few](NAMED) of a kind are named,
//! so a cache cannot make `status` large.

use crate::library_indexer::LibraryError;
use crate::source_tree::SourceTreeError;

/// How many of a kind are named; the others are counted.
pub const NAMED: usize = 5;

/// The most bytes of a path or of a class's name.
const SHOWN: usize = 512;

/// Something of a cache, and what is said of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Named {
    /// Its path.
    pub path: String,
    /// What is wrong with it, or what it has.
    pub because: String,
}

/// The first few of a kind.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct NamedFew {
    /// Those named.
    pub first: Vec<Named>,
    /// How many more there are.
    pub more: u64,
}

impl NamedFew {
    /// The first of `all`.
    pub(crate) fn of(all: impl Iterator<Item = Named>) -> Self {
        let mut all = all.fuse();
        let first = all.by_ref().take(NAMED).collect();
        let more = u64::try_from(all.count()).unwrap_or(u64::MAX);
        Self { first, more }
    }
}

/// What a look at the caches found that a user can do something about.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LibraryReport {
    /// What it means for imports; `None` where nothing below makes one likely.
    pub imports: Option<&'static str>,
    /// JARs that could not be read, or not wholly: first those that make an import likely.
    pub unread: NamedFew,
    /// JARs that have a class which a view declares too.
    pub copies: NamedFew,
    /// Links, and directories and names that cannot be read: a JAR may be behind each.
    pub not_followed: NamedFew,
}

/// What [`LibraryReport::imports`] says.
pub const IMPORTS: &str = "an import that leaves its source root is likely and not proved where a JAR named here has the class, or \
     where what is named here could not be read and may have it: the build may compile against that class";

/// How much of a JAR is not known, the worst first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Missing {
    /// All: its directory could not be read.
    All,
    /// Its classes in the packages that the views have.
    Classes,
    /// Names of a library's types alone, on which no import rests.
    Members,
}

/// Why a JAR is not known, in words.
pub(crate) fn unread(missing: Missing, error: LibraryError) -> String {
    let why = match error {
        LibraryError::NoArchive => {
            "it is empty or no archive, and a build that has it on its class path fails as well: it is safe to delete and to fetch \
             again"
                .to_owned()
        }
        LibraryError::Malformed => {
            "its directory is broken, or not every program would read it alike".to_owned()
        }
        LibraryError::TooLarge => "it is larger than jfl reads".to_owned(),
        LibraryError::Spent => "it takes more than jfl gives to one JAR, or to all".to_owned(),
        LibraryError::Unreadable(SourceTreeError::NotFound) => {
            "it changed or went while it was read".to_owned()
        }
        LibraryError::Unreadable(error) => error.to_string(),
    };
    let what = match missing {
        Missing::All => "it may have any class",
        Missing::Classes => "it may have any class of its packages",
        Missing::Members => "its classes are known, and no import waits for it",
    };
    format!("{why}; {what}")
}

/// `text`, which may be anything, for a terminal: letters and digits of any script, and what ASCII has to print; any other
/// character by its number, and a backslash twice. Of a long one the end is left, which names the file.
///
/// Pinned by: `library_report::tests::should_write_only_what_prints_when_a_name_is_hostile`.
#[must_use]
pub fn shown(text: &str) -> String {
    let mut pieces = Vec::new();
    let mut left = SHOWN;
    for c in text.chars().rev() {
        let piece = match c {
            '\\' => "\\\\".to_owned(),
            _ => printed(c),
        };
        let Some(after) = left.checked_sub(piece.len()) else {
            pieces.push("...".to_owned());
            break;
        };
        left = after;
        pieces.push(piece);
    }
    pieces.reverse();
    pieces.concat()
}

/// `c` where it prints on a terminal, else its number.
fn printed(c: char) -> String {
    match c {
        ' '..='~' => c.to_string(),
        _ if c.is_alphanumeric() => c.to_string(),
        _ => c.escape_unicode().to_string(),
    }
}

/// `text` with what does not print by its number, as [`shown`] writes it, but a backslash as it is: what is printable already
/// comes out unchanged, so words that were made with [`shown`] can pass here once more.
///
/// Pinned by: `library_report::tests::should_change_nothing_when_a_text_is_printable_already`.
#[must_use]
pub fn printable(text: &str) -> String {
    text.chars().map(printed).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_write_only_what_prints_when_a_name_is_hostile() {
        // given: a plain one, one with a line and a colour, one that turns the writing round, and letters of another script
        let cases = [
            ("/a b/c-1.0.jar", "/a b/c-1.0.jar"),
            ("a\n\u{1b}[31m.jar", "a\\u{a}\\u{1b}[31m.jar"),
            ("a\u{202e}raj.jar", "a\\u{202e}raj.jar"),
            ("\u{17c}\u{f3}\\u{a}", "\u{17c}\u{f3}\\\\u{a}"),
        ];
        for (name, want) in cases {
            // when
            let shown = shown(name);
            // then
            assert_eq!(shown, want);
        }
    }

    #[test]
    fn should_change_nothing_when_a_text_is_printable_already() {
        // given
        let names = ["a\\b", "a\n\u{1b}[31m", "a\u{202e}\u{17c}"];
        for name in names {
            // when
            let (once, after) = (printable(name), printable(&shown(name)));
            // then
            assert_eq!(printable(&once), once);
            assert_eq!(after, shown(name));
            assert!(once.chars().all(|c| !c.is_control() && c != '\u{202e}'));
        }
    }

    #[test]
    fn should_keep_the_end_when_a_name_is_long() {
        // given
        let long = format!("{}/x.jar", "\u{7}".repeat(100_000));
        // when
        let shown = shown(&long);
        // then
        assert!(shown.starts_with("...\\u{7}") && shown.ends_with("\\u{7}/x.jar"));
        assert!(shown.len() <= SHOWN + 3, "{}", shown.len());
    }

    #[test]
    fn should_say_that_a_file_can_go_only_when_java_refuses_it_too() {
        // given
        let errors = [
            LibraryError::NoArchive,
            LibraryError::Malformed,
            LibraryError::TooLarge,
            LibraryError::Spent,
            LibraryError::Unreadable(SourceTreeError::NotFound),
            LibraryError::Unreadable(SourceTreeError::PermissionDenied),
        ];
        // when
        let said = errors.map(|error| unread(Missing::All, error).contains("safe to delete"));
        // then
        assert_eq!(said, [true, false, false, false, false, false]);
    }
}
