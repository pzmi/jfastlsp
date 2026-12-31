//! Canned Gradle models for tests: a [`ProjectModelSource`] in memory.

use core::hash::{Hash as _, Hasher as _};
use std::collections::{BTreeMap, BTreeSet};
use std::hash::DefaultHasher;
use std::sync::{Arc, Mutex, PoisonError};

use jfl_application::SourceKind;
use jfl_application::languages::source_kind;
use jfl_application::{
    Content, EntryId, FileStat, Found, JarStat, JavaBelow, MTime, ModelRefused, ModelRun, NearDir,
    OutsideChanges, Place, ProjectModel, ProjectModelSource, RunInputs, Sha256,
};
use jfl_domain::{FileUri, RelPath};

#[derive(Debug, Default)]
struct State {
    models: BTreeMap<FileUri, Result<ModelRun, ModelRefused>>,
    /// Counts the changes; the time of each.
    now: i64,
    stats: BTreeMap<FileUri, FileStat>,
    last_put: Option<FileStat>,
    asked: Asked,
    jars: BTreeMap<FileUri, JarStat>,
    settings: BTreeMap<FileUri, Sha256>,
    files: BTreeMap<FileUri, (Content, Box<str>)>,
    /// When something came into a directory or went, by its path; 0 for one that is not here.
    dirs: BTreeMap<String, i64>,
}

/// How much was asked of a [`FakeModels`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Asked {
    /// Models read whole.
    pub models: usize,
    /// Files read.
    pub files: usize,
}

impl State {
    /// The stat of a file written now.
    fn stamped(&mut self) -> FileStat {
        self.now = self.now.saturating_add(1);
        let time = MTime {
            secs: self.now,
            nanos: 0,
        };
        FileStat {
            size: 1,
            mtime: time,
            inode: 1,
            ctime: time,
            links: 1,
        }
    }
}

/// Models by root, and the files outside the worktree that they name.
#[derive(Debug, Clone, Default)]
pub struct FakeModels(Arc<Mutex<State>>);

impl FakeModels {
    fn with<T>(&self, job: impl FnOnce(&mut State) -> T) -> T {
        job(&mut self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }

    /// What a read of the build at `root` gives from now on.
    pub fn put(&self, root: FileUri, model: Result<(ProjectModel, RunInputs), ModelRefused>) {
        self.with(|state| {
            let stamp = state.stamped();
            let run = model.map(|(model, inputs)| ModelRun {
                model: Arc::new(model),
                inputs: Arc::new(inputs),
                stamp,
            });
            state.models.insert(root.clone(), run);
            state.last_put = Some(stamp);
            state.stats.insert(root, stamp);
        });
    }

    /// How much was asked of it since this was last asked.
    #[must_use]
    pub fn asked(&self) -> Asked {
        self.with(|state| core::mem::take(&mut state.asked))
    }

    /// Removes the model of the build at `root`.
    pub fn remove(&self, root: &FileUri) {
        self.with(|state| {
            state.models.remove(root);
            state.stats.remove(root);
        });
    }

    /// The JAR at `uri` is now as `stat` says, or gone.
    pub fn set_jar(&self, uri: FileUri, stat: Option<JarStat>) {
        self.with(|state| match stat {
            Some(stat) => {
                state.jars.insert(uri, stat);
            }
            None => {
                state.jars.remove(&uri);
            }
        });
    }

    /// The user's settings file at `uri` now has this digest, or is gone.
    pub fn set_settings(&self, uri: FileUri, digest: Option<Sha256>) {
        self.with(|state| match digest {
            Some(digest) => {
                state.settings.insert(uri, digest);
            }
            None => {
                state.settings.remove(&uri);
            }
        });
    }
}

impl FakeModels {
    /// The file at `uri`, below a build's root, now holds this, or is gone. The nth change of anything
    /// here is at n seconds since the epoch.
    pub fn set_file(&self, uri: FileUri, holds: Option<(Content, Box<str>)>) {
        self.with(|state| match holds {
            Some(holds) => {
                let stat = state.stamped();
                state.stats.insert(uri.clone(), stat);
                state.files.insert(uri, holds);
            }
            None => {
                state.stats.remove(&uri);
                state.files.remove(&uri);
            }
        });
    }

    /// The stat of the file at `uri` gives this size, as after another write.
    pub fn set_size(&self, uri: &FileUri, size: u64) {
        self.with(|state| {
            let stat = FileStat {
                size,
                ..state.stamped()
            };
            state.stats.insert(uri.clone(), stat);
        });
    }

