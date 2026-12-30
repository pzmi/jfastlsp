//! Whether a model still says what the build would say: the rule of PROJ-01's card, written once.
//!
//! The script lists more than this rule asks for (every file that Git lists, but for the main
//! build's own sources) and knows nothing of it. The rule picks from what Git lists **now**, and a
//! file that it picks and the script did not list makes the model not current: that way a change of
//! the one that forgets the other can only refuse, never pass.
//!
//! **What counts**, below the build's root:
//!
//! 1. outside the source roots: `*.gradle`, `*.gradle.kts`, all below a `gradle/`, `*.properties`,
//!    version catalogs, lock files, the wrapper;
//! 2. all of `buildSrc` and of the included builds, sources too;
//! 3. every `module-info.java`, by its being there: what it says is `javac`'s matter;
//! 4. a file whose name stands on a line with a string in the build's own code ([`Named`]), in a source root too: most files
//!    that a build reads by a fixed name;
//! 5. every `*.jar`, in a source root too, for a build may take all of a directory; and each that the model has on a
//!    class path, whether or not Git lists it;
//! 6. whether or not Git lists it: each build's `local.properties`; each file that the script found named in the build's code; and
//!    what is at a path that the code writes out, from the code's own directory, its build's or the root ([`note_paths`]), so
//!    that one that comes later is seen too. What a build writes below its output directories is not asked for.
//!
//! One that counts and is a symbolic link makes the model not current: what it leads to is not compared. So does a
//! project whose directory holds no file that Git lists, a repository of its own or one behind a link; and so do JARs that
//! are more than [`JARS_LIMIT`] together, of which some are not read.
//!
//! What it cannot see is the premise of ADR 0048: an environment variable, the network, a name that the build computes, a file
//! above the root.

use core::hash::{Hash, Hasher as _};
use core::time::Duration;
use std::collections::{BTreeMap, BTreeSet};
use std::hash::DefaultHasher;
use std::sync::Arc;

use jfl_domain::{FileUri, RelPath};

use super::sources::{UnlistedSources, Walker};
use super::{
    Content, ModelRefused, NearDir, PathEntry, Place, ProjectModel, ProjectModelSource, RunInputs,
};
use crate::blocking::BlockingPool;
use crate::clock::WallClock;
use crate::repo_probe::AllFiles;
use crate::source_tree::{
    BUILD_FILES, BUILD_OUTPUT_DIRS, FileStat, MTime, TOOL_STATE_DIRS, is_told_of,
};
use crate::views::FileSeen;

/// How many files one job reads: a pool thread is not held for all of them, nor all their text in
/// memory.
const BATCH: usize = 32;
/// How many files one job stats.
const STAT_BATCH: usize = 1024;
/// How many bytes of JARs a look reads in one worktree. They are taken by path, the known ones too, so that every look at the
/// same files leaves out the same.
///
/// Pinned by: `crates/jfl-application/tests/project_model/looks.rs`.
pub const JARS_LIMIT: u64 = 2 * 1024 * 1024 * 1024;
/// The most reasons kept; [`Standing::NotCurrent`] counts the rest.
pub const MAX_REASONS: usize = 8;

/// Why a model is not current.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stale {
    /// The file holds something else now.
    Changed(RelPath),
    /// The file was not there when the script ran, or the script did not list it.
    Added(RelPath),
    /// The file is gone, or Git no longer lists it.
    Removed(RelPath),
    /// The file changed while the script ran.
    ChangedDuringTheRun(RelPath),
    /// The file is too large for the script to have digested it.
    TooLarge(RelPath),
    /// An included build that Git lists no file of here: outside the root, or a repository of its
    /// own.
    BuildElsewhere(Place),
    /// A project that Git lists no file of here, though its directory was there.
    ProjectElsewhere(Place),
    /// The file is a symbolic link, and what it leads to is not compared.
    Link(RelPath),
    /// So many JARs are not compared: with them it would be more than [`JARS_LIMIT`].
    JarsLeftOut(u64),
    /// So many files have a name that is no text, so that what they are is not known.
    Unnamed(u64),
    /// A file of the user's own Gradle settings changed, came or went.
    Settings(FileUri),
}

/// Whether a model is current.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Standing {
    /// Nothing that counts changed.
    Current,
    /// It says what the build was given then, not now.
    NotCurrent {
        /// Why, sorted, at most [`MAX_REASONS`].
        reasons: Box<[Stale]>,
        /// How many more there are.
        more: usize,
    },
}

impl Standing {
    fn of(stale: BTreeSet<Stale>) -> Self {
        if stale.is_empty() {
            return Self::Current;
        }
        let more = stale.len().saturating_sub(MAX_REASONS);
        Self::NotCurrent {
            reasons: stale.into_iter().take(MAX_REASONS).collect(),
            more,
        }
    }

    /// The same, where these files of the user's own settings changed too
    /// ([`OutsideChanges::user`](super::OutsideChanges::user), sorted).
    #[must_use]
    pub fn with_settings(self, changed: &[FileUri]) -> Self {
        let (reasons, more) = match self {
            Self::Current => (Box::default(), 0),
            Self::NotCurrent { reasons, more } => (reasons, more),
        };
        let all: Vec<Stale> = reasons
            .into_iter()
            .chain(changed.iter().cloned().map(Stale::Settings))
            .collect();
        if all.is_empty() {
            return Self::Current;
        }
        Self::NotCurrent {
            more: more.saturating_add(all.len().saturating_sub(MAX_REASONS)),
            reasons: all.into_iter().take(MAX_REASONS).collect(),
        }
    }
}

/// The files of one build in one worktree, as Git lists them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Listed {
    /// Tracked and untracked, ignored ones left out; relative to the build's root, sorted, each once.
    files: Box<[RelPath]>,
    /// How many have no [`RelPath`]: any of them may be one that counts.
    unrepresentable: u64,
}

impl Listed {
    /// These files, given from the build's root, and so many whose names are no text.
    #[must_use]
    pub fn new(files: impl IntoIterator<Item = RelPath>, unrepresentable: u64) -> Self {
        let mut files: Vec<RelPath> = files.into_iter().collect();
        files.sort_unstable();
        files.dedup();
        Self {
            files: files.into_boxed_slice(),
            unrepresentable,
        }
    }

    /// Those of a worktree's files that are below its directory `dir` (`""` for all of them).
    #[must_use]
    pub fn below(all: &AllFiles, dir: &str) -> Self {
        let below = |path: &RelPath| match dir {
            "" => Some(path.clone()),
            _ => RelPath::new(path.as_str().strip_prefix(dir)?.strip_prefix('/')?).ok(),
        };
        Self::new(all.files.iter().filter_map(below), all.unrepresentable)
    }

