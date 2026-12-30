//! What is named of the caches in `status` (PREC-29), over the fakes of the reader's two ports.

use std::sync::Arc;

use jfl_application::SourceTreeError;
use jfl_application::library_files::{LibraryCaps, LibraryFiles, LibraryListing};
use jfl_application::library_names::{LibraryReader, RunCaps, Wanted};
use jfl_application::library_report::{IMPORTS, LibraryReport, NAMED, NamedFew};
use jfl_domain::{FileUri, RelPath};
use jfl_testkit::contracts::library_indexer::ClassFile;
use jfl_testkit::exec::{InlinePool, block_on};
use jfl_testkit::fakes::library_files::MemoryLibraryFiles;
use jfl_testkit::fakes::library_indexer::{TextIndexer, text};

/// A cache that is written while a reader has it.
struct Shared(Arc<MemoryLibraryFiles>);

impl LibraryFiles for Shared {
    type File = <MemoryLibraryFiles as LibraryFiles>::File;

    async fn list(
        &self,
        root: &FileUri,
        caps: LibraryCaps,
    ) -> Result<LibraryListing, SourceTreeError> {
        self.0.list(root, caps).await
    }

    async fn open(&self, root: &FileUri, path: &RelPath) -> Result<Self::File, SourceTreeError> {
        self.0.open(root, path).await
    }
}

type Reader = LibraryReader<Shared, TextIndexer>;

const fn class(entry: &'static str, name: &'static str) -> ClassFile {
    ClassFile {
        entry,
        name,
        supertypes: &["java/lang/Object"],
        fields: &[],
        methods: &[],
        types: &[],
    }
}

const T: ClassFile = class("p/T.class", "p/T");
const MEMBER: ClassFile = class("p/T$In.class", "p/T$In");
const SECOND: ClassFile = class("p/S.class", "p/S");
const OTHER: ClassFile = class("p/Other.class", "p/Other");
const APART: ClassFile = class("lib/A.class", "lib/A");

fn paths(few: &NamedFew) -> Vec<&str> {
    few.first.iter().map(|named| named.path.as_str()).collect()
}

#[cfg(test)]
mod given {
    use super::*;

    pub(crate) fn root() -> FileUri {
        FileUri::from_path("/cache").unwrap()
    }

    /// What is named after a run for a view with the types `p.T` and `p.S`, and one below `lib.A`.
    pub(crate) fn look(reader: &mut Reader) -> LibraryReport {
        let wanted = Wanted {
            types: ["lib/A"].map(Box::from).into(),
            packages: ["p"].map(Box::from).into(),
            ..Wanted::default()
        };
        block_on(reader.read(&InlinePool, wanted)).unwrap();
        let copied = reader.copied(["p/T", "p/S", "p/U"].map(str::to_owned));
        reader.report(&copied)
    }

    pub(crate) fn over(files: &Arc<MemoryLibraryFiles>, caps: RunCaps) -> Reader {
        let files = Shared(Arc::clone(files));
        LibraryReader::new(files, TextIndexer, vec![root()]).with_caps(caps)
    }
}
use given::{look, over, root};

#[test]
fn should_name_each_kind_when_something_makes_an_import_likely() {
    // given: a file that is no JAR; two JARs with classes of the view, a third with one of its package alone; and a link
    let files = Arc::new(MemoryLibraryFiles::default());
    files.write(&root(), "a/broken.jar", b"");
    files.write(&root(), "b/own.jar", text(&[T, MEMBER, SECOND]).as_bytes());
    files.write(&root(), "c/copy.jar", text(&[T, OTHER]).as_bytes());
    files.write(&root(), "d/other.jar", text(&[OTHER, APART]).as_bytes());
    files.link(&root(), "e");
    let mut reader = over(&files, RunCaps::default());
    // when
    let report = look(&mut reader);
    // then
    assert_eq!(report.imports, Some(IMPORTS));
    assert_eq!(paths(&report.unread), ["/cache/a/broken.jar"]);
    assert!(
        report.unread.first[0]
            .because
            .ends_with("; it may have any class")
    );
    assert_eq!(
        paths(&report.copies),
        ["/cache/b/own.jar", "/cache/c/copy.jar"]
    );
    let has = report
        .copies
        .first
        .iter()
        .map(|named| named.because.as_str());
    let want = [
        "it has a copy of classes of this repository, p.S and 1 more: imports of it from another source root are likely",
        "it has a copy of a class of this repository, p.T: imports of it from another source root are likely",
    ];
    assert_eq!(has.collect::<Vec<_>>(), want);
    assert_eq!(paths(&report.not_followed), ["/cache/e"]);
}

#[test]
fn should_name_nothing_any_more_when_the_caches_are_mended_and_looked_at_again() {
    // given
    let files = Arc::new(MemoryLibraryFiles::default());
    files.write(&root(), "a.jar", b"none");
    files.write(&root(), "b.jar", text(&[T]).as_bytes());
    files.link(&root(), "e");
    let mut reader = over(&files, RunCaps::default());
    let before = look(&mut reader);
    // when
    files.write(&root(), "a.jar", text(&[APART]).as_bytes());
    files.remove(&root(), "b.jar");
    files.remove(&root(), "e");
    let after = look(&mut reader);
    // then
    assert!(before.imports.is_some(), "{before:?}");
    assert_eq!(after, LibraryReport::default());
}

#[test]
fn should_say_that_no_import_waits_when_only_a_library_s_members_are_not_known() {
    // given: a JAR over its share once its packages and classes are known
    let files = Arc::new(MemoryLibraryFiles::default());
    files.write(&root(), "a.jar", text(&[APART]).as_bytes());
    let caps = RunCaps {
        names_of_jar: 100,
        ..RunCaps::default()
    };
    let mut reader = over(&files, caps);
    // when
    let report = look(&mut reader);
    // then
    assert_eq!(report.imports, None);
    assert_eq!(paths(&report.unread), ["/cache/a.jar"], "{report:?}");
    assert!(
        report.unread.first[0]
            .because
            .ends_with("no import waits for it")
    );
}

#[test]
fn should_stay_small_when_a_cache_is_hostile() {
    // given: many of each kind, with names as long as they get and of characters that do not print
    let files = Arc::new(MemoryLibraryFiles::default());
    let long = ["\u{1b}[2J"; 60].concat();
    let long = [long.as_str(); 12].join("/");
    for n in 0..100 {
        files.write(&root(), &format!("a/{long}/{n}.jar"), b"none");
        files.write(&root(), &format!("b/{long}/{n}.jar"), text(&[T]).as_bytes());
        files.link(&root(), &format!("c/{long}/{n}"));
    }
    let mut reader = over(&files, RunCaps::default());
    // when
    let report = look(&mut reader);
    // then
    for few in [&report.unread, &report.copies, &report.not_followed] {
        assert_eq!((few.first.len(), few.more), (NAMED, 95));
        for named in &few.first {
            assert!(
                named.path.len() < 600 && named.because.len() < 600,
                "{named:?}"
            );
            assert!(!named.path.contains('\u{1b}'), "{named:?}");
        }
    }
}
