//! [`LibraryFiles`] in memory: a map of paths to files and links.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use jfl_application::library_files::{
    LibraryCaps, LibraryFile, LibraryFiles, LibraryListing, PassedOver, ReadAt, is_aar, is_library,
};
use jfl_application::{FileStat, MTime, SourceTreeError};
use jfl_domain::{FileUri, RelPath};

/// What is at a path.
#[derive(Debug, Clone)]
enum Entry {
    File(MemoryFile),
    Link,
}

/// Caches by their roots' paths, each a map of what is below it. A directory is there when something is in it.
#[derive(Debug, Default)]
pub struct MemoryLibraryFiles {
    roots: Mutex<BTreeMap<String, BTreeMap<String, Entry>>>,
    linked: Mutex<BTreeMap<String, String>>,
    writes: AtomicU64,
}

impl MemoryLibraryFiles {
    /// Writes the file `path` below `root`, and the root with it. Each write makes another file.
    pub fn write(&self, root: &FileUri, path: &str, bytes: &[u8]) {
        let inode = self.writes.fetch_add(1, Ordering::Relaxed);
        let file = MemoryFile::numbered(bytes, inode);
        self.put(root, path, Entry::File(file));
    }

    /// Writes over the file `path` below `root`, at `at`: it stays the same file, and one that is open has the new bytes too.
    /// Nothing is there: nothing is written.
    pub fn write_over(&self, root: &FileUri, path: &str, bytes: &[u8], at: MTime) {
        let roots = self.roots.lock().unwrap_or_else(PoisonError::into_inner);
        let entry = roots.get(root.path()).and_then(|entries| entries.get(path));
        if let Some(Entry::File(file)) = entry {
            file.write_over(bytes, at);
        }
    }

    /// Makes `path` below `root` a link, wherever to.
    pub fn link(&self, root: &FileUri, path: &str) {
        self.put(root, path, Entry::Link);
    }

    /// Removes what is at `path` below `root` and in it.
    pub fn remove(&self, root: &FileUri, path: &str) {
        let mut roots = self.roots.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(entries) = roots.get_mut(root.path()) {
            entries.retain(|at, _| {
                below(path, at).is_none_or(|rest| !rest.is_empty() && !rest.starts_with('/'))
            });
        }
    }

    /// Makes `link` another name of `root`.
    pub fn link_root(&self, link: &FileUri, root: &FileUri) {
        let mut linked = self.linked.lock().unwrap_or_else(PoisonError::into_inner);
        linked.insert(link.path().to_owned(), root.path().to_owned());
    }

    fn put(&self, root: &FileUri, path: &str, entry: Entry) {
        let mut roots = self.roots.lock().unwrap_or_else(PoisonError::into_inner);
        let entries = roots.entry(root.path().to_owned()).or_default();
        entries.insert(path.to_owned(), entry);
    }

    fn entries(&self, root: &FileUri) -> Result<BTreeMap<String, Entry>, SourceTreeError> {
        let linked = self.linked.lock().unwrap_or_else(PoisonError::into_inner);
        let root = linked.get(root.path()).map_or(root.path(), String::as_str);
        let roots = self.roots.lock().unwrap_or_else(PoisonError::into_inner);
        roots
            .get(root)
            .cloned()
            .ok_or(SourceTreeError::RootNotFound)
    }
}

/// What of `path` follows `directory`.
fn below<'p>(directory: &str, path: &'p str) -> Option<&'p str> {
    path.strip_prefix(directory)
}

/// The bytes of a file and what a stat says of it.
#[derive(Debug)]
struct Content {
    bytes: Arc<[u8]>,
    stat: FileStat,
}

/// A file of the fake, open: it stays the same one when another takes its place, and has what is written over it.
#[derive(Debug, Clone)]
pub struct MemoryFile {
    content: Arc<Mutex<Content>>,
    /// Its length when it was opened.
    size: u64,
}

impl MemoryFile {
    /// A file of these bytes.
    #[must_use]
    pub fn new(bytes: &[u8]) -> Self {
        Self::numbered(bytes, 0)
    }

    fn numbered(bytes: &[u8], inode: u64) -> Self {
        let never = MTime { secs: 0, nanos: 0 };
        let stat = FileStat {
            size: u64::try_from(bytes.len()).unwrap_or(u64::MAX),
            mtime: never,
            inode,
            ctime: never,
            links: 1,
        };
        let bytes = bytes.into();
        Self {
            content: Arc::new(Mutex::new(Content { bytes, stat })),
            size: stat.size,
        }
    }

    fn content(&self) -> MutexGuard<'_, Content> {
        self.content.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn write_over(&self, bytes: &[u8], at: MTime) {
        let mut content = self.content();
        content.bytes = bytes.into();
        content.stat.size = u64::try_from(bytes.len()).unwrap_or(u64::MAX);
        content.stat.mtime = at;
        content.stat.ctime = at;
    }