    /// The file at `uri` was written so many seconds after the epoch.
    pub fn set_mtime(&self, uri: &FileUri, secs: i64) {
        self.with(|state| {
            let at = MTime { secs, nanos: 0 };
            if let Some(stat) = state.stats.get_mut(uri) {
                (stat.mtime, stat.ctime) = (at, at);
            }
        });
    }

    /// The directory at `uri` changed so many seconds after the epoch.
    pub fn set_dir_mtime(&self, uri: &FileUri, secs: i64) {
        self.with(|state| state.dirs.insert(uri.path().to_owned(), secs));
    }

    /// The file at `uri` has so many names now.
    pub fn set_links(&self, uri: &FileUri, links: u64) {
        self.with(|state| {
            if let Some(stat) = state.stats.get_mut(uri) {
                stat.links = links;
            }
        });
    }

    /// The file at `uri` now holds this, and its stat does not tell.
    pub fn set_file_unseen(&self, uri: FileUri, holds: (Content, Box<str>)) {
        self.with(|state| state.files.insert(uri, holds));
    }
}

/// A directory is there while a file is below it; its stat tells what is in it, and the time that it was given.
fn nearest(state: &State, root: &FileUri, dir: &str) -> Option<NearDir> {
    let mut dir = dir;
    loop {
        let path = match dir {
            "" => format!("{}/", root.path()),
            dir => format!("{}/{dir}/", root.path()),
        };
        let below = state
            .files
            .keys()
            .filter_map(|uri| uri.path().strip_prefix(&*path));
        let entries: BTreeSet<&str> = below.filter_map(|path| path.split('/').next()).collect();
        if dir.is_empty() || !entries.is_empty() {
            let mut hasher = DefaultHasher::new();
            entries.hash(&mut hasher);
            let secs = state.dirs.get(path.trim_end_matches('/'));
            let time = MTime {
                secs: secs.copied().unwrap_or(0),
                nanos: 0,
            };
            let stat = FileStat {
                size: 0,
                mtime: time,
                inode: hasher.finish(),
                ctime: time,
                links: 1,
            };
            return Some((dir.into(), stat));
        }
        // A link leads nowhere here.
        let at = path.trim_end_matches('/');
        let is_link = |(uri, (holds, _)): (&FileUri, &(Content, Box<str>))| {
            uri.path() == at && matches!(holds, Content::Link(_))
        };
        if state.files.iter().any(is_link) {
            return None;
        }
        dir = dir.rsplit_once('/').map_or("", |(above, _)| above);
    }
}

fn java_below(state: &State, root: &FileUri, dir: &str) -> Option<JavaBelow> {
    let (at, stat) = nearest(state, root, dir)?;
    if *at != *dir {
        return Some(JavaBelow {
            dirs: Box::new([(at, stat)]),
            files: Box::default(),
        });
    }
    let (mut dirs, mut files) = (BTreeSet::from([Box::<str>::from(dir)]), Vec::new());
    let from_the_root = format!("{}/", root.path());
    for (uri, (content, _)) in &state.files {
        let Some(path) = uri.path().strip_prefix(&from_the_root) else {
            continue;
        };
        let below = match dir {
            "" => Some(path),
            dir => path
                .strip_prefix(dir)
                .and_then(|path| path.strip_prefix('/')),
        };
        let Some(below) = below else {
            continue;
        };
        if matches!(content, Content::Link(_)) || below.split('/').any(|name| name == ".git") {
            return None;
        }
        let path = RelPath::new(path).ok()?;
        let above = below.rmatch_indices('/').map(|(at, _)| {
            let more = below.len().saturating_sub(at);
            let all = path.as_str();
            all.get(..all.len().saturating_sub(more))
                .unwrap_or(all)
                .into()
        });
        dirs.extend(above);
        if matches!(
            source_kind(path.file_name()),
            Some(SourceKind::Indexed(_) | SourceKind::Other(_))
        ) {
            files.push(path);
        }
    }
    let stat = |dir: Box<str>| nearest(state, root, &dir);
    Some(JavaBelow {
        dirs: dirs.into_iter().map(stat).collect::<Option<_>>()?,
        files: files.into(),
    })
}

fn changed_settings(state: &State, model: &ProjectModel) -> Box<[FileUri]> {
    let was: BTreeMap<&FileUri, &Sha256> = model.user.iter().map(|(uri, was)| (uri, was)).collect();
    let mut user: Vec<FileUri> = was
        .iter()
        .filter(|(uri, was)| state.settings.get(**uri) != Some(**was))
        .map(|(uri, _)| (*uri).clone())
        .chain(
            state
                .settings
                .keys()
                .filter(|uri| !was.contains_key(uri))
                .cloned(),
        )
        .collect();
    user.sort();
    user.into_boxed_slice()
}

impl ProjectModelSource for FakeModels {
    async fn read(&self, root: &FileUri) -> Result<Option<ModelRun>, ModelRefused> {
        self.with(|state| {
            state.asked.models = state.asked.models.saturating_add(1);
            state.models.get(root).cloned().transpose()
        })
    }

