//! What the JARs of the views' class paths say of the library types above the views' own (PROJ-03, plan §5.8): a table in
//! memory, one for all views, and the run that fills it.
//!
//! **What tells it from [`crate::library_names`]:** there every cached version of a library counts together, which only
//! withholds a likely answer. Here a JAR is one that a model of the build names with its digest, and each JAR answers for
//! itself, so that a proof can go through the class path in its order (PROJ-08).
//!
//! **Nothing is known of a JAR** that is missing, unreadable, over a cap or of another digest than the model's. It is
//! never one without types: [`InJar::Unknown`] is told apart from [`InJar::Lacks`].
//!
//! **A JAR is read once by what is in it,** wherever it lies and however many views name it, and again only when its file
//! changed. The model's word for its digest is not taken: each file is hashed, and what is read later is of that file
//! only while its [`FileStat`] is the same, before the read and after it. What a run may take is counted as there
//! ([`RunCaps`]), the bytes that are hashed with the rest.
//!
//! **A file that was just written is not known** ([`SETTLED`]). A write moves the file's times before its bytes are there, so
//! the same stat before and after a read says nothing while the times are new: what was read may be the old bytes. The next
//! run may know it ([`ClassPathNames::again`]). Not seen: a program that writes through a mapping, whose bytes may come long
//! after the times; and a file server whose clock is more than [`SETTLED`] behind ours, for whose files no time is new.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;
use std::time::Duration;

use jfl_domain::{FileUri, RelPath};

use crate::blocking::{BlockingPool, Interrupted};
use crate::clock::WallClock;
use crate::library_files::{LibraryFiles, ReadAt as _};
use crate::library_indexer::{Allowance, JarCaps, JarDigest, LibraryIndexer, LibraryType};
use crate::library_names::{Jars, LibraryCounts, Names, Ports, Run, RunCaps, Said};
use crate::source_tree::FileStat;
use crate::views::FileSeen;

/// How old a file's times must be before the same times mean the same bytes: the coarsest step of a filesystem's times (two
/// seconds, on FAT), and far more than lies between a write's times and its bytes.
pub(crate) const SETTLED: Duration = Duration::from_secs(2);

/// A JAR of a class path, as a model names it.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PathJar {
    /// The directory that its path is below: no link below it is followed.
    pub root: FileUri,
    /// Its path from there.
    pub path: RelPath,
    /// The digest that it had for the build.
    pub digest: JarDigest,
}

/// What is known of a type in one JAR.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InJar<'t> {
    /// The JAR has it, and every version that it has was read.
    Has(&'t LibraryType),
    /// The JAR was read and does not have it.
    Lacks,
    /// Nothing is known: the JAR or the type could not be read, or the run did not ask for the type.
    Unknown,
}

/// What each JAR has of the types that were asked for and of those above them.
#[derive(Debug, Clone, Default)]
pub struct ClassPathNames {
    jars: BTreeMap<PathJar, Arc<Said>>,
    again: usize,
    cut: bool,
}

impl ClassPathNames {
    /// How many of the JARs were written just before they were to be hashed, or meanwhile: nothing is known of them, and a run
    /// after [`SETTLED`] may know them. Not counted: one that changes later in the run, once it is hashed, nor an untouched
    /// copy with the digest of one that is counted. One dated in the future is counted at every run.
    #[must_use]
    pub const fn again(&self) -> usize {
        self.again
    }

    /// Whether a cap of the whole run left something out. The next run may know more, for it need not hash again what this one
    /// did; another is no use once a run that was cut hashed nothing new and knew no more than the one before.
    #[must_use]
    pub const fn cut(&self) -> bool {
        self.cut
    }

    /// What is known of the type `name`, by its binary name (`a/b/C$D`), in `jar`.
    #[must_use]
    pub fn of(&self, jar: &PathJar, name: &str) -> InJar<'_> {
        let Some(said) = self.jars.get(jar) else {
            return InJar::Unknown;
        };
        if let Some(of) = said.read.types.get(name) {
            return InJar::Has(of);
        }
        // The packages have neither the unnamed one nor a name over the cap.
        let package = name.rsplit_once('/').map(|(package, _)| package);
        let package = package.filter(|_| name.len() <= JarCaps::default().name);
        let packages = said.packages.as_ref();
        let no_package = package
            .zip(packages)
            .is_some_and(|(package, all)| !all.contains(package));
        let asked = said.asked.contains(name) && !said.read.unread.contains(name);
        if no_package || asked {
            InJar::Lacks
        } else {
            InJar::Unknown
        }
    }
}

/// Whether the file at a JAR's place had the digest, and what tells it from another file there.
#[derive(Debug, Clone, Copy)]
struct Seen {
    stat: FileStat,
    same: bool,
}

/// What came of the look at the file of a JAR.
#[derive(Debug, Clone, Copy)]
enum Looked {
    Seen(Seen),
    /// Nothing, for it is being written, or just was.
    Again,
    /// Nothing, for the run has too few bytes left.
    Cut,
    /// Nothing.
    Unread,
}

