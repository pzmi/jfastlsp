//! The JARs of a local cache: `LibraryFiles` over the filesystem (PROJ-11, plan §11).
//!
//! Every directory and file is opened below the cache's root through [`Root`], which refuses a link wherever it is on
//! the way, so a directory that is replaced by a link between the listing and the read is refused as well.

use std::fs::File;
use std::os::unix::fs::FileExt as _;

use jfl_application::library_files::{
    LibraryCaps, LibraryFile, LibraryFiles, LibraryListing, PassedOver, ReadAt, is_aar, is_library,
};
use jfl_application::{BlockingPool, FileStat, SourceTreeError};
use jfl_domain::{FileUri, RelPath};
use rustix::fs::{Dir, FileType};

use crate::beneath::Root;
use crate::file::{below_stat, file_stat, map_io, regular};
use crate::{FsConfig, open_root};

/// [`LibraryFiles`] over the filesystem; its blocking jobs run on `P`.
#[derive(Debug)]
pub struct FsLibraryFiles<P> {
    pool: P,
    config: FsConfig,
}

impl<P: BlockingPool> FsLibraryFiles<P> {
    /// An adapter running its blocking jobs on `pool`.
    pub fn new(pool: P, config: FsConfig) -> Self {
        Self { pool, config }
    }
}

/// An open JAR. It keeps no path.
#[derive(Debug)]
pub struct FsLibraryFile {
    file: File,
    size: u64,
}

impl ReadAt for FsLibraryFile {
    fn size(&self) -> u64 {
        self.size
    }

    fn stat(&self) -> Result<FileStat, SourceTreeError> {
        self.file
            .metadata()
            .map(|meta| file_stat(&meta))
            .map_err(|e| map_io(&e))
    }

    fn read_at(&self, to: &mut [u8], at: u64) -> Result<usize, SourceTreeError> {
        if at >= self.size {
            // Far past the end `pread` refuses the offset.
            return Ok(0);
        }
        self.file.read_at(to, at).map_err(|e| map_io(&e))
    }
}

impl<P: BlockingPool> LibraryFiles for FsLibraryFiles<P> {
    type File = FsLibraryFile;

    async fn list(
        &self,
        root: &FileUri,
        caps: LibraryCaps,
    ) -> Result<LibraryListing, SourceTreeError> {
        let (root, config) = (root.clone(), self.config);
        self.pool
            .run(move || Ok(list(&open_root(&root, &config)?, caps)))
            .await?
    }

    async fn open(&self, root: &FileUri, path: &RelPath) -> Result<Self::File, SourceTreeError> {
        let (root, path, config) = (root.clone(), path.clone(), self.config);
        self.pool
            .run(move || open(&open_root(&root, &config)?, &path))
            .await?
    }
}

fn open(root: &Root, path: &RelPath) -> Result<FsLibraryFile, SourceTreeError> {
    let file = root.file(path.as_str()).map_err(|e| map_io(&e))?;
    let meta = file.metadata().map_err(|e| map_io(&e))?;
    regular(&meta)?;
    Ok(FsLibraryFile {
        file,
        size: meta.len(),
    })
}

/// Lists the JARs below `root`, one directory at a time.
///
/// Pinned by the `library_files` contract suite (`tests/library.rs`).
fn list(root: &Root, caps: LibraryCaps) -> LibraryListing {
    let mut out = LibraryListing::default();
    // The directories still to be read, and how deep each is; the root is the empty path.
    let mut left = vec![(String::new(), 0_usize)];
    let (mut read, mut seen) = (0_usize, 0_usize);
    while let Some((path, depth)) = left.pop() {
        read = read.saturating_add(1);
        let Ok(entries) = root.directory(&path).and_then(|dir| Ok(Dir::new(dir)?)) else {
            out.pass_over(&path, PassedOver::Unreadable);
            continue;
        };
        for entry in entries {
            let Ok(entry) = entry else {
                // Nothing says what the rest of the directory holds.
                out.pass_over(&path, PassedOver::Unreadable);
                break;
            };
            let Ok(name) = entry.file_name().to_str() else {
                out.pass_over(&path, PassedOver::Unnamed);
                continue;
            };
            if name == "." || name == ".." {
                continue;
            }
            seen = seen.saturating_add(1);
            if seen > caps.entries {
                out.cut = true;
                left.clear();
                break;
            }
            let below = if path.is_empty() {
                name.to_owned()
            } else {
                format!("{path}/{name}")
            };
            // A filesystem may not say what an entry is; and a JAR is stat'ed in any case.
            let kind = entry.file_type();
            let asked =
                kind == FileType::Unknown || kind == FileType::RegularFile && is_library(name);
            let stat = if asked { root.stat(&below).ok() } else { None };
            let kind = stat
                .as_ref()
                .map_or(kind, |s| FileType::from_raw_mode(s.st_mode));
            match kind {
                FileType::Directory
                    if depth >= caps.depth
                        || read.saturating_add(left.len()) >= caps.directories =>
                {
                    out.cut = true;
                }
                FileType::Directory => left.push((below, depth.saturating_add(1))),
                FileType::RegularFile if is_aar(name) => out.aars = out.aars.saturating_add(1),
                FileType::RegularFile if !is_library(name) => {}
                FileType::RegularFile if out.files.len() >= caps.files => {
                    out.cut = true;
                    left.clear();
                    break;
                }
                FileType::RegularFile => match (RelPath::new(&below), stat) {
                    (Ok(path), Some(stat)) => out.files.push(LibraryFile {
                        path,
                        stat: below_stat(&stat),
                    }),
                    _ => out.pass_over(&below, PassedOver::Unnamed),
                },
                FileType::Symlink => out.pass_over(&below, PassedOver::Link),
                FileType::Unknown => out.pass_over(&below, PassedOver::Unreadable),
                _ => {}
            }
        }
    }
    out.files.sort_unstable_by(|a, b| a.path.cmp(&b.path));
    out
}