    /// How many have no [`RelPath`].
    #[must_use]
    pub const fn unrepresentable(&self) -> u64 {
        self.unrepresentable
    }

    /// Those of `builds` that are here, by their directories; the others are those that
    /// Git lists nothing of.
    fn builds<'a>(&self, builds: &'a [Place]) -> (Vec<&'a str>, Vec<&'a Place>) {
        let mut here = Vec::new();
        let mut elsewhere = Vec::new();
        for build in builds {
            match build {
                Place::Inside(dir) if self.any_below(dir.as_str()) => here.push(dir.as_str()),
                Place::Root => {}
                _ => elsewhere.push(build),
            }
        }
        (here, elsewhere)
    }

    fn any_below(&self, dir: &str) -> bool {
        // `dir/` sorts after `dir` and what continues it with a character below `/`.
        let first = format!("{dir}/");
        let at = self.files.partition_point(|path| path.as_str() < &*first);
        let next = self.files.get(at);
        next.is_some_and(|path| path.as_str().starts_with(&first))
    }
}

/// What a file held, short: 16 bytes of its digest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Mark([u8; 16]);

impl Mark {
    const NOTHING: Self = Self([0; 16]);
    /// Of a JAR over [`JARS_LIMIT`].
    const LEFT_OUT: Self = Self(*b"a jar left out  ");
    const A_LINK: [u8; 8] = *b"a link: ";

    fn of(content: Option<&Content>) -> Self {
        let mut mark = [0; 16];
        match content {
            None => return Self::NOTHING,
            Some(Content::Digest(digest)) => {
                for (to, from) in mark.iter_mut().zip(digest.0) {
                    *to = from;
                }
            }
            Some(other) => {
                let (kind, value) = match other {
                    Content::Size(size) => (*b"a size: ", *size),
                    Content::Link(target) => (Self::A_LINK, hash(target)),
                    Content::Digest(_) => return Self::NOTHING,
                };
                for (to, from) in mark
                    .iter_mut()
                    .zip(kind.into_iter().chain(value.to_le_bytes()))
                {
                    *to = from;
                }
            }
        }
        Self(mark)
    }

    fn is_link(self) -> bool {
        self.0.starts_with(&Self::A_LINK)
    }
}

/// Equal hashes are taken for equal values, among some thousands of a user's own: names and stats.
fn hash<T: Hash + ?Sized>(value: &T) -> u64 {
    let mut hasher = DefaultHasher::new();
    value.hash(&mut hasher);
    hasher.finish()
}

#[derive(Debug, Clone, Copy)]
struct SeenFile {
    path: u64,
    /// `None` when the file was written so shortly before that it may be written again with the same
    /// stat (Git's racy rule): the next look reads it.
    stat: Option<u64>,
    holds: Mark,
}

/// What a look at a build's files in one worktree saw: 40 bytes for each file that counts, and 8 for
/// each word of the build's own code. It holds no model and no text.
#[derive(Debug, Default)]
pub struct Seen {
    /// By path.
    files: Box<[SeenFile]>,
    named: Named,
    /// How many of the files are the build's own code.
    code: usize,
    aside: Aside,
}

/// The files among those that a look read of which no event of the view's watch may tell, each with its stat then: an answer
/// that rests on the look stats them again.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Aside {
    These {
        files: Box<[(RelPath, u64)]>,
        /// Where files may come that were not there: a directory's stat changes with every entry that comes or goes.
        dirs: Box<[(Box<str>, u64)]>,
    },
    /// One was written so shortly before that its stat proves nothing.
    Racy,
    /// They are more than [`MAX_ASIDE`].
    TooMany,
}

impl Default for Aside {
    fn default() -> Self {
        Self::These {
            files: Box::default(),
            dirs: Box::default(),
        }
    }
}

/// The most files and directories that an answer stats for what it rests on: 1 to 2 µs each, as many as a pin stats at most.
pub const MAX_ASIDE: usize = 4096;

impl Aside {
    fn of<'a>(
        files: impl Iterator<Item = (&'a RelPath, &'a Now)>,
        near: &[Near],
        listed: &Listed,
        late_events: bool,
    ) -> Self {
        let mut dirs: BTreeMap<&str, u64> = BTreeMap::new();
        for near in near {
            let Some((dir, stat)) = &near.there else {
                return Self::Racy;
            };
            let git_lists = dir.is_empty() || listed.any_below(dir);
            if !late_events && comes_heard(dir, git_lists) {
                continue;
            }
            let Some(stat) = stat else {
                return Self::Racy;
            };
            dirs.insert(dir, *stat);
        }
        let mut these = Vec::new();
        for (path, now) in files {
            // A JAR on a class path is read whether or not Git lists it.
            let git_lists = listed.files.binary_search(path).is_ok();
            // A file with another name is written through that name, and its directory may have no watch.
            if !late_events && now.links <= 1 && is_told_of(path, git_lists) {
                continue;
            }
            let Some(stat) = now.file.stat else {
                return Self::Racy;
            };
            if these.len() >= MAX_ASIDE {
                return Self::TooMany;
            }
            these.push((path.clone(), stat));
        }
        if these.len().saturating_add(dirs.len()) > MAX_ASIDE {
            return Self::TooMany;
        }
        Self::These {
            files: these.into_boxed_slice(),
            dirs: dirs
                .into_iter()
                .map(|(dir, stat)| (dir.into(), stat))
                .collect(),
        }
    }
}

/// Whether every file that comes right below the directory `dir` is told of, as one that is there is. `git_lists`: Git lists
/// something below it.
fn comes_heard(dir: &str, git_lists: bool) -> bool {
    let entry = match dir {
        "" => RelPath::new("a"),
        dir => RelPath::new(&format!("{dir}/a")),
    };
    entry.is_ok_and(|entry| is_told_of(&entry, git_lists))
}

/// The directories that hold what Git lists, and whose changes no event tells of: a build's output that Git does not ignore, and
/// one that is only named so. What comes there may count.
fn unheard(listed: &Listed) -> BTreeSet<&str> {
    let mut dirs = BTreeSet::new();
    for path in listed.files.iter().filter(|path| !is_told_of(path, true)) {
        let mut dir = path.directory();
        while !dir.is_empty() && !comes_heard(dir, true) && dirs.insert(dir) {
            dir = dir.rsplit_once('/').map_or("", |(above, _)| above);
        }
    }
    dirs
}