/// Fills the table, and keeps what it read of each JAR until no class path has it.
#[derive(Debug)]
pub struct ClassPathReader<F, I, C> {
    files: F,
    indexer: Arc<I>,
    clock: C,
    caps: RunCaps,
    seen: BTreeMap<PathJar, Seen>,
    jars: Jars<JarDigest>,
}

impl<F: LibraryFiles, I: LibraryIndexer, C: WallClock> ClassPathReader<F, I, C> {
    /// A reader that has read nothing.
    pub fn new(files: F, indexer: I, clock: C) -> Self {
        Self {
            files,
            indexer: Arc::new(indexer),
            clock,
            caps: RunCaps::default(),
            seen: BTreeMap::new(),
            jars: Jars::new(),
        }
    }

    /// The same with other caps.
    #[must_use]
    pub fn with_caps(mut self, caps: RunCaps) -> Self {
        self.caps = caps;
        self
    }

    /// What `jars`, those of every view's class paths together, say of the types `wanted` and of all above them. Its blocking
    /// jobs run on `pool`, one JAR a job.
    ///
    /// [`Interrupted`] when a job broke that is not of one JAR: what was read is then gone, and the next run reads anew.
    ///
    /// Pinned by: `tests/class_path.rs`.
    pub async fn read<P: BlockingPool>(
        &mut self,
        pool: &P,
        jars: BTreeSet<PathJar>,
        wanted: Names,
    ) -> Result<ClassPathNames, Interrupted> {
        let mut caps = self.caps;
        let before = std::mem::take(&mut self.seen);
        let (mut again, mut cut) = (0_usize, false);
        for jar in jars {
            let known = before.get(&jar).copied();
            let given = Allowance::new(0, caps.bytes.min(caps.bytes_of_jar));
            let (left, looked) = self.look(pool, &jar, known, given).await;
            caps.bytes = caps.bytes.saturating_sub(given.less(left).bytes());
            match looked {
                Looked::Seen(seen) => {
                    self.seen.insert(jar, seen);
                }
                Looked::Again => again = again.saturating_add(1),
                Looked::Cut => cut = true,
                Looked::Unread => {}
            }
        }
        // Where to read each: any file with the digest will do.
        let places: BTreeMap<JarDigest, (FileUri, RelPath, FileStat)> = self
            .seen
            .iter()
            .filter(|(_, seen)| seen.same)
            .map(|(jar, seen)| (jar.digest, (jar.root.clone(), jar.path.clone(), seen.stat)))
            .collect();
        let before = std::mem::take(&mut self.jars);
        let digests: Vec<JarDigest> = places.keys().copied().collect();
        let counts = LibraryCounts::default();
        let begin = pool.run(move || Run::begin(before, digests, (wanted.into(), caps, counts)));
        let (run, new) = begin.await?;
        let ports = Ports {
            files: &self.files,
            indexer: &self.indexer,
        };
        let place = |digest: &JarDigest| places.get(digest).cloned();
        let run = ports.fill(pool, run, new, place).await?;
        cut |= run.cut();
        self.jars = pool.run(move || run.kept()).await?;
        let said = |(jar, seen): (&PathJar, &Seen)| {
            let read = self.jars.get(&jar.digest)?;
            let known = seen.same && !read.failed && read.said.packages.is_some();
            known.then(|| (jar.clone(), Arc::clone(&read.said)))
        };
        Ok(ClassPathNames {
            jars: self.seen.iter().filter_map(said).collect(),
            again,
            cut,
        })
    }

    /// Whether the file of `jar` has its digest: as `known` says while the file is the same, else by its bytes.
    async fn look<P: BlockingPool>(
        &self,
        pool: &P,
        jar: &PathJar,
        known: Option<Seen>,
        given: Allowance,
    ) -> (Allowance, Looked) {
        // Before the stat: a write since then is a new one.
        let now = self.clock.now();
        let Ok(file) = self.files.open(&jar.root, &jar.path).await else {
            return (given, Looked::Unread);
        };
        let (indexer, digest, most) = (
            Arc::clone(&self.indexer),
            jar.digest,
            self.caps.bytes_of_jar,
        );
        let job = pool.run(move || {
            let mut left = given;
            let Ok(stat) = file.stat() else {
                return (left, Looked::Unread);
            };
            // The bytes that are hashed are those that it had when it was opened.
            if stat.size != file.size() || FileSeen::new(Some(stat), now, SETTLED).racy {
                return (left, Looked::Again);
            }
            if let Some(known) = known.filter(|known| known.stat == stat) {
                return (left, Looked::Seen(known));
            }
            if stat.size > most {
                return (left, Looked::Unread);
            }
            if stat.size > given.bytes() {
                return (left, Looked::Cut);
            }
            let looked = match indexer.has_digest(&file, &digest, &mut left) {
                _ if file.stat() != Ok(stat) => Looked::Again,
                Ok(same) => Looked::Seen(Seen { stat, same }),
                Err(_) => Looked::Unread,
            };
            (left, looked)
        });
        // One that broke may have taken all.
        job.await.unwrap_or((Allowance::default(), Looked::Unread))
    }
}
