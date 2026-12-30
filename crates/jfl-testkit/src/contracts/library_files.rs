//! The `library_files` contract (ver §5, plan §11): a listing names the JARs of classes below a root and stats each; no
//! link below the root is followed, by a listing or an open, whether it was there when the JAR was listed or came
//! since; a root that is itself a link is; a file is read at positions and says 0 past its end; open, it says of itself what the listing said, and what it is after a write; each cap ends the
//! listing and is said. Checked the same way against [`crate::fakes::library_files::MemoryLibraryFiles`] and against
//! `jfl-adapter-fs` (`crates/jfl-adapter-fs/tests/library.rs`).

use jfl_application::SourceTreeError;
use jfl_application::library_files::{
    LibraryCaps, LibraryFiles, LibraryListing, PassedOver, ReadAt as _,
};
use jfl_application::library_report::NAMED;
use jfl_domain::{FileUri, RelPath};

use crate::exec::block_on;

/// A case the implementation failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Violation {
    /// The case's name.
    pub case: &'static str,
    /// What was wrong.
    pub detail: String,
}

/// A cache and the adapter that reads it.
pub trait Fixture {
    /// The adapter.
    type Files: LibraryFiles;

    /// The adapter.
    fn files(&self) -> &Self::Files;

    /// The cache's root.
    fn root(&self) -> FileUri;

    /// A link to the cache's root, outside it.
    fn linked_root(&self) -> Result<FileUri, String>;

    /// Writes the file `path` below the root, with its directories.
    fn write(&self, path: &str, bytes: &[u8]) -> Result<(), String>;

    /// Writes over the file `path` below the root, which stays the same file.
    fn write_over(&self, path: &str, bytes: &[u8]) -> Result<(), String>;

    /// Removes the file or the directory `path` below the root, with what is in it.
    fn remove(&self, path: &str) -> Result<(), String>;

    /// Makes `path` a link to `target`, both below the root.
    fn link_inside(&self, path: &str, target: &str) -> Result<(), String>;

    /// Makes `path` a link to a directory outside the root that has a JAR `outside.jar`.
    fn link_outside(&self, path: &str) -> Result<(), String>;
}

type Case<F> = fn(&F) -> Result<(), String>;