/// The nearest directory above files that were not there, and its stat before they were looked for.
struct Near {
    dir: Box<str>,
    /// `None` where that cannot be said; the stat is as [`SeenFile::stat`].
    there: Option<(Box<str>, Option<u64>)>,
}

/// What a look asks for beside the build's own code.
struct Rest {
    paths: Arc<[RelPath]>,
    /// The directories in which more may come that counts, and that no event may tell of: of those that are in no `always`,
    /// only where a file was looked for that is not there.
    dirs: Arc<[Box<str>]>,
    always: BTreeSet<Box<str>>,
}

impl Seen {
    fn file(&self, path: &RelPath) -> Option<&SeenFile> {
        let path = hash(path.as_str());
        let at = self.files.binary_search_by_key(&path, |file| file.path);
        self.files.get(at.ok()?)
    }

    fn holds(&self, path: &RelPath) -> Mark {
        self.file(path).map_or(Mark::NOTHING, |file| file.holds)
    }

    /// How many bytes it takes.
    #[must_use]
    pub fn held_bytes(&self) -> usize {
        let aside = match &self.aside {
            Aside::These { files, dirs } => {
                let files = files.iter().map(|(path, _)| path.as_str());
                let all = files.chain(dirs.iter().map(|(dir, _)| &**dir));
                all.map(|path| path.len().saturating_add(size_of::<(RelPath, u64)>()))
                    .sum()
            }
            Aside::Racy | Aside::TooMany => 0,
        };
        size_of_val(&*self.files)
            .saturating_add(size_of_val(&*self.named.words))
            .saturating_add(size_of_val(&*self.named.paths))
            .saturating_add(
                self.named
                    .paths
                    .iter()
                    .map(|path| path.as_str().len())
                    .sum(),
            )
            .saturating_add(aside)
    }
}

/// A file as its stat tells it, and what it held where `last` saw it with that very stat.
struct Now {
    file: SeenFile,
    known: bool,
    there: bool,
    size: u64,
    links: u64,
}

impl Now {
    fn of(path: &RelPath, seen: FileSeen, last: &Seen) -> Self {
        let stat = hash(&seen.stat);
        let was = last.file(path).filter(|was| was.stat == Some(stat));
        Self {
            file: SeenFile {
                path: hash(path.as_str()),
                stat: (!seen.racy).then_some(stat),
                holds: was.map_or(Mark::NOTHING, |was| was.holds),
            },
            known: was.is_some(),
            there: seen.stat.is_some(),
            size: seen.stat.map_or(0, |stat| stat.size),
            links: seen.stat.map_or(1, |stat| stat.links),
        }
    }
}

/// Leaves out of `files`, which are at `paths`, the JARs with which it would be more than [`JARS_LIMIT`]. One that was left out
/// before and is not now is not known.
fn leave_jars_out(paths: &[RelPath], files: &mut [Now]) {
    let mut sum = 0_u64;
    let jars = paths.iter().zip(files);
    for (_, now) in jars.filter(|(path, _)| path.file_name().ends_with(".jar")) {
        let with = sum.saturating_add(now.size);
        let was_out = now.file.holds == Mark::LEFT_OUT;
        if with > JARS_LIMIT {
            now.known &= was_out;
            now.file.holds = Mark::LEFT_OUT;
        } else {
            if was_out {
                (now.known, now.file.holds) = (false, Mark::NOTHING);
            }
            sum = with;
        }
    }
}

/// What looks at files: their source, the clock that their times are held against, and where the
/// work runs that is more than a moment's.
#[derive(Debug)]
pub struct Looker<S, C, P> {
    /// Where the files are.
    pub source: S,
    /// Read before every stat.
    pub clock: C,
    /// Where the rule is asked of every file.
    pub pool: P,
    /// [`StatRecord::settled_before`](crate::StatRecord::settled_before)'s.
    pub granularity: Duration,
    /// Whether an event may come later than one of a later write: then each file that counts is stat'ed again by the answer
    /// that rests on it, not only those that the watch does not cover.
    pub late_events: bool,
}

impl<S: ProjectModelSource, C: WallClock, P: BlockingPool> Looker<S, C, P> {
    /// Looks at the files that count for the build at `root`: at their stats, and into those that
    /// are not as `last` saw them. `parts` are those of the models that it is to be compared with ([`Parts::of`]). Gives `last` itself back when nothing changed, came or went.
    ///
    /// A change of the build's own code reads all of that code, for what it names.
    ///
    /// Pinned by: `crates/jfl-application/tests/project_model/looks.rs`, and with files on a disk
    /// `crates/jfl-adapter-gradle/tests/model/current.rs`.
    pub async fn look(
        &self,
        root: &FileUri,
        listed: &Arc<Listed>,
        parts: Arc<Parts>,
        last: Option<&Arc<Seen>>,
    ) -> Result<Arc<Seen>, ModelRefused> {
        let nothing = Arc::default();
        let was = last.unwrap_or(&nothing);
        let of_code = {
            let (listed, parts) = (Arc::clone(listed), Arc::clone(&parts));
            move || {
                let builds: Vec<&str> = parts.builds.iter().map(RelPath::as_str).collect();
                let code = listed
                    .files
                    .iter()
                    .filter(|path| counts(path, &builds) && is_code(path, &builds));
                code.cloned().collect::<Arc<[RelPath]>>()
            }
        };
        let code = self.pool.run(of_code).await?;
        let mut files = self.stats(root, &code, was).await?;
        let same_code =
            last.is_some() && was.code == code.len() && files.iter().all(|now| now.known);
        let named = if same_code {
            None
        } else {
            Some(self.words(root, &code, &mut files, &parts.builds).await?)
        };
        let named = Arc::new(named);

        let late_events = self.late_events;
        let of_rest = {
            let (listed, was, named) = (Arc::clone(listed), Arc::clone(was), Arc::clone(&named));
            let code = Arc::clone(&code);
            move || {
                let builds: Vec<&str> = parts.builds.iter().map(RelPath::as_str).collect();
                let named = named.as_ref().as_ref().unwrap_or(&was.named);
                let rest = listed.files.iter().filter(|path| {
                    if counts(path, &builds) {
                        !is_code(path, &builds)
                    } else {
                        named.names(path)
                    }
                });
                // The code itself is looked at already.
                let written = named.paths.iter().filter(|path| !is_code(path, &builds));
                let rest: BTreeSet<&RelPath> = rest.chain(&parts.besides).chain(written).collect();
                let mut dirs = unheard(&listed);
                let always = dirs.iter().map(|dir| (*dir).into()).collect();
                if late_events {
                    dirs.insert("");
                    dirs.extend(parts.projects.iter().map(RelPath::as_str));
                    dirs.extend(
                        code.iter()
                            .chain(rest.iter().copied())
                            .map(RelPath::directory),
                    );
                } else {
                    let unlisted = |path: &&RelPath| listed.files.binary_search(path).is_err();
                    dirs.extend(
                        rest.iter()
                            .copied()
                            .filter(unlisted)
                            .map(RelPath::directory),
                    );
                }
                Rest {
                    dirs: dirs.into_iter().map(Into::into).collect(),
                    paths: rest.into_iter().cloned().collect(),
                    always,
                }
            }
        };
        let Rest {
            paths,
            dirs,
            always,
        } = self.pool.run(of_rest).await?;
        // Before the files: what comes later changes its directory's stat.
        let mut near = self.nearest(root, dirs).await?;
        let others = self.stats(root, &paths, was).await?;
        let of_aside = {
            let (listed, code) = (Arc::clone(listed), Arc::clone(&code));
            move || {
                let all = paths.iter().zip(others);
                let (here, gone): (Vec<_>, Vec<_>) = all.partition(|(_, now)| now.there);
                if !late_events {
                    let empty: BTreeSet<&str> =
                        gone.iter().map(|(path, _)| path.directory()).collect();
                    near.retain(|near| empty.contains(&*near.dir) || always.contains(&near.dir));
                }
                let (rest, mut others): (Vec<RelPath>, Vec<Now>) = here
                    .into_iter()
                    .map(|(path, now)| (path.clone(), now))
                    .unzip();
                leave_jars_out(&rest, &mut others);
                let all = code.iter().chain(&rest).zip(files.iter().chain(&others));
                let aside = Aside::of(all, &near, &listed, late_events);
                (files, rest, others, aside)
            }
        };
        let (files, rest, mut others, aside) = self.pool.run(of_aside).await?;
        let count = files.len().saturating_add(others.len());
        // With every file as it was, Git may list another set of them: then another set is told of.
        let same_files =
            same_code && was.files.len() == count && others.iter().all(|now| now.known);
        if same_files && was.aside == aside {
            return Ok(Arc::clone(was));
        }
        self.read(root, &rest, &mut others).await?;

        let (was, code) = (Arc::clone(was), code.len());
        let seen = self.pool.run(move || {
            let all = files.into_iter().chain(others).map(|now| now.file);
            let mut files: Box<[SeenFile]> = all.collect();
            files.sort_unstable_by_key(|file| file.path);
            let named = Arc::into_inner(named).flatten();
            Arc::new(Seen {
                files,
                named: named.unwrap_or_else(|| was.named.clone()),
                code,
                aside,
            })
        });
        Ok(seen.await?)
    }

