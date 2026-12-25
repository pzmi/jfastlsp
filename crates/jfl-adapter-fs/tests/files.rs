//! Reads and stats refuse a FIFO without blocking on it (a FIFO opened for reading waits for a
//! writer unless it is opened non-blocking), and a prefetch passes over one; a stale cookie is swept and nothing else; an
//! existing cookie name is left alone; a directory on another device is a gap, not walked.

use std::pin::pin;
use std::task::{Context, Waker};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use jfl_adapter_fs::walk::list_on;
use jfl_adapter_fs::{FsConfig, FsSourceTree};
use jfl_application::NameRules;
use jfl_application::source_tree::{ListMode, MTime, SourceTree, SourceTreeError, UnlistedReason};
use jfl_domain::RelPath;
use jfl_testkit::exec::{GatedPool, InlinePool, block_on};
use jfl_testkit::fixtures::fifo;

#[cfg(test)]
mod support;
use support::{Scratch, uri, write};

#[test]
fn should_refuse_a_fifo_without_blocking_when_it_is_read_or_stated() {
    // given
    let scratch = Scratch::new("fifo");
    let root = scratch.path().join("root");
    write(&root, "A.java", b"class A {}").unwrap();
    fifo(&root.join("Pipe.java")).unwrap();
    let adapter = FsSourceTree::new(InlinePool, FsConfig::default());
    let path = RelPath::new("Pipe.java").unwrap();

    // when
    let read = block_on(adapter.read(&uri(&root), &path, 1024));
    let stat = block_on(adapter.stat(&uri(&root), &path));

    // then
    assert_eq!(read, Err(SourceTreeError::NotAFile));
    assert_eq!(stat, Err(SourceTreeError::NotAFile));
}

#[test]
fn should_not_block_or_follow_when_what_is_above_the_root_is_no_plain_file() {
    // given: a FIFO, a link to a file and a directory, each in a directory above the root
    let scratch = Scratch::new("above");
    let root = scratch.path().join("a/b/c/root");
    write(&root, "A.java", b"class A {}").unwrap();
    write(scratch.path(), "outside", b"x").unwrap();
    fifo(&scratch.path().join("a/b/c/lombok.config")).unwrap();
    let link = scratch.path().join("a/b/lombok.config");
    std::os::unix::fs::symlink(scratch.path().join("outside"), link).unwrap();
    std::fs::create_dir(scratch.path().join("a/lombok.config")).unwrap();
    let adapter = FsSourceTree::new(InlinePool, FsConfig::default());

    // when
    let found = block_on(adapter.read_above(&uri(&root), "lombok.config", 16)).unwrap();

    // then
    assert!(found.starts_with(&[None, None, None]), "{found:?}");
}

#[test]
fn should_look_above_the_root_on_the_pool_when_it_is_asked_what_is_there() {
    // given: a pool that never runs a job
    let scratch = Scratch::new("above-pool");
    let pool = GatedPool::default();
    let adapter = FsSourceTree::new(pool.clone(), FsConfig::default());
    let root = uri(scratch.path());
    let mut look = pin!(adapter.read_above(&root, "lombok.config", 16));

    // when
    let polled = look.as_mut().poll(&mut Context::from_waker(Waker::noop()));

    // then
    assert!(polled.is_pending());
    assert_eq!(pool.started(), 1);
}

#[test]
fn should_tell_a_file_it_may_not_read_from_none_when_it_looks_above_the_root() {
    // given: a directory that may be searched and not listed, and above it a file that may not be read
    let mode = |path: &std::path::Path, mode| {
        std::fs::set_permissions(path, std::os::unix::fs::PermissionsExt::from_mode(mode)).unwrap();
    };
    let scratch = Scratch::new("above-denied");
    let root = scratch.path().join("a/b/root");
    write(&root, "A.java", b"class A {}").unwrap();
    let denied = scratch.path().join("a/lombok.config");
    write(scratch.path(), "a/lombok.config", b"x").unwrap();
    mode(&denied, 0o000);
    mode(&scratch.path().join("a/b"), 0o311);
    // A superuser reads it all the same.
    let readable = std::fs::read(&denied).ok();
    let adapter = FsSourceTree::new(InlinePool, FsConfig::default());

    // when
    let found = block_on(adapter.read_above(&uri(&root), "lombok.config", 16)).unwrap();
    mode(&scratch.path().join("a/b"), 0o755);

    // then: nothing for the first, and the second is there
    assert_eq!(found.first(), Some(&readable));
}

