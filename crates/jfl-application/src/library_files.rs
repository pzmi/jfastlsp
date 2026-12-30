//! The `LibraryFiles` port: the JARs of a build tool's local cache (PROJ-11, plan §5.8, §11).
//!
//! A cache is outside every worktree, and other programs write it. So the port lists and opens and does nothing else:
//! what it hands out can be read at a position and has no path, and whoever reads a JAR can follow no link and log no
//! name of the user's. A cache's root may be a link, since a home directory often is one; nothing below it may.

use core::future::Future;

use jfl_domain::{FileUri, RelPath};

use crate::library_report::NAMED;
use crate::source_tree::{FileStat, SourceTreeError};

/// The most that one listing reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LibraryCaps {
    /// JARs listed.
    pub files: usize,
    /// Directories read, the root among them.
    pub directories: usize,
    /// Directories below the root on the way to a JAR.
    pub depth: usize,
    /// Names seen in the directories, whatever has them.
    pub entries: usize,
}

impl Default for LibraryCaps {
    /// Far above what a large build's cache has: 1,237 JARs in about 6,600 directories, five deep.
    fn default() -> Self {
        Self {
            files: 50_000,
            directories: 500_000,
            depth: 24,
            entries: 3_000_000,
        }
    }
}

/// A JAR of a cache.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LibraryFile {
    /// Where it is below the cache's root.
    pub path: RelPath,
    /// What tells it from another file at the same path.
    pub stat: FileStat,
}

/// The JARs below a root.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LibraryListing {
    /// Each `*.jar` but those of sources and of Javadoc, and each `*.aar`, by path.
    pub files: Vec<LibraryFile>,
    /// Links, and what could not be read or named: a JAR may be missing for each. Counted by [`Self::pass_over`].
    pub passed_over: u64,
    /// The first of them, by their paths below the root (the root itself has none).
    pub first_passed_over: Vec<(String, PassedOver)>,
    /// A cap ended the listing: more JARs may be there.
    pub cut: bool,
}

impl LibraryListing {
    /// Counts what is at `path`, and keeps the path of the first few.
    pub fn pass_over(&mut self, path: &str, what: PassedOver) {
        self.passed_over = self.passed_over.saturating_add(1);
        if self.first_passed_over.len() < NAMED {
            self.first_passed_over.push((path.to_owned(), what));
        }
    }
}

/// Why something of a cache is passed over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PassedOver {
    /// It is a link.
    Link,
    /// It could not be read, or not to its end.
    Unreadable,
    /// It is a directory with a name in it that is no text, or a file whose path is none that can be asked for.
    Unnamed,
}

impl PassedOver {
    /// It in words.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::Link => "it is a link, which is not followed",
            Self::Unreadable => "it could not be read, or not to its end",
            Self::Unnamed => "it is or has a name that jfl cannot ask for",
        }
    }
}

/// Whether `name` is of a JAR that holds classes, as the caches name them, or of an [Android archive](is_aar).
#[must_use]
pub fn is_library(name: &str) -> bool {
    let is_jar = name.strip_suffix(".jar").is_some_and(|stem| {
        !stem.is_empty() && !stem.ends_with("-sources") && !stem.ends_with("-javadoc")
    });
    is_jar || is_aar(name)
}

/// Whether `name` is of an Android library's archive, whose classes are in a JAR inside it.
#[must_use]
pub fn is_aar(name: &str) -> bool {
    name.strip_suffix(".aar")
        .is_some_and(|stem| !stem.is_empty())
}

/// An open file, read at positions.
pub trait ReadAt: Send + Sync {
    /// Its length when it was opened.
    fn size(&self) -> u64;

    /// What tells it from another file, and from itself before a write, as it is now: what a listing says of it. It blocks.
    fn stat(&self) -> Result<FileStat, SourceTreeError>;

    /// Reads from `at` into `to`; how many bytes, 0 at the end of the file and past it. It blocks: call it on a
    /// [`BlockingPool`](crate::BlockingPool).
    fn read_at(&self, to: &mut [u8], at: u64) -> Result<usize, SourceTreeError>;
}

/// The JARs of a local cache, listed and opened, never written.
///
/// Pinned by: the `library_files` contract suite (`jfl_testkit::contracts::library_files`).
pub trait LibraryFiles: Send + Sync + 'static {
    /// An open JAR.
    type File: ReadAt + 'static;

    /// Lists the JARs below `root`, which may be a link; a link below it is passed over. Cancel-safe (it only reads).
    fn list(
        &self,
        root: &FileUri,
        caps: LibraryCaps,
    ) -> impl Future<Output = Result<LibraryListing, SourceTreeError>> + Send;

    /// Opens the regular file `root/path`; `NotFound` when a link is on the way or at the path, whatever was there when
    /// it was listed. Cancel-safe.
    fn open(
        &self,
        root: &FileUri,
        path: &RelPath,
    ) -> impl Future<Output = Result<Self::File, SourceTreeError>> + Send;
}

#[cfg(test)]
mod tests {
    use super::is_library;

    #[test]
    fn should_take_a_jar_for_a_library_when_it_holds_classes() {
        // given
        let names = [
            "a-1.0.jar",
            "sources.jar",
            "a-1.0-sources.jar",
            "a-1.0-javadoc.jar",
            "a-1.0.pom",
            "a.jar.asc",
            ".jar",
            "a.JAR",
            "a-1.0.aar",
            ".aar",
        ];
        // when
        let taken = names.map(is_library);
        // then
        assert_eq!(
            taken,
            [
                true, true, false, false, false, false, false, false, true, false
            ]
        );
    }
}