    /// The sources of the build of `model` at `root` that are not among the `listed` ([`super::sources`]), read again where they are not as
    /// in `last`.
    pub(super) async fn sources(
        &self,
        root: &FileUri,
        listed: &Listed,
        model: &ProjectModel,
        last: &UnlistedSources,
    ) -> Result<UnlistedSources, ModelRefused> {
        let walker = Walker {
            source: &self.source,
            clock: &self.clock,
            pool: &self.pool,
            granularity: self.granularity,
        };
        let lists = |path: &RelPath| listed.files.binary_search(path).is_ok();
        walker.walk(root, model, lists, last).await
    }

    async fn nearest(
        &self,
        root: &FileUri,
        dirs: Arc<[Box<str>]>,
    ) -> Result<Vec<Near>, ModelRefused> {
        let at = self.clock.now();
        let there = match dirs.is_empty() {
            true => Box::default(),
            false => self.source.nearest(root, Arc::clone(&dirs)).await?,
        };
        let seen = |stat| {
            let seen = FileSeen::new(Some(stat), at, self.granularity);
            (!seen.racy).then(|| hash(&seen.stat))
        };
        let all = dirs.iter().zip(there).map(|(dir, there)| Near {
            dir: dir.clone(),
            there: there.map(|(at, stat)| (at, seen(stat))),
        });
        Ok(all.collect())
    }

    async fn stats(
        &self,
        root: &FileUri,
        paths: &Arc<[RelPath]>,
        last: &Seen,
    ) -> Result<Vec<Now>, ModelRefused> {
        let mut all = Vec::with_capacity(paths.len());
        for batch in paths.chunks(STAT_BATCH) {
            let at: MTime = self.clock.now();
            let stats: Box<[Option<FileStat>]> = self.source.stats(root, batch.into()).await?;
            all.extend(batch.iter().zip(stats).map(|(path, stat)| {
                Now::of(path, FileSeen::new(stat, at, self.granularity), last)
            }));
        }
        Ok(all)
    }

    /// Reads those of `paths` that are not known and not left out.
    async fn read(
        &self,
        root: &FileUri,
        paths: &[RelPath],
        files: &mut [Now],
    ) -> Result<(), ModelRefused> {
        let mut unknown: Vec<(&RelPath, &mut Now)> = paths
            .iter()
            .zip(files)
            .filter(|(_, now)| !now.known && now.file.holds != Mark::LEFT_OUT)
            .collect();
        for batch in unknown.chunks_mut(BATCH) {
            let asked: Arc<[RelPath]> = batch.iter().map(|(path, _)| (*path).clone()).collect();
            let found = self.source.contents(root, asked, false).await?;
            for ((_, now), found) in batch.iter_mut().zip(found) {
                now.file.holds = Mark::of(found.content.as_ref());
            }
        }
        Ok(())
    }

    /// Reads all of `code`, for its words.
    async fn words(
        &self,
        root: &FileUri,
        code: &[RelPath],
        files: &mut [Now],
        builds: &[RelPath],
    ) -> Result<Named, ModelRefused> {
        let builds: Arc<[RelPath]> = builds.into();
        let (mut words, mut paths) = (BTreeSet::new(), BTreeSet::new());
        for (batch, files) in code.chunks(BATCH).zip(files.chunks_mut(BATCH)) {
            let found = self.source.contents(root, batch.into(), true).await?;
            for (now, found) in files.iter_mut().zip(&found) {
                now.file.holds = Mark::of(found.content.as_ref());
            }
            let (batch, builds): (Arc<[RelPath]>, _) = (batch.into(), Arc::clone(&builds));
            let look = move || {
                for (path, found) in batch.iter().zip(&found) {
                    let Some(text) = found.text.as_deref() else {
                        continue;
                    };
                    note_words(text, &mut words);
                    let builds = builds.iter().map(RelPath::as_str);
                    let builds = builds.filter(|dir| below(path.as_str(), dir));
                    let from: BTreeSet<&str> = builds.chain(["", path.directory()]).collect();
                    note_paths(text, &from, &mut paths);
                }
                (words, paths)
            };
            (words, paths) = self.pool.run(look).await?;
        }
        Ok(Named {
            words: words.into_iter().collect(),
            paths: paths.into_iter().collect(),
        })
    }
}