#[test]
fn should_leave_out_the_files_that_do_not_write_a_name_when_it_is_looked_for() {
    // given
    let scratch = Scratch::new("may-write");
    let root = scratch.path().join("root");
    let files: [(&str, &[u8], bool); 7] = [
        ("Money.java", b"class Money {}", true),
        ("After.java", b"class After { MyMoney n; Money m; }", true),
        ("Escaped.java", b"class Escaped { Mon\\u0065y m; }", true),
        (
            "Longer.java",
            b"class Longer { Moneys m; MyMoney n; }",
            false,
        ),
        (
            "Dollar.java",
            b"class Dollar { $Money m; Money_ n; }",
            false,
        ),
        ("Other.java", b"class Other {}", false),
        ("Empty.java", b"", false),
    ];
    let mut paths = Vec::new();
    for (path, bytes, _) in files {
        write(&root, path, bytes).unwrap();
        paths.push(RelPath::new(path).unwrap());
    }
    let adapter = FsSourceTree::new(InlinePool, FsConfig::default());

    // when
    let may = block_on(adapter.may_write(&uri(&root), paths, "Money", 1024));

    // then
    assert_eq!(may, files.map(|(_, _, may)| may));
}

#[test]
fn should_pass_over_a_fifo_without_blocking_when_it_is_prefetched() {
    // given
    let scratch = Scratch::new("fifo-prefetch");
    let root = scratch.path().join("root");
    write(&root, "A.java", b"class A {}").unwrap();
    fifo(&root.join("Pipe.java")).unwrap();
    let adapter = FsSourceTree::new(InlinePool, FsConfig::default());
    let paths = [
        RelPath::new("Pipe.java").unwrap(),
        RelPath::new("A.java").unwrap(),
    ];

    // when
    block_on(adapter.prefetch(&uri(&root), &paths, 1024));
    let read = block_on(adapter.read(&uri(&root), &paths[1], 1024));

    // then
    assert_eq!(read.map(|r| r.bytes), Ok(b"class A {}".to_vec()));
}

#[cfg(test)]
mod given {
    use super::*;

    /// 1970, plus a thousand seconds: long before any cookie a test writes now.
    pub(crate) fn long_ago() -> SystemTime {
        UNIX_EPOCH.checked_add(Duration::from_secs(1000)).unwrap()
    }

    /// Puts `dir` (any directory named `mnt`) on device 2 and everything else on device 1.
    pub(crate) fn mounted(path: &std::path::Path) -> Option<u64> {
        Some(if path.file_name().is_some_and(|n| n == "mnt") {
            2
        } else {
            1
        })
    }
}

#[test]
fn should_sweep_only_stale_regular_cookies_when_a_view_opens() {
    // given
    let scratch = Scratch::new("sweep");
    let root = scratch.path().join("root");
    write(&root, "A.java", b"class A {}").unwrap();
    for name in [
        ".jfl-cookie-d1-7",
        ".jfl-cookie-d2-8",
        ".jfl-cookie-x",
        ".jfl-cookie-d3-9-1",
    ] {
        write(&root, name, b"").unwrap();
    }
    for name in [".jfl-cookie-d1-7", ".jfl-cookie-x", ".jfl-cookie-d3-9-1"] {
        std::fs::File::options()
            .write(true)
            .open(root.join(name))
            .unwrap()
            .set_modified(given::long_ago())
            .unwrap();
    }
    write(&scratch.path().join("outside"), "kept", b"").unwrap();
    std::os::unix::fs::symlink(
        scratch.path().join("outside/kept"),
        root.join(".jfl-cookie-l-1"),
    )
    .unwrap();
    let adapter = FsSourceTree::new(InlinePool, FsConfig::default());
    let before = MTime {
        secs: 1_000_000_000,
        nanos: 0,
    };

    // when
    let removed = block_on(adapter.sweep_cookies(&uri(&root), before)).unwrap();

    // then
    assert_eq!(removed, 2);
    assert!(!root.join(".jfl-cookie-d1-7").exists());
    assert!(!root.join(".jfl-cookie-d3-9-1").exists());
    assert!(
        root.join(".jfl-cookie-d2-8").exists(),
        "a fresh cookie is kept"
    );
    assert!(
        root.join(".jfl-cookie-x").exists(),
        "not a cookie's exact name"
    );
    assert!(std::fs::symlink_metadata(root.join(".jfl-cookie-l-1")).is_ok());
    assert!(scratch.path().join("outside/kept").exists());
}