/// Runs every case, each on a fixture of its own; an empty list is a pass.
pub fn check<F: Fixture>(make: impl Fn() -> Result<F, String>) -> Vec<Violation> {
    let cases: [(&'static str, Case<F>); 7] = [
        ("lists_jars_of_classes", lists_jars_of_classes),
        (
            "follows_no_link_below_the_root",
            follows_no_link_below_the_root,
        ),
        (
            "refuses_a_link_made_since_the_listing",
            refuses_a_link_made_since_the_listing,
        ),
        ("reads_at_positions", reads_at_positions),
        ("knows_an_open_file_again", knows_an_open_file_again),
        ("says_that_a_cap_was_reached", says_that_a_cap_was_reached),
        (
            "follows_a_root_that_is_a_link",
            follows_a_root_that_is_a_link,
        ),
    ];
    cases
        .into_iter()
        .filter_map(|(case, run)| {
            let detail = make().and_then(|fixture| run(&fixture)).err()?;
            Some(Violation { case, detail })
        })
        .collect()
}

fn rel(path: &str) -> Result<RelPath, String> {
    RelPath::new(path).map_err(|e| format!("{path:?}: {e}"))
}

fn list(fx: &impl Fixture, root: &FileUri, caps: LibraryCaps) -> Result<LibraryListing, String> {
    block_on(fx.files().list(root, caps)).map_err(|e| format!("list failed: {e}"))
}

fn paths(listing: &LibraryListing) -> Vec<&str> {
    listing.files.iter().map(|f| f.path.as_str()).collect()
}

fn want<T: PartialEq + core::fmt::Debug>(what: &str, got: &T, want: &T) -> Result<(), String> {
    if got == want {
        Ok(())
    } else {
        Err(format!("{what}: {got:?}, want {want:?}"))
    }
}

/// JARs of classes at every depth, by path and with their sizes; nothing else, and nothing passed over.
fn lists_jars_of_classes<F: Fixture>(fx: &F) -> Result<(), String> {
    fx.write("org.b/b/1.0/ab/b-1.0.jar", b"bb")?;
    fx.write("org.a/a/1.0/cd/a-1.0.jar", b"a")?;
    fx.write("org.a/a/1.0/ef/a-1.0-sources.jar", b"s")?;
    fx.write("org.a/a/1.0/01/a-1.0-javadoc.jar", b"j")?;
    fx.write("org.a/a/1.0/23/a-1.0.pom", b"p")?;
    fx.write("top.jar", b"top")?;
    fx.write("org.a/c/1.0/45/c-1.0.aar", b"c")?;
    let listing = list(fx, &fx.root(), LibraryCaps::default())?;
    let sizes: Vec<_> = listing
        .files
        .iter()
        .map(|f| (f.path.as_str(), f.stat.size))
        .collect();
    let all = vec![
        ("org.a/a/1.0/cd/a-1.0.jar", 1),
        ("org.b/b/1.0/ab/b-1.0.jar", 2),
        ("top.jar", 3),
    ];
    want("listed", &sizes, &all)?;
    want("Android's archives", &listing.aars, &1)?;
    want(
        "passed over, cut",
        &(listing.passed_over, listing.cut),
        &(0, false),
    )?;
    let gone = FileUri::from_path(&format!("{}/none", fx.root().path()));
    let gone = gone.map_err(|e| format!("{e:?}"))?;
    let none = block_on(fx.files().list(&gone, LibraryCaps::default()));
    want("no root", &none, &Err(SourceTreeError::RootNotFound))
}

/// A linked directory and a linked JAR, inside the root and out of it, are counted and the first few named, neither listed nor opened.
fn follows_no_link_below_the_root<F: Fixture>(fx: &F) -> Result<(), String> {
    fx.write("d/e/a.jar", b"a")?;
    fx.link_inside("alias", "d")?;
    fx.link_inside("alias.jar", "d/e/a.jar")?;
    fx.link_outside("escape")?;
    let listing = list(fx, &fx.root(), LibraryCaps::default())?;
    want("listed", &paths(&listing), &vec!["d/e/a.jar"])?;
    want("passed over", &listing.passed_over, &3)?;
    let mut named = listing.first_passed_over;
    named.sort_by(|a, b| a.0.cmp(&b.0));
    let links = ["alias", "alias.jar", "escape"].map(|at| (at.to_owned(), PassedOver::Link));
    want("named", &named, &links.to_vec())?;
    for n in 0..NAMED {
        fx.link_inside(&format!("more-{n}"), "d")?;
    }
    let many = list(fx, &fx.root(), LibraryCaps::default())?;
    let (named, all) = (many.first_passed_over.len(), many.passed_over);
    want("named of many", &(named, all), &(NAMED, 8))?;
    for path in ["alias/e/a.jar", "alias.jar", "escape/outside.jar"] {
        let opened = block_on(fx.files().open(&fx.root(), &rel(path)?)).map(|f| f.size());
        want(path, &opened, &Err(SourceTreeError::NotFound))?;
    }
    let directory = block_on(fx.files().open(&fx.root(), &rel("d/e")?)).map(|f| f.size());
    want("a directory", &directory, &Err(SourceTreeError::NotAFile))
}

/// A directory that a link has replaced since the listing is refused as one that always was.
fn refuses_a_link_made_since_the_listing<F: Fixture>(fx: &F) -> Result<(), String> {
    fx.write("d/outside.jar", b"mine")?;
    let listing = list(fx, &fx.root(), LibraryCaps::default())?;
    let [listed] = listing.files.as_slice() else {
        return Err(format!("listed {listing:?}"));
    };
    fx.remove("d")?;
    fx.link_outside("d")?;
    let opened = block_on(fx.files().open(&fx.root(), &listed.path)).map(|f| f.size());
    want("opened", &opened, &Err(SourceTreeError::NotFound))
}

/// Any range, cut short at the end, and 0 from there on.
fn reads_at_positions<F: Fixture>(fx: &F) -> Result<(), String> {
    fx.write("a.jar", b"0123456789")?;
    let file = block_on(fx.files().open(&fx.root(), &rel("a.jar")?)).map_err(|e| e.to_string())?;
    want("the size", &file.size(), &10)?;
    for (at, len, bytes) in [
        (3, 4, &b"3456"[..]),
        (0, 1, b"0"),
        (8, 4, b"89"),
        (10, 4, b""),
        (u64::MAX, 4, b""),
    ] {
        let mut to = vec![0; len];
        let n = file
            .read_at(&mut to, at)
            .map_err(|e| format!("at {at}: {e}"))?;
        to.truncate(n);
        want(&format!("at {at}"), &to.as_slice(), &bytes)?;
    }
    Ok(())
}

/// An open file says of itself what the listing said, and something else once it is another file or was written over; its
/// length stays the one that it was opened with.
fn knows_an_open_file_again<F: Fixture>(fx: &F) -> Result<(), String> {
    let now = || {
        let file = block_on(fx.files().open(&fx.root(), &rel("a.jar")?));
        let of_open = file.and_then(|file| file.stat());
        let listing = list(fx, &fx.root(), LibraryCaps::default())?;
        let listed = listing.files.first().map(|file| file.stat);
        want("an open file", &of_open.ok(), &listed)?;
        listed.ok_or_else(|| "listed nothing".to_owned())
    };
    fx.write("a.jar", b"one")?;
    let first = now()?;
    fx.remove("a.jar")?;
    fx.write("a.jar", b"other")?;
    if now()? == first {
        return Err(format!("another file is taken for the first: {first:?}"));
    }
    let file = block_on(fx.files().open(&fx.root(), &rel("a.jar")?)).map_err(|e| e.to_string())?;
    let before = file.stat();
    fx.write_over("a.jar", b"longer")?;
    if file.stat() == before {
        return Err(format!("a file written over is as it was: {before:?}"));
    }
    want("its stat's length", &file.stat().map(|s| s.size), &Ok(6))?;
    want("its length when opened", &file.size(), &5)
}

/// Each cap ends the listing, which says so; at the cap itself nothing is missing.
fn says_that_a_cap_was_reached<F: Fixture>(fx: &F) -> Result<(), String> {
    fx.write("a/b/a.jar", b"a")?;
    fx.write("a/b/b.jar", b"b")?;
    let just = LibraryCaps {
        files: 2,
        directories: 3,
        depth: 2,
        entries: 4,
    };
    let files = LibraryCaps { files: 1, ..just };
    let directories = LibraryCaps {
        directories: 2,
        ..just
    };
    let depth = LibraryCaps { depth: 1, ..just };
    let entries = LibraryCaps { entries: 3, ..just };
    for (caps, listed, cut) in [
        (just, 2, false),
        (files, 1, true),
        (directories, 0, true),
        (depth, 0, true),
        (entries, 1, true),
    ] {
        let listing = list(fx, &fx.root(), caps)?;
        want(
            &format!("{caps:?}"),
            &(listing.files.len(), listing.cut),
            &(listed, cut),
        )?;
    }
    Ok(())
}

/// A home directory may be a link, and a cache moved to another disk.
fn follows_a_root_that_is_a_link<F: Fixture>(fx: &F) -> Result<(), String> {
    fx.write("a/a.jar", b"a")?;
    let root = fx.linked_root()?;
    want(
        "listed",
        &paths(&list(fx, &root, LibraryCaps::default())?),
        &vec!["a/a.jar"],
    )?;
    let opened = block_on(fx.files().open(&root, &rel("a/a.jar")?)).map(|f| f.size());
    want("opened", &opened, &Ok(1))
}