/// What a look at a build has to know of the models that it is compared with: all below the root, each once, sorted.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Parts {
    /// The included builds.
    builds: Box<[RelPath]>,
    /// The projects' directories.
    projects: Box<[RelPath]>,
    /// What is compared whether or not Git lists it: the JARs on class paths ([`PathEntry::compared_inside`]), [`locals`], and
    /// what the script found named.
    besides: Box<[RelPath]>,
}

impl Parts {
    pub(super) const fn builds(&self) -> &[RelPath] {
        &self.builds
    }

    /// Those of `models`.
    #[must_use]
    pub fn of<'a>(models: impl IntoIterator<Item = &'a ProjectModel>) -> Arc<Self> {
        let inside = |place: &'a Place| match place {
            Place::Inside(dir) => Some(dir),
            _ => None,
        };
        let (mut builds, mut projects) = (BTreeSet::new(), BTreeSet::new());
        let mut besides = BTreeSet::new();
        for model in models {
            builds.extend(model.builds.iter().filter_map(inside));
            projects.extend(model.projects.iter().filter_map(inside));
            let compared = model.entries.iter().filter_map(PathEntry::compared_inside);
            besides.extend(compared.map(|(path, _)| path.clone()));
            besides.extend(locals(model));
            besides.extend(model.unlisted.iter().map(|file| file.path.clone()));
        }
        Arc::new(Self {
            builds: builds.into_iter().cloned().collect(),
            projects: projects.into_iter().cloned().collect(),
            besides: besides.into_iter().collect(),
        })
    }
}

/// The `local.properties` of each build that `model` is of, there or not: plugins read it, by custom, and Git is told to ignore it.
fn locals(model: &ProjectModel) -> impl Iterator<Item = RelPath> {
    let at = |build: &Place| match build {
        Place::Root => RelPath::new("local.properties").ok(),
        Place::Inside(dir) => RelPath::new(&format!("{dir}/local.properties")).ok(),
        Place::Outside(_) => None,
    };
    core::iter::once(&Place::Root)
        .chain(&model.builds)
        .filter_map(at)
}

/// Whether `model` is current for a build of which Git lists the files `listed`, and whose files that
/// count hold what `seen` says. The build may be another worktree's than the model's: only what the
/// files hold is compared. `inputs` are the model's own. What is outside the build's root is not
/// compared here ([`Standing::with_settings`]).
///
/// Pinned by: `crates/jfl-application/tests/project_model/looks.rs`, and with files on a disk
/// `crates/jfl-adapter-gradle/tests/model/current.rs`.
#[must_use]
pub fn standing(
    model: &ProjectModel,
    inputs: &RunInputs,
    listed: &Listed,
    seen: &Seen,
) -> Standing {
    let mut stale: BTreeSet<Stale> = BTreeSet::new();
    let (builds, elsewhere) = listed.builds(&model.builds);
    let elsewhere = elsewhere.into_iter().cloned();
    stale.extend(elsewhere.map(Stale::BuildElsewhere));
    let (_, elsewhere) = listed.builds(&model.projects);
    let elsewhere = elsewhere
        .into_iter()
        .filter(|at| !model.builds.contains(at));
    stale.extend(elsewhere.cloned().map(Stale::ProjectElsewhere));
    stale.extend(
        Some(listed.unrepresentable)
            .filter(|n| *n > 0)
            .map(Stale::Unnamed),
    );
    let was: BTreeMap<&RelPath, &Content> = inputs
        .inputs
        .iter()
        .chain(&model.unlisted)
        .map(|input| (&input.path, &input.content))
        .collect();
    let counted = |path: &RelPath| counts(path, &builds) || seen.named.names(path);
    for path in listed.files.iter().filter(|path| counted(path)) {
        stale.extend(difference(path, was.get(path).copied(), seen.holds(path)));
    }
    let git_lists = |path: &RelPath| listed.files.binary_search(path).is_ok();
    let locals: Vec<RelPath> = locals(model).collect();
    let unlisted = model.unlisted.iter().map(|file| &file.path);
    let unlisted = unlisted.chain(&locals).chain(&*seen.named.paths);
    let unlisted: BTreeSet<&RelPath> = unlisted.filter(|path| !git_lists(path)).collect();
    for path in &unlisted {
        stale.extend(difference(path, was.get(path).copied(), seen.holds(path)));
    }
    // The rule as it is now, asked of the files that were there then.
    let gone = was
        .keys()
        .filter(|path| !git_lists(path) && !unlisted.contains(*path) && counted(path));
    stale.extend(gone.map(|path| Stale::Removed((*path).clone())));
    let during = inputs
        .changed
        .iter()
        .filter(|path| counted(path) || unlisted.contains(path));
    stale.extend(during.map(|path| Stale::ChangedDuringTheRun(path.clone())));
    for (path, was) in model.entries.iter().filter_map(PathEntry::compared_inside) {
        stale.extend(difference(
            path,
            Some(&Content::Digest(was)),
            seen.holds(path),
        ));
    }
    let jars = model.entries.iter().filter_map(PathEntry::compared_inside);
    let known = jars.map(|(path, _)| path).chain(was.keys().copied());
    let left_out = known.filter(|path| seen.holds(path) == Mark::LEFT_OUT);
    let left_out = left_out.collect::<BTreeSet<_>>().len();
    stale.extend(
        Some(u64::try_from(left_out).unwrap_or(u64::MAX))
            .filter(|n| *n > 0)
            .map(Stale::JarsLeftOut),
    );
    Standing::of(stale)
}

fn difference(path: &RelPath, was: Option<&Content>, now: Mark) -> Option<Stale> {
    match (was, now) {
        // Git lists a tracked file that is deleted, and a submodule; the script leaves both out.
        (None, Mark::NOTHING) => None,
        (None, _) => Some(Stale::Added(path.clone())),
        (Some(_), Mark::NOTHING) => Some(Stale::Removed(path.clone())),
        // By presence alone (rule 3).
        _ if path.file_name() == "module-info.java" => None,
        // Counted by themselves.
        (_, Mark::LEFT_OUT) => None,
        // Of a JAR on a class path the script has the digest of what the link leads to.
        (_, now) if now.is_link() => Some(Stale::Link(path.clone())),
        (Some(Content::Size(_)), _) => Some(Stale::TooLarge(path.clone())),
        (was, now) => (Mark::of(was) != now).then(|| Stale::Changed(path.clone())),
    }
}