#[test]
fn should_leave_an_existing_file_alone_when_a_cookie_takes_its_name() {
    // given
    let scratch = Scratch::new("cookie-exists");
    let root = scratch.path().join("root");
    write(&root, ".jfl-cookie-d1-7", b"someone's").unwrap();
    write(&root, ".git", b"gitdir: x").unwrap();
    let adapter = FsSourceTree::new(InlinePool, FsConfig::default());
    let name = RelPath::new(".jfl-cookie-d1-7").unwrap();

    // when
    let written = block_on(adapter.write_cookie(&uri(&root), &name));

    // then
    assert_eq!(
        written,
        Err(SourceTreeError::Io(std::io::ErrorKind::AlreadyExists))
    );
    assert_eq!(
        std::fs::read(root.join(".jfl-cookie-d1-7")).unwrap(),
        b"someone's"
    );
}

#[test]
fn should_report_a_gap_and_not_walk_it_when_a_directory_is_another_filesystem() {
    // given
    let scratch = Scratch::new("mount");
    let root = scratch.path().join("root");
    write(&root, "src/A.java", b"class A {}").unwrap();
    write(&root, "mnt/Remote.java", b"class Remote {}").unwrap();

    // when
    let listing = list_on(
        &root,
        ListMode::Paths,
        NameRules::BYTES,
        &FsConfig::default(),
        given::mounted,
    );

    // then
    let files: Vec<&str> = listing.files.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(files, ["src/A.java"]);
    assert_eq!(listing.unlisted_count, 1);
    assert_eq!(
        listing
            .unlisted
            .first()
            .map(|u| (u.path.as_ref().map(RelPath::as_str), u.why)),
        Some((Some("mnt"), UnlistedReason::OtherFilesystem))
    );
}

#[test]
fn should_name_the_ignore_files_whose_change_may_go_unheard_when_a_tree_is_listed() {
    // given: a plain `.gitignore`, one with a second name that ignores itself, which the walk never
    // yields, and one that is a link
    let scratch = Scratch::new("ignores");
    let root = scratch.path().join("root");
    for dir in ["plain", "hard", "itself"] {
        write(&root, &format!("{dir}/A.java"), b"class A {}").unwrap();
    }
    write(&root, "plain/.gitignore", b"B.java\n").unwrap();
    write(&root, "hard/.gitignore", b"*\n").unwrap();
    std::fs::hard_link(root.join("hard/.gitignore"), scratch.path().join("other")).unwrap();
    std::fs::write(scratch.path().join("all"), b"*\n").unwrap();
    std::os::unix::fs::symlink(scratch.path().join("all"), root.join("itself/.gitignore")).unwrap();

    // when
    let listing = jfl_adapter_fs::walk::list(
        &root,
        ListMode::Paths,
        NameRules::BYTES,
        &FsConfig::default(),
    );

    // then
    let named: Vec<&str> = listing
        .indirect_ignores
        .iter()
        .map(RelPath::as_str)
        .collect();
    assert_eq!(named, ["hard/.gitignore"]);
    let linked: Vec<&str> = listing.linked_ignores.iter().map(RelPath::as_str).collect();
    assert_eq!(linked, ["itself/.gitignore"]);
}

#[test]
fn should_give_no_answer_when_a_root_cannot_be_reached() {
    // given: a root below a link that leads to itself, which is no proof that nothing is there,
    // and one below a file, which is
    let scratch = Scratch::new("root-out-of-reach");
    let looped = scratch.path().join("loop");
    std::os::unix::fs::symlink(&looped, &looped).unwrap();
    write(scratch.path(), "file", b"").unwrap();
    let adapter = FsSourceTree::new(InlinePool, FsConfig::default());

    // when
    let unreachable = block_on(adapter.root_seen(&uri(&looped.join("wt"))));
    let absent = block_on(adapter.root_seen(&uri(&scratch.path().join("file/wt"))));

    // then
    assert!(
        matches!(unreachable, Err(SourceTreeError::Io(_))),
        "{unreachable:?}"
    );
    assert!(absent.is_ok_and(|seen| seen.dir.is_none() && !seen.marked));
}
