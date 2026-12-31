//! The sources that a build compiles its tests from and that Git does not list (PROJ-02, plan §5.7): a class of one comes before
//! main's of the same full name, and no index of the view has it.
//!
//! A look walks every source directory of the tasks whose word on main may be asked ([`asked_of`]), to the bottom, the directory of
//! generated sources too, and keeps which types each file that Git does not list may declare, by their simple names alone: such a file need
//! not lie in the directory of its package.
//!
//! **What comes later is not left to the view's watch.** An answer stats every directory that was walked and every file that was read
//! ([`UnlistedSources::are_as_they_were`]), watched or not: a file that comes or goes changes the stat of its directory, and one that is
//! written its own, by its change time and inode where size and modification time are kept.
//!
//! **A file that Git lists is the view's to know**, and the view of an answer is not that of the look: it is asked at the answer, of each
//! such file, whether it has it and a whole summary of it. So it needs no list of the ways by which a file leaves what Git lists.
//!
//! **Nothing is known** of a source directory with a link in it, a repository of its own, a name that is no text, a source of another JVM
//! language, which Git may list, a file that cannot be read, or more than is read here ([`MAX_UNLISTED`], [`MAX_BYTES`]); nor of one with a file or directory
//! whose times are so new, for the steps of the file system's clock, that a later change may leave them the same (Git's racy rule).

use core::time::Duration;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use jfl_domain::{FileUri, RelPath};

use super::{
    CompileTask, JavaBelow, ModelRefused, Origin, Place, ProjectModel, ProjectModelSource,
};
use crate::blocking::BlockingPool;
use crate::clock::WallClock;
use crate::languages::source_kind;
use crate::source_tree::{FileStat, SourceKind};
use crate::supertypes::declared_types;
use crate::views::FileSeen;

/// The most files that Git does not list and that are read in one source directory.
pub const MAX_UNLISTED: usize = 4096;
/// And their bytes.
pub const MAX_BYTES: u64 = 64 * 1024 * 1024;
/// The most files and directories that an answer stats for this, 1 to 2 µs each.
pub const MAX_STATS: usize = 16_384;
/// How many files one job reads.
const BATCH: usize = 32;

/// A file that Git does not list.
#[derive(Debug, Clone)]
struct Unlisted {
    path: RelPath,
    stat: FileStat,
    /// The names of the types that it may declare.
    types: Arc<BTreeSet<Box<str>>>,
}

/// How a directory was.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Stood {
    /// It was there.
    There(FileStat),
    /// It was not, so nothing may be there now, of whatever kind, nor a file or a link above it. The stat of the nearest directory above
    /// says nothing: whatever comes or goes beside changes it, and `jfl` itself writes in the worktree's root before an answer (a cookie,
    /// ADR 0037).
    Absent,
}

/// A source directory that was walked to the bottom.
#[derive(Debug, Clone)]
struct Walked {
    dirs: Box<[(Box<str>, Stood)]>,
    files: Box<[Unlisted]>,
    /// Those that Git listed at the look, which nobody read here: the view that is asked has to have each ([`UnlistedSources::lack`]).
    listed: Box<[RelPath]>,
}

/// The source directories of a build in one worktree, from the build's root; `None` for one of which nothing is known.
#[derive(Debug, Clone, Default)]
pub struct UnlistedSources(BTreeMap<Box<str>, Option<Walked>>);

/// The source directories of `task` from the build's root, that of its generated sources with them; `None` where one is outside.
pub(super) fn directories_of(task: &CompileTask) -> Option<BTreeSet<&str>> {
    let inside = |place| match place {
        &Place::Root => Some(""),
        Place::Inside(dir) => Some(dir.as_str()),
        Place::Outside(_) => None,
    };
    task.roots
        .iter()
        .chain(&task.generated)
        .map(inside)
        .collect()
}

/// The project of a task: its path but for the last name, `:` for the build's own.
pub(super) fn project_of(task: &CompileTask) -> &str {
    match task.task.rsplit_once(':') {
        Some(("", _)) | None => ":",
        Some((project, _)) => project,
    }
}

/// Whether an answer may ask what `task` is compiled against of main's: it has an output of its own project on its class path, or
/// compiles more than one directory.
fn asked_of(task: &CompileTask, model: &ProjectModel) -> bool {
    let of_its_own = |origin: &Origin| match origin {
        Origin::Module { project, .. } => **project == *project_of(task),
        Origin::Library(_) | Origin::Unknown => false,
    };
    let mut path = task.class_path.iter().filter_map(|id| model.entry(*id));
    task.roots.len() > 1 || path.any(|entry| of_its_own(&entry.origin))
}