fn below(path: &str, dir: &str) -> bool {
    path.strip_prefix(dir)
        .is_some_and(|rest| rest.starts_with('/'))
}

fn in_a_build(path: &RelPath, builds: &[&str]) -> bool {
    let below_one = |path: &str| builds.iter().any(|dir| below(path, dir));
    // A `buildSrc` that is new is in no model yet.
    below(path.as_str(), "buildSrc") || below_one(path.as_str())
}

/// Rules 1 to 3, and the first half of rule 5.
fn counts(path: &RelPath, builds: &[&str]) -> bool {
    let name = path.file_name();
    if name == "module-info.java" || name.ends_with(".jar") || in_a_build(path, builds) {
        return true;
    }
    if in_source_root(path) || is_source(path) {
        return false;
    }
    let ends = [
        ".gradle",
        ".gradle.kts",
        ".properties",
        ".versions.toml",
        ".lockfile",
    ];
    ends.iter().any(|end| name.ends_with(end))
        // A `gradle` or `buildSrc` that Git lists by itself is a link.
        || ["gradlew", "gradlew.bat", "gradle", "buildSrc"].contains(&name)
        || path.directory().split('/').any(|dir| dir == "gradle")
}

/// Below `src/<set>/<kind>/`, as the build conventions lay sources and resources out. A build that
/// puts them elsewhere has more files that count, and no fewer.
pub(crate) fn in_source_root(path: &RelPath) -> bool {
    const KINDS: [&str; 9] = [
        "java",
        "kotlin",
        "groovy",
        "scala",
        "resources",
        "templates",
        "antlr",
        "module",
        "aspectj",
    ];
    let mut parts = path.directory().split('/');
    while let Some(part) = parts.next() {
        if part == "src" {
            let mut ahead = parts.clone();
            let _set = ahead.next();
            if ahead.next().is_some_and(|kind| KINDS.contains(&kind)) {
                return true;
            }
        }
    }
    false
}

/// A source below a `src/`, which the script lists for the main build only where the build's code names it.
fn is_source(path: &RelPath) -> bool {
    let name = path.file_name();
    [".java", ".kt", ".groovy", ".scala"]
        .iter()
        .any(|end| name.ends_with(end))
        && path
            .directory()
            .split('/')
            .any(|directory| directory == "src")
}

/// A build's directory in the view, its included builds, and what a look at it saw.
pub(super) type WithIncluded = (Box<str>, Box<[RelPath]>, Arc<Seen>);

/// The builds that a look at a view read, for what it did not read ([`LookedAt::reads_not`]).
#[derive(Debug, Clone, Default)]
pub struct LookedAt(Box<[WithIncluded]>);

impl LookedAt {
    /// Those in these directories of the view (`""` for its root), each with the included builds of its models, from there, and
    /// with what the look saw, whose code says which names it reads.
    #[must_use]
    pub fn new(builds: impl IntoIterator<Item = WithIncluded>) -> Self {
        Self(builds.into_iter().collect())
    }

    /// Whether the look did not read the file at `path` and would not: below a source root, none of those that count
    /// there, and by no name that the build's code holds. A build may lie in another's source root, so each is asked. Of a file elsewhere only a look knows, by what the
    /// build's code names.
    ///
    /// `true` is said of a file alone: a directory may hold a JAR.
    ///
    /// Pinned by: `project_model::current::tests::should_tell_what_no_look_reads_when_a_file_changes`.
    #[must_use]
    pub fn reads_not(&self, path: &RelPath) -> bool {
        // What makes a directory a build.
        if BUILD_FILES.contains(&path.file_name()) {
            return false;
        }
        self.0.iter().all(|(dir, included, seen)| {
            let below = match &**dir {
                "" => Some(path.clone()),
                dir => {
                    let rest = path.as_str().strip_prefix(dir);
                    rest.and_then(|rest| RelPath::new(rest.strip_prefix('/')?).ok())
                }
            };
            let builds: Vec<&str> = included.iter().map(RelPath::as_str).collect();
            below.is_none_or(|path| {
                (in_source_root(&path) || is_source(&path))
                    && !counts(&path, &builds)
                    && !seen.named.names(&path)
            })
        })
    }
}

/// What an answer that rests on a current model asks of the disk itself, for no event of the view's watch tells of it: the
/// model's own file, the user's Gradle settings, and the files that the watch does not cover.
#[derive(Debug, Clone)]
pub struct Unwatched {
    /// The build that the model is compared with.
    root: FileUri,
    files: Arc<Seen>,
    /// Where the model was made, and its file as it was read.
    model: Arc<ProjectModel>,
    stamp: FileStat,
    sources: Arc<UnlistedSources>,
}

impl Unwatched {
    /// The same, with what the look found in the source directories: without it nothing is known of them.
    #[must_use]
    pub fn with_sources(self, sources: Arc<UnlistedSources>) -> Self {
        Self { sources, ..self }
    }

    /// The sources that Git does not list. They are no part of [`Self::is_as_it_was`]: an answer rests on those of its tests alone.
    pub(super) fn sources(&self) -> &UnlistedSources {
        &self.sources
    }

    /// The build's root.
    pub(super) const fn root(&self) -> &FileUri {
        &self.root
    }

    /// What is to be asked for `model`, which was read from a file with `stamp`, of the build at `root`, of which a look saw `files`.
    #[must_use]
    pub fn new(root: FileUri, files: Arc<Seen>, model: Arc<ProjectModel>, stamp: FileStat) -> Self {
        Self {
            root,
            files,
            model,
            stamp,
            sources: Arc::default(),
        }
    }