    async fn stamp(&self, root: &FileUri) -> Result<Option<FileStat>, ModelRefused> {
        Ok(self.with(|state| state.stats.get(root).copied()))
    }

    async fn stamp_of_all(&self) -> Result<Option<FileStat>, ModelRefused> {
        Ok(self.with(|state| state.last_put))
    }

    async fn stats(
        &self,
        root: &FileUri,
        paths: Arc<[RelPath]>,
    ) -> Result<Box<[Option<FileStat>]>, ModelRefused> {
        let stat = |state: &State, path| state.stats.get(&root.join(path).ok()?).copied();
        Ok(self.with(|state| paths.iter().map(|path| stat(state, path)).collect()))
    }

    async fn are_free(&self, root: &FileUri, paths: Arc<[RelPath]>) -> Result<bool, ModelRefused> {
        // Whatever is there, or a file where a directory above it should be. A link leads nowhere here.
        let is_file = |state: &State, path: &str| {
            let mut files = state.files.iter();
            files
                .any(|(file, (holds, _))| file.path() == path && !matches!(holds, Content::Link(_)))
        };
        let free = |state: &State, path: &RelPath| {
            let at = root.join(path).ok()?;
            let mut above = at.path();
            while let Some((dir, _)) = above.rsplit_once('/') {
                if is_file(state, dir) {
                    return Some(false);
                }
                above = dir;
            }
            Some(!state.files.contains_key(&at))
        };
        Ok(self.with(|state| paths.iter().all(|path| free(state, path) == Some(true))))
    }

    async fn nearest(
        &self,
        root: &FileUri,
        dirs: Arc<[Box<str>]>,
    ) -> Result<Box<[Option<NearDir>]>, ModelRefused> {
        Ok(self.with(|state| {
            let all = dirs.iter().map(|dir| nearest(state, root, dir));
            all.collect()
        }))
    }

    async fn java_below(
        &self,
        root: &FileUri,
        dir: Box<str>,
    ) -> Result<Option<JavaBelow>, ModelRefused> {
        Ok(self.with(|state| java_below(state, root, &dir)))
    }

    async fn contents(
        &self,
        root: &FileUri,
        paths: Arc<[RelPath]>,
        text: bool,
    ) -> Result<Box<[Found]>, ModelRefused> {
        Ok(self.with(|state| {
            state.asked.files = state.asked.files.saturating_add(paths.len());
            let holds = |path: &RelPath| state.files.get(&root.join(path).ok()?);
            paths
                .iter()
                .map(|path| {
                    let holds = holds(path);
                    Found {
                        content: holds.map(|(content, _)| content.clone()),
                        text: holds
                            .filter(|(content, _)| text && matches!(content, Content::Digest(_)))
                            .map(|(_, text)| text.clone()),
                    }
                })
                .collect()
        }))
    }

    async fn settings(&self, model: Arc<ProjectModel>) -> Result<Box<[FileUri]>, ModelRefused> {
        Ok(self.with(|state| changed_settings(state, &model)))
    }

    async fn outside(&self, model: Arc<ProjectModel>) -> Result<OutsideChanges, ModelRefused> {
        Ok(self.with(|state| {
            let entries = (0..)
                .zip(model.entries.iter())
                .filter(|(_, entry)| match (&entry.place, &entry.jar) {
                    (Place::Outside(uri), Some(was)) => state
                        .jars
                        .get(uri)
                        .is_none_or(|now| (now.size, now.mtime) != (was.size, was.mtime)),
                    _ => false,
                })
                .map(|(at, _)| EntryId(at))
                .collect();
            OutsideChanges {
                entries,
                user: changed_settings(state, &model),
            }
        }))
    }
}