impl UnlistedSources {
    /// These source directories, walked, with no file in them that Git does not list.
    #[must_use]
    pub fn with_none(dirs: impl IntoIterator<Item = Box<str>>) -> Self {
        let walked = || Walked {
            dirs: Box::default(),
            files: Box::default(),
            listed: Box::default(),
        };
        Self(dirs.into_iter().map(|dir| (dir, Some(walked()))).collect())
    }

    /// Whether every source directory in `dirs` is known, and no file there that Git does not list may declare a type `name`; and
    /// `has` says of each other file there that the view of the answer has all that it declares. That Git listed it at the look is
    /// not enough: the view may have dropped it since (an exclude, `git rm --cached`), or never read it whole.
    pub(super) fn lack(
        &self,
        dirs: &BTreeSet<&str>,
        name: &str,
        mut has: impl FnMut(&str, &[RelPath]) -> bool,
    ) -> bool {
        dirs.iter().all(|dir| {
            let walked = self.0.get(*dir).and_then(Option::as_ref);
            walked.is_some_and(|walked| {
                !walked.files.iter().any(|file| file.types.contains(name))
                    && has(dir, &walked.listed)
            })
        })
    }

    /// Whether what is in `dirs` below `root` is as the look found it.
    pub(super) async fn are_as_they_were<S: ProjectModelSource>(
        &self,
        source: &S,
        root: &FileUri,
        dirs: &BTreeSet<Box<str>>,
    ) -> bool {
        let (mut below, mut files) = (BTreeMap::new(), BTreeMap::new());
        for dir in dirs {
            let Some(Some(walked)) = self.0.get(dir) else {
                return false;
            };
            below.extend(walked.dirs.iter().map(|(dir, stood)| (dir, stood)));
            files.extend(walked.files.iter().map(|file| (&file.path, file.stat)));
        }
        if below.len().saturating_add(files.len()) > MAX_STATS {
            return false;
        }
        let asked: Arc<[Box<str>]> = below.keys().map(|dir| (*dir).clone()).collect();
        let Ok(near) = source.nearest(root, asked).await else {
            return false;
        };
        let same = near.len() == below.len()
            && near.iter().zip(&below).all(|(now, (dir, was))| {
                let now = now.as_ref();
                now.is_some_and(|(at, stat)| match was {
                    Stood::There(was) => at == *dir && stat == was,
                    Stood::Absent => at != *dir,
                })
            });
        if !same {
            return false;
        }
        // The nearest directory is above a file and an unreadable place too.
        let absent = below
            .iter()
            .filter(|(_, stood)| matches!(stood, Stood::Absent))
            .map(|(dir, _)| RelPath::new(dir))
            .collect::<Result<Arc<[RelPath]>, _>>();
        let Ok(absent) = absent else {
            return false;
        };
        if !absent.is_empty() && source.are_free(root, absent).await != Ok(true) {
            return false;
        }
        if files.is_empty() {
            return true;
        }
        let asked: Arc<[RelPath]> = files.keys().map(|path| (*path).clone()).collect();
        let Ok(now) = source.stats(root, asked).await else {
            return false;
        };
        now.len() == files.len()
            && now
                .iter()
                .zip(files.values())
                .all(|(now, was)| *now == Some(*was))
    }

    /// How many bytes it takes, nearly.
    pub(super) fn held_bytes(&self) -> usize {
        let of = |walked: &Walked| {
            let dirs = walked.dirs.iter();
            let dirs: usize = dirs
                .map(|(dir, _)| dir.len().saturating_add(size_of::<(Box<str>, Stood)>()))
                .sum();
            let files = walked.files.iter();
            let files: usize = files
                .map(|file| {
                    let types = file
                        .types
                        .iter()
                        .map(|name| name.len().saturating_add(size_of::<Box<str>>()));
                    size_of::<Unlisted>()
                        .saturating_add(file.path.as_str().len())
                        .saturating_add(types.sum())
                })
                .sum();
            let listed = walked.listed.iter();
            let listed: usize = listed
                .map(|path| size_of::<RelPath>().saturating_add(path.as_str().len()))
                .sum();
            dirs.saturating_add(files).saturating_add(listed)
        };
        self.0.values().flatten().map(of).sum()
    }
}