    /// Whether all of it is as the look found it. Asked after the answer's cookie was written, so that with what the watch
    /// told until the cookie came back nothing is older than the answer. `false` where that cannot be known.
    ///
    /// A JAR outside the build is not asked for: with another one there the build compiles the same directories.
    ///
    /// Pinned by: `crates/jfl-application/tests/project_model/reads.rs`, and with files on a disk
    /// `crates/jfl-adapter-gradle/tests/model/current.rs`.
    pub async fn is_as_it_was<S: ProjectModelSource>(&self, source: &S) -> bool {
        let Aside::These { files: aside, dirs } = &self.files.aside else {
            return false;
        };
        if !dirs.is_empty() {
            let asked: Arc<[Box<str>]> = dirs.iter().map(|(dir, _)| dir.clone()).collect();
            let Ok(now) = source.nearest(&self.root, asked).await else {
                return false;
            };
            let same = |((dir, was), now): (&(Box<str>, u64), &Option<NearDir>)| {
                let now = now.as_ref();
                now.is_some_and(|(at, stat)| at == dir && hash(&Some(*stat)) == *was)
            };
            if now.len() != dirs.len() || !dirs.iter().zip(&now).all(same) {
                return false;
            }
        }
        let paths: Arc<[RelPath]> = aside.iter().map(|(path, _)| path.clone()).collect();
        if !paths.is_empty() {
            let Ok(now) = source.stats(&self.root, paths).await else {
                return false;
            };
            let same = |((_, was), now): (&(RelPath, u64), &Option<FileStat>)| hash(now) == *was;
            if now.len() != aside.len() || !aside.iter().zip(&now).all(same) {
                return false;
            }
        }
        let stamp = source.stamp(&self.model.root).await;
        let settings = source.settings(Arc::clone(&self.model)).await;
        stamp == Ok(Some(self.stamp)) && settings.is_ok_and(|changed| changed.is_empty())
    }
}

/// The build's own code: its scripts, and the sources of its plugins but for their tests.
fn is_code(path: &RelPath, builds: &[&str]) -> bool {
    let name = path.file_name();
    if name.ends_with(".gradle") || name.ends_with(".gradle.kts") {
        return true;
    }
    let source = [".java", ".kt", ".groovy", ".scala", ".kts"]
        .iter()
        .any(|end| name.ends_with(end));
    let mut parts = path.directory().split('/');
    let of_a_test = parts.any(|part| part == "src")
        && parts
            .next()
            .is_some_and(|set| set.to_ascii_lowercase().ends_with("test"));
    source && in_a_build(path, builds) && !of_a_test
}

/// The words that the build's code holds in its strings, for the files named there (rule 4). All of
/// them, not only today's files' names: a file that is gone is asked for by its name too.
///
/// A line counts when it holds a quote or stands within a triple-quoted string: more than the
/// strings themselves, which would need each language's rules. The mistake is a needless "not
/// current". For the same reason a name that is no single word is taken as named.
#[derive(Debug, Clone, Default)]
struct Named {
    words: Box<[u64]>,
    /// What the code writes out as a path: [`note_paths`].
    paths: Arc<[RelPath]>,
}

fn in_a_word(c: char) -> bool {
    c.is_alphanumeric() || "._-+@".contains(c)
}

impl Named {
    fn names(&self, path: &RelPath) -> bool {
        let name = path.file_name();
        self.words.binary_search(&hash(name)).is_ok() || !name.chars().all(in_a_word)
    }
}

/// Notes every path that `text` writes out in a string, from each of the directories `from`: what stands between two quotes of one
/// line, though it be the text between two strings, with a variable that it begins with (`$rootDir/`) left out. Not what lies in
/// a build's output, and not what is a single word without a dot. The script notes all of these, and more.
fn note_paths(text: &str, from: &BTreeSet<&str>, paths: &mut BTreeSet<RelPath>) {
    /// Characters that no path of a build's code is taken to have.
    const NONE_OF: &str = "$:*?<>|\\{}()=,;\"";
    const LONGEST: usize = 200;
    for line in text.lines() {
        for quote in ['"', '\''] {
            // Neither what is before the first quote nor what is after the last.
            let mut parts = line.split(quote).skip(1).peekable();
            while let Some(part) = parts.next() {
                if parts.peek().is_none() {
                    break;
                }
                let part = match part.split_once('/') {
                    Some((_, rest)) if part.starts_with('$') => rest,
                    _ => part,
                };
                let part = part.trim_start_matches('/');
                if part.len() > LONGEST
                    || !part.contains(['.', '/'])
                    || part.contains(|c: char| c.is_whitespace() || NONE_OF.contains(c))
                {
                    continue;
                }
                let at = from.iter().filter_map(|dir| resolved(dir, part));
                paths.extend(at.filter(|path| {
                    let mut dirs = path.directory().split('/');
                    !dirs.any(|dir| {
                        TOOL_STATE_DIRS.contains(&dir) || BUILD_OUTPUT_DIRS.contains(&dir)
                    })
                }));
            }
        }
    }
}

/// `path` from the directory `dir` below the root, where it stays below it.
fn resolved(dir: &str, path: &str) -> Option<RelPath> {
    let mut parts: Vec<&str> = Vec::new();
    for part in dir.split('/').chain(path.split('/')) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    RelPath::new(&parts.join("/")).ok()
}

