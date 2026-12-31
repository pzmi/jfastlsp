//! The `library_files` contract suite (`jfl_testkit::contracts::library_files`, ver §5) against the filesystem, with
//! `openat2` and without it, and what only a disk has.

#[cfg(test)]
mod support;

use std::fs;
use std::os::unix::fs::symlink;
use std::path::PathBuf;

use jfl_adapter_fs::{FsConfig, FsLibraryFiles};
use jfl_application::library_files::{LibraryCaps, LibraryFiles as _};
use jfl_domain::FileUri;
use jfl_testkit::contracts::library_files::{Fixture, check};
use jfl_testkit::exec::{InlinePool, block_on};
use support::{Scratch, uri, write};

struct Real {
    scratch: Scratch,
    root: PathBuf,
    files: FsLibraryFiles<InlinePool>,
}

impl Real {
    fn new(config: FsConfig) -> Result<Self, String> {
        let scratch = Scratch::new("library");
        let root = scratch.path().join("cache");
        fs::create_dir_all(&root).map_err(|e| e.to_string())?;
        Ok(Self {
            scratch,
            root,
            files: FsLibraryFiles::new(InlinePool, config),
        })
    }
}

impl Fixture for Real {
    type Files = FsLibraryFiles<InlinePool>;

    fn files(&self) -> &Self::Files {
        &self.files
    }

    fn root(&self) -> FileUri {
        uri(&self.root)
    }

    fn linked_root(&self) -> Result<FileUri, String> {
        let link = self.scratch.path().join("link");
        symlink(&self.root, &link).map_err(|e| e.to_string())?;
        Ok(uri(&link))
    }

    fn write(&self, path: &str, bytes: &[u8]) -> Result<(), String> {
        write(&self.root, path, bytes)
    }

    fn write_over(&self, path: &str, bytes: &[u8]) -> Result<(), String> {
        fs::write(self.root.join(path), bytes).map_err(|e| e.to_string())
    }

    fn remove(&self, path: &str) -> Result<(), String> {
        let full = self.root.join(path);
        if full.is_dir() {
            fs::remove_dir_all(full)
        } else {
            fs::remove_file(full)
        }
        .map_err(|e| e.to_string())
    }

    fn link_inside(&self, path: &str, target: &str) -> Result<(), String> {
        symlink(self.root.join(target), self.root.join(path)).map_err(|e| e.to_string())
    }

    fn link_outside(&self, path: &str) -> Result<(), String> {
        let outside = self.scratch.path().join("outside");
        write(&outside, "outside.jar", b"outside")?;
        symlink(&outside, self.root.join(path)).map_err(|e| e.to_string())
    }
}

#[test]
fn should_keep_the_library_files_contract_when_the_filesystem_answers() {
    // given
    let make = || Real::new(FsConfig::default());
    // when
    let violations = check(make);
    // then
    assert!(violations.is_empty(), "{violations:#?}");
}

/// Where the kernel or a sandbox refuses `openat2` each path is walked by hand. A Mac has no such call.
#[cfg(target_os = "linux")]
#[test]
fn should_keep_the_library_files_contract_when_openat2_is_refused() {
    // given
    let config = FsConfig {
        openat2_refused: Some(rustix::io::Errno::PERM),
        ..FsConfig::default()
    };
    // when
    let violations = check(|| Real::new(config));
    // then
    assert!(violations.is_empty(), "{violations:#?}");
}

#[test]
fn should_pass_over_a_directory_when_it_may_not_be_read() {
    use std::os::unix::fs::PermissionsExt as _;

    // given: root may read it all the same, so the count is asked of others alone
    let cache = Real::new(FsConfig::default()).unwrap();
    cache.write("a/a.jar", b"a").unwrap();
    cache.write("b/b.jar", b"b").unwrap();
    let locked = cache.root.join("b");
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o000)).unwrap();
    let refused = fs::read_dir(&locked).is_err();
    // when
    let listing = block_on(cache.files.list(&cache.root(), LibraryCaps::default())).unwrap();
    fs::set_permissions(&locked, fs::Permissions::from_mode(0o755)).unwrap();
    // then
    let (files, passed_over) = if refused { (1, 1) } else { (2, 0) };
    assert_eq!(
        (listing.files.len(), listing.passed_over),
        (files, passed_over)
    );
}