/// What walks them.
pub(super) struct Walker<'a, S, C, P> {
    pub(super) source: &'a S,
    pub(super) clock: &'a C,
    pub(super) pool: &'a P,
    /// The steps of the file system's clock.
    pub(super) granularity: Duration,
}

impl<S: ProjectModelSource, C: WallClock, P: BlockingPool> Walker<'_, S, C, P> {
    /// Those of the build of `model` at `root`, where Git lists the files that `lists` says yes to. A file that is as in `last` is not read again.
    pub(super) async fn walk(
        &self,
        root: &FileUri,
        model: &ProjectModel,
        lists: impl Fn(&RelPath) -> bool,
        last: &UnlistedSources,
    ) -> Result<UnlistedSources, ModelRefused> {
        let tasks = model.compiles.iter().filter(|task| asked_of(task, model));
        let dirs: BTreeSet<&str> = tasks.filter_map(directories_of).flatten().collect();
        let mut sources = UnlistedSources::default();
        for dir in dirs {
            // Before the stats: what is written after them has another.
            let at = self.clock.now();
            let below = self.source.java_below(root, dir.into()).await?;
            let settled = |stat: &FileStat| !FileSeen::new(Some(*stat), at, self.granularity).racy;
            let walked = match below {
                Some(JavaBelow { dirs, .. })
                    if let [(above, _)] = &*dirs
                        && **above != *dir =>
                {
                    Some(Walked {
                        dirs: Box::new([(dir.into(), Stood::Absent)]),
                        files: Box::default(),
                        listed: Box::default(),
                    })
                }
                Some(below) if below.dirs.iter().all(|(_, stat)| settled(stat)) => {
                    let was = last.0.get(dir).and_then(Option::as_ref);
                    self.read(root, below, &lists, was).await?
                }
                _ => None,
            };
            sources.0.insert(dir.into(), walked);
        }
        Ok(sources)
    }

    /// Reads those of `below` that Git does not list; `None` where one cannot be known.
    async fn read(
        &self,
        root: &FileUri,
        below: JavaBelow,
        lists: impl Fn(&RelPath) -> bool,
        was: Option<&Walked>,
    ) -> Result<Option<Walked>, ModelRefused> {
        let mut paths = below.files.into_vec();
        let java =
            |path: &RelPath| matches!(source_kind(path.file_name()), Some(SourceKind::Indexed(_)));
        // Listed or not: what its compiler makes of it may come before main's, and nothing here reads it.
        if !paths.iter().all(java) {
            return Ok(None);
        }
        let listed = paths.extract_if(.., |path| lists(path)).collect();
        if paths.len() > MAX_UNLISTED {
            return Ok(None);
        }
        let was: BTreeMap<&RelPath, &Unlisted> = was
            .into_iter()
            .flat_map(|was| was.files.iter().map(|file| (&file.path, file)))
            .collect();
        let mut files = Vec::with_capacity(paths.len());
        let mut left = MAX_BYTES;
        for batch in paths.chunks(BATCH) {
            let at = self.clock.now();
            let stats = self.source.stats(root, batch.into()).await?;
            let mut unread = Vec::new();
            for (path, stat) in batch.iter().zip(stats) {
                let settled =
                    |stat: &FileStat| !FileSeen::new(Some(*stat), at, self.granularity).racy;
                let Some(stat) = stat.filter(settled) else {
                    return Ok(None);
                };
                match was.get(path).filter(|was| was.stat == stat) {
                    Some(was) => files.push((*was).clone()),
                    None => {
                        let Some(rest) = left.checked_sub(stat.size) else {
                            return Ok(None);
                        };
                        left = rest;
                        unread.push((path.clone(), stat));
                    }
                }
            }
            if unread.is_empty() {
                continue;
            }
            let asked = unread.iter().map(|(path, _)| path.clone()).collect();
            let found = self.source.contents(root, asked, true).await?;
            let types = move || {
                let of = |found: &super::Found| declared_types(found.text.as_deref()?);
                found.iter().map(of).collect::<Option<Vec<_>>>()
            };
            let Some(types) = self.pool.run(types).await? else {
                return Ok(None);
            };
            let read = unread.into_iter().zip(types);
            files.extend(read.map(|((path, stat), types)| Unlisted {
                path,
                stat,
                types: Arc::new(types),
            }));
        }
        Ok(Some(Walked {
            dirs: below
                .dirs
                .into_iter()
                .map(|(dir, stat)| (dir, Stood::There(stat)))
                .collect(),
            files: files.into(),
            listed,
        }))
    }
}