/// Notes every word of the lines of `text` that count.
fn note_words(text: &str, words: &mut BTreeSet<u64>) {
    const OPENS: [&str; 2] = ["\"\"\"", "'''"];
    let mut within: Option<&'static str> = None;
    for line in text.lines() {
        let was_within = within.is_some();
        let mut rest = line;
        loop {
            let next = match within {
                Some(end) => rest.split_once(end).map(|(_, after)| (None, after)),
                None => OPENS
                    .iter()
                    .filter_map(|open| Some((rest.find(*open)?, *open)))
                    .min()
                    .and_then(|(_, open)| Some((Some(open), rest.split_once(open)?.1))),
            };
            let Some((state, after)) = next else { break };
            (within, rest) = (state, after);
        }
        if was_within || line.contains(['"', '\'']) {
            for word in line.split(|c| !in_a_word(c)) {
                // A sentence's full stop is no part of a name.
                for word in [word, word.trim_end_matches('.')] {
                    if !word.is_empty() {
                        words.insert(hash(word));
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(text: &str) -> RelPath {
        RelPath::new(text).unwrap()
    }

    /// A second file may come in it within the same step of the clock, and leave the stat as it is.
    #[test]
    fn should_rest_on_no_directory_when_its_stat_says_nothing_yet() {
        // given: a directory that no event tells of, above a file that is not there
        let near = |stat: Option<u64>| {
            [Near {
                dir: "ignored/more".into(),
                there: Some(("ignored".into(), stat)),
            }]
        };

        // when
        let aside = [Some(1), None]
            .map(|stat| Aside::of(core::iter::empty(), &near(stat), &Listed::default(), true));

        // then
        assert!(matches!(&aside[0], Aside::These { dirs, .. } if dirs.len() == 1));
        assert!(matches!(&aside[1], Aside::Racy));
    }

    #[test]
    fn should_count_a_file_when_the_build_may_have_read_it() {
        // given
        let builds = ["inc", "tools/plugins"];
        let counted = [
            "build.gradle",
            "app/build.gradle.kts",
            "gradle/libs.versions.toml",
            "gradle/wrapper/gradle-wrapper.jar",
            "app/gradle/any.txt",
            "app/gradle.lockfile",
            "gradlew",
            "gradle.properties",
            "buildSrc/src/main/java/conv/Conv.java",
            "inc/src/main/resources/x.txt",
            "tools/plugins/README.md",
            "app/src/main/java/module-info.java",
        ];
        let not = [
            "README.md",
            "app/src/main/java/a/A.java",
            "app/src/main/java/org/gradle/A.java",
            "app/src/main/resources/messages.properties",
            "app/src/test/resources/it/build.gradle",
            "app/src/test/resources/it/buildSrc/src/main/java/X.java",
            "included/x.txt",
        ];

        // when
        let count = |text: &&str| counts(&path(text), &builds);

        // then
        assert_eq!(counted.iter().find(|text| !count(text)), None);
        assert_eq!(not.iter().find(|text| count(text)), None);
    }

    #[test]
    fn should_tell_what_no_look_reads_when_a_file_changes() {
        // given: a build that includes another, and one in its test's resources; the first one's code names a file
        let mut words = BTreeSet::new();
        note_words("file('named.txt')", &mut words);
        let seen = Arc::new(Seen {
            named: Named {
                words: words.into_iter().collect(),
                ..Named::default()
            },
            ..Seen::default()
        });
        let looked = LookedAt::new([
            ("".into(), Box::from([path("inc")]), Arc::clone(&seen)),
            (
                "src/test/resources/proj".into(),
                Box::default(),
                Arc::default(),
            ),
        ]);
        let unread = [
            "app/src/main/java/a/A.java",
            "app/src/main/java/a/A.java.tmp.17",
            "app/src/main/resources/messages.properties",
            "src/A.kt",
            "src/test/resources/proj/src/main/java/A.java",
            "app/src/main/resources/another.txt",
        ];
        let may_be_read = [
            "README.md",
            "A.java",
            "app/build.gradle",
            "app/src/main/java/module-info.java",
            "app/src/main/resources/lib.jar",
            "app/src/main/resources/named.txt",
            "app/src/main/resources/settings.gradle",
            "buildSrc/src/main/java/Conv.java",
            "inc/src/main/java/Conv.java",
            "src/test/resources/proj/gradle.properties",
            "src/test/resources/proj/buildSrc/src/main/java/Conv.java",
        ];

        // when
        let told = |text: &&&str| looked.reads_not(&path(text));

        // then
        assert_eq!(unread.iter().find(|text| !told(text)), None);
        assert_eq!(may_be_read.iter().find(|text| told(text)), None);
    }

    #[test]
    fn should_know_a_name_when_the_build_s_code_holds_it_in_a_string() {
        // given
        let mut words = BTreeSet::new();

        // when
        note_words(
            "def v = file('conf/versions.txt') // as in \"NOTICE\".\n\
             plain line with other.txt\n\
             def s = \"\"\"\n\
             within.txt\n\
             \"\"\"\n\
             after.txt\n\
             file(\"it's/quoted.txt\")\n",
            &mut words,
        );
        let named = Named {
            words: words.into_iter().collect(),
            ..Named::default()
        };

        // then
        let known = |name: &str| named.names(&path(name));
        assert!(known("any/where/versions.txt"));
        assert!(known("NOTICE"));
        assert!(known("within.txt"));
        assert!(known("quoted.txt"));
        assert!(known("two words.txt"));
        assert!(!known("other.txt"));
        assert!(!known("after.txt"));
        assert!(!known("versions"));
    }

    #[test]
    fn should_note_a_path_when_the_build_s_code_writes_it_out() {
        // given: what stands in `inc/app/build.gradle`, and what is noted of it
        let cases: [(&str, &[&str]); 12] = [
            (
                "file('conf/a.txt')",
                &["conf/a.txt", "inc/app/conf/a.txt", "inc/conf/a.txt"],
            ),
            ("file(\"../b.txt\")", &["b.txt", "inc/b.txt"]),
            (
                "don't, file('c/d') isn't",
                &["c/d", "inc/app/c/d", "inc/c/d"],
            ),
            (
                "'./.git/HEAD'",
                &[".git/HEAD", "inc/.git/HEAD", "inc/app/.git/HEAD"],
            ),
            (
                "\"$rootDir/x/e.txt\"",
                &["inc/app/x/e.txt", "inc/x/e.txt", "x/e.txt"],
            ),
            (
                "dir.path + '/f.txt'",
                &["f.txt", "inc/app/f.txt", "inc/f.txt"],
            ),
            ("'../../../../g.txt'", &[]),
            ("\"x/$name.txt\"", &[]),
            ("'implementation'", &[]),
            ("'a sentence. And more/less'", &[]),
            ("'build/made.txt' + 'out/x/made.txt'", &[]),
            ("h/i.txt 'open", &[]),
        ];
        let from = BTreeSet::from(["", "inc", "inc/app"]);

        for (text, want) in cases {
            // when
            let mut paths = BTreeSet::new();
            note_paths(text, &from, &mut paths);

            // then
            let noted: Vec<&str> = paths.iter().map(RelPath::as_str).collect();
            assert_eq!(noted, want, "{text}");
        }
    }

    #[test]
    fn should_give_the_user_s_settings_last_when_they_changed_too() {
        // given
        let settings = ["/a", "/b"].map(|path| FileUri::from_path(path).unwrap());
        let some = |n: usize| {
            let added = |n| Stale::Added(path(&format!("f{n}.gradle")));
            Standing::of((0..n).map(added).collect())
        };

        // when
        let standings = [0, MAX_REASONS - 1].map(|n| some(n).with_settings(&settings));
        let none = some(0).with_settings(&[]);

        // then
        let told = standings.map(|standing| match standing {
            Standing::Current => (0, 0, None),
            Standing::NotCurrent { reasons, more } => {
                (reasons.len(), more, reasons.last().cloned())
            }
        });
        let [a, b] = settings.map(|uri| Some(Stale::Settings(uri)));
        assert_eq!(told, [(2, 0, b), (MAX_REASONS, 1, a)]);
        assert_eq!(none, Standing::Current);
    }

    #[test]
    fn should_say_how_many_reasons_it_left_out_when_there_are_many() {
        // given
        let stale: BTreeSet<Stale> = (0..MAX_REASONS + 3)
            .map(|n| Stale::Added(path(&format!("f{n}.gradle"))))
            .collect();

        // when
        let standing = Standing::of(stale);

        // then
        let Standing::NotCurrent { reasons, more } = standing else {
            panic!("current");
        };
        assert_eq!((reasons.len(), more), (MAX_REASONS, 3));
    }
}