    /// The same file, opened now.
    fn opened(&self) -> Self {
        Self {
            content: Arc::clone(&self.content),
            size: self.content().stat.size,
        }
    }
}

impl ReadAt for MemoryFile {
    fn size(&self) -> u64 {
        self.size
    }

    fn stat(&self) -> Result<FileStat, SourceTreeError> {
        Ok(self.content().stat)
    }

    fn read_at(&self, to: &mut [u8], at: u64) -> Result<usize, SourceTreeError> {
        let from = usize::try_from(at).unwrap_or(usize::MAX);
        let bytes = Arc::clone(&self.content().bytes);
        let rest = bytes.get(from..).unwrap_or_default();
        let read = to.iter_mut().zip(rest).map(|(to, from)| *to = *from);
        Ok(read.count())
    }
}

impl LibraryFiles for MemoryLibraryFiles {
    type File = MemoryFile;

    async fn list(
        &self,
        root: &FileUri,
        caps: LibraryCaps,
    ) -> Result<LibraryListing, SourceTreeError> {
        let mut out = LibraryListing::default();
        let mut directories = std::collections::BTreeSet::from([""]);
        let entries = self.entries(root)?;
        for (before, (path, entry)) in entries.iter().enumerate() {
            let on_the_way: Vec<&str> = path
                .match_indices('/')
                .filter_map(|(at, _)| path.get(..at))
                .collect();
            if on_the_way.len() > caps.depth {
                out.cut = true;
                continue;
            }
            directories.extend(on_the_way);
            if directories.len() > caps.directories {
                out.cut = true;
                break;
            }
            // The root is no name of a directory's, and this entry is one more.
            if directories.len().saturating_add(before) > caps.entries {
                out.cut = true;
                break;
            }
            let name = path.rsplit('/').next().unwrap_or(path);
            match entry {
                Entry::Link => out.pass_over(path, PassedOver::Link),
                Entry::File(_) if is_aar(name) => out.aars = out.aars.saturating_add(1),
                Entry::File(_) if !is_library(name) => {}
                Entry::File(_) if out.files.len() >= caps.files => {
                    out.cut = true;
                    break;
                }
                Entry::File(file) => {
                    let path = RelPath::new(path).map_err(|_| SourceTreeError::NotFound)?;
                    out.files.push(LibraryFile {
                        path,
                        stat: file.stat()?,
                    });
                }
            }
        }
        Ok(out)
    }

    async fn open(&self, root: &FileUri, path: &RelPath) -> Result<Self::File, SourceTreeError> {
        let entries = self.entries(root)?;
        match entries.get(path.as_str()) {
            Some(Entry::File(file)) => Ok(file.opened()),
            None if entries
                .keys()
                .any(|at| below(path.as_str(), at).is_some_and(|rest| rest.starts_with('/'))) =>
            {
                Err(SourceTreeError::NotAFile)
            }
            Some(Entry::Link) | None => Err(SourceTreeError::NotFound),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::MemoryLibraryFiles;
    use crate::contracts::library_files::{Fixture, check};
    use jfl_application::MTime;
    use jfl_domain::FileUri;

    struct Memory(MemoryLibraryFiles);

    fn root(name: &str) -> FileUri {
        FileUri::from_path(name).unwrap()
    }

    impl Fixture for Memory {
        type Files = MemoryLibraryFiles;

        fn files(&self) -> &MemoryLibraryFiles {
            &self.0
        }

        fn root(&self) -> FileUri {
            root("/cache")
        }

        fn linked_root(&self) -> Result<FileUri, String> {
            self.0.link_root(&root("/link"), &self.root());
            Ok(root("/link"))
        }

        fn write(&self, path: &str, bytes: &[u8]) -> Result<(), String> {
            self.0.write(&self.root(), path, bytes);
            Ok(())
        }

        fn write_over(&self, path: &str, bytes: &[u8]) -> Result<(), String> {
            let at = MTime { secs: 1, nanos: 0 };
            self.0.write_over(&self.root(), path, bytes, at);
            Ok(())
        }

        fn remove(&self, path: &str) -> Result<(), String> {
            self.0.remove(&self.root(), path);
            Ok(())
        }

        fn link_inside(&self, path: &str, _target: &str) -> Result<(), String> {
            self.0.link(&self.root(), path);
            Ok(())
        }

        fn link_outside(&self, path: &str) -> Result<(), String> {
            self.0.link(&self.root(), path);
            Ok(())
        }
    }

    #[test]
    fn should_keep_the_library_files_contract_when_the_fake_answers() {
        // given
        let make = || Ok(Memory(MemoryLibraryFiles::default()));
        // when
        let violations = check(make);
        // then
        assert!(violations.is_empty(), "{violations:#?}");
    }
}
