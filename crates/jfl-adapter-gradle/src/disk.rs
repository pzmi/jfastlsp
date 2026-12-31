//! The models in the state directory, and what they name outside the worktree.

use std::fs::{self, File};
use std::io::{self, Read as _};
use std::os::unix::fs::MetadataExt as _;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jfl_application::SourceKind;
use jfl_application::languages::source_kind;
use jfl_application::{
    BlockingPool, Bound, Content, EntryId, FileStat, Found, JarStat, JavaBelow, MTime,
    ModelRefused, ModelRun, NearDir, OutsideChanges, Place, ProjectModel, ProjectModelSource,
    Sha256,
};
use jfl_domain::{FileUri, RelPath};
use rustix::fs::{Mode, OFlags};
use sha2::{Digest as _, Sha256 as Hasher};

use crate::count::BOUNDS;
use crate::parse::parse;
use crate::script::MODELS;

/// The most files of the user's `init.d` that are compared; with more, the settings have changed.
pub(crate) const INIT_SCRIPTS: usize = 64;
/// The other files of the user's own settings.
pub(crate) const SETTINGS: [&str; 3] = ["gradle.properties", "init.gradle", "init.gradle.kts"];
/// The largest file that is digested; the script's own limit for an input (`DIGEST_LIMIT`).
const DIGEST_LIMIT: u64 = 8 * 1024 * 1024;
/// The same for a JAR, which is never held whole (`JAR_LIMIT`).
const JAR_LIMIT: u64 = 1024 * 1024 * 1024;
/// The most entries below one source directory that are walked.
const MOST_ENTRIES: usize = 262_144;
/// How much of a JAR is in memory at a time.
const PIECE: u64 = 64 * 1024;

/// The [`ProjectModelSource`] over `<state directory>/models/`.
#[derive(Debug, Clone)]
pub struct DiskModels<P> {
    models: PathBuf,
    pool: P,
}

impl<P: BlockingPool> DiskModels<P> {
    /// The models that the script in `state_dir` writes. Touches nothing.
    pub fn new(state_dir: &Path, pool: P) -> Self {
        Self {
            models: state_dir.join(MODELS),
            pool,
        }
    }

    /// The file that holds the model of the build at `root`.
    #[must_use]
    pub fn path_of(&self, root: &FileUri) -> PathBuf {
        let mut name = String::with_capacity(69);
        for byte in digest(root.path().as_bytes()).0 {
            for half in [byte >> 4, byte & 0xf] {
                name.push(char::from_digit(u32::from(half), 16).unwrap_or('0'));
            }
        }
        name.push_str(".json");
        self.models.join(name)
    }
}

impl<P: BlockingPool> ProjectModelSource for DiskModels<P> {
    async fn read(&self, root: &FileUri) -> Result<Option<ModelRun>, ModelRefused> {
        let (path, root) = (self.path_of(root), root.clone());
        self.pool.run(move || read(&path, &root)).await?
    }

    async fn stamp(&self, root: &FileUri) -> Result<Option<FileStat>, ModelRefused> {
        let path = self.path_of(root);
        Ok(self.pool.run(move || stat(&path)).await?)
    }

    async fn stamp_of_all(&self) -> Result<Option<FileStat>, ModelRefused> {
        let models = self.models.clone();
        // A model is renamed into its place, which writes the directory.
        let stat = move || fs::metadata(models).ok().map(|meta| file_stat(&meta));
        Ok(self.pool.run(stat).await?)
    }

    async fn stats(
        &self,
        root: &FileUri,
        paths: Arc<[RelPath]>,
    ) -> Result<Box<[Option<FileStat>]>, ModelRefused> {
        let root = PathBuf::from(root.path());
        let all = move || {
            let stats = paths.iter().map(|path| stat(&root.join(path.as_str())));
            stats.collect()
        };
        Ok(self.pool.run(all).await?)
    }

    async fn are_free(&self, root: &FileUri, paths: Arc<[RelPath]>) -> Result<bool, ModelRefused> {
        let root = PathBuf::from(root.path());
        let all = move || paths.iter().all(|path| is_free(&root.join(path.as_str())));
        Ok(self.pool.run(all).await?)
    }

    async fn nearest(
        &self,
        root: &FileUri,
        dirs: Arc<[Box<str>]>,
    ) -> Result<Box<[Option<NearDir>]>, ModelRefused> {
        let root = PathBuf::from(root.path());
        let all = move || dirs.iter().map(|dir| nearest(&root, dir)).collect();
        Ok(self.pool.run(all).await?)
    }

    async fn java_below(
        &self,
        root: &FileUri,
        dir: Box<str>,
    ) -> Result<Option<JavaBelow>, ModelRefused> {
        let root = PathBuf::from(root.path());
        Ok(self.pool.run(move || java_below(&root, &dir)).await?)
    }

    async fn contents(
        &self,
        root: &FileUri,
        paths: Arc<[RelPath]>,
        text: bool,
    ) -> Result<Box<[Found]>, ModelRefused> {
        let root = PathBuf::from(root.path());
        self.pool
            .run(move || {
                paths
                    .iter()
                    .map(|path| found(&root.join(path.as_str()), text))
                    .collect()
            })
            .await
            .map_err(ModelRefused::from)
    }

    async fn settings(&self, model: Arc<ProjectModel>) -> Result<Box<[FileUri]>, ModelRefused> {
        Ok(self.pool.run(move || changed_settings(&model)).await?)
    }

    async fn outside(&self, model: Arc<ProjectModel>) -> Result<OutsideChanges, ModelRefused> {
        self.pool
            .run(move || OutsideChanges {
                entries: changed_entries(&model),
                user: changed_settings(&model),
            })
            .await
            .map_err(ModelRefused::from)
    }
}

/// Opens the regular file at `path`: not through a link at its end, and without waiting for a
/// FIFO's writer.
pub(crate) fn open_plain(path: &Path) -> io::Result<File> {
    open(path, OFlags::NOFOLLOW)
}

fn open(path: &Path, more: OFlags) -> io::Result<File> {
    let flags = OFlags::RDONLY
        .union(OFlags::CLOEXEC)
        .union(OFlags::NONBLOCK)
        .union(OFlags::NOCTTY)
        .union(more);
    let file = File::from(rustix::fs::open(path, flags, Mode::empty())?);
    if file.metadata()?.is_file() {
        Ok(file)
    } else {
        Err(io::ErrorKind::InvalidInput.into())
    }
}

/// The stat of the regular file or the link at `path`.
fn stat(path: &Path) -> Option<FileStat> {
    let meta = fs::symlink_metadata(path).ok()?;
    (meta.is_file() || meta.is_symlink()).then(|| file_stat(&meta))
}

/// Whether nothing but a directory is at `path`, by an answer that says so.
fn is_free(path: &Path) -> bool {
    match fs::symlink_metadata(path) {
        Ok(meta) => meta.is_dir(),
        Err(why) => why.kind() == io::ErrorKind::NotFound,
    }
}

/// `None` where a link leads to no directory: what comes behind it changes nothing above it.
fn nearest(root: &Path, dir: &str) -> Option<NearDir> {
    let mut dir = dir;
    loop {
        let path = match dir {
            "" => root.to_path_buf(),
            dir => root.join(dir),
        };
        match fs::metadata(&path) {
            Ok(meta) if meta.is_dir() => return Some((dir.into(), file_stat(&meta))),
            _ if fs::symlink_metadata(&path).is_ok_and(|meta| meta.is_symlink()) => return None,
            _ if dir.is_empty() => return None,
            _ => dir = dir.rsplit_once('/').map_or("", |(above, _)| above),
        }
    }
}

fn java_below(root: &Path, dir: &str) -> Option<JavaBelow> {
    let (at, stat) = nearest(root, dir)?;
    if *at != *dir {
        return Some(JavaBelow {
            dirs: Box::new([(at, stat)]),
            files: Box::default(),
        });
    }
    let (mut dirs, mut files) = (Vec::new(), Vec::new());
    let mut left = MOST_ENTRIES;
    let mut open: Vec<Box<str>> = vec![at];
    while let Some(dir) = open.pop() {
        let path = root.join(&*dir);
        let meta = fs::symlink_metadata(&path).ok()?;
        // The source directory itself may be a link: what it leads to may change with nothing here to tell.
        if !meta.is_dir() {
            return None;
        }
        for entry in fs::read_dir(&path).ok()? {
            left = left.checked_sub(1)?;
            let entry = entry.ok()?;
            let (kind, name) = (entry.file_type().ok()?, entry.file_name());
            let name = name.to_str()?;
            if kind.is_symlink() || name == ".git" {
                return None;
            }
            let below = || match &*dir {
                "" => name.to_owned(),
                dir => format!("{dir}/{name}"),
            };
            if kind.is_dir() {
                open.push(below().into());
            } else if matches!(
                source_kind(name),
                Some(SourceKind::Indexed(_) | SourceKind::Other(_))
            ) {
                files.push(RelPath::new(&below()).ok()?);
            }
        }
        dirs.push((dir, file_stat(&meta)));
    }
    Some(JavaBelow {
        dirs: dirs.into(),
        files: files.into(),
    })
}

fn file_stat(meta: &fs::Metadata) -> FileStat {
    let time = |secs, nanos| MTime {
        secs,
        nanos: u32::try_from(nanos).unwrap_or(0),
    };
    FileStat {
        size: meta.size(),
        mtime: time(meta.mtime(), meta.mtime_nsec()),
        inode: meta.ino(),
        ctime: time(meta.ctime(), meta.ctime_nsec()),
        links: meta.nlink(),
    }
}

fn read(path: &Path, root: &FileUri) -> Result<Option<ModelRun>, ModelRefused> {
    match fs::symlink_metadata(path) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(ModelRefused::Io(e.kind())),
        Ok(meta) if !meta.is_file() => return Err(ModelRefused::NotOurs),
        Ok(_) => {}
    }
    let file = open_plain(path).map_err(|e| ModelRefused::Io(e.kind()))?;
    let meta = file.metadata().map_err(|e| ModelRefused::Io(e.kind()))?;
    if meta.uid() != rustix::process::geteuid().as_raw() || meta.mode() & 0o022 != 0 {
        return Err(ModelRefused::NotOurs);
    }
    // The file may grow while it is read: the read is bounded, not the length seen before it.
    let most = u64::try_from(BOUNDS.bytes).unwrap_or(u64::MAX);
    if meta.len() > most {
        return Err(ModelRefused::TooMuch(Bound::Bytes));
    }
    let mut text = Vec::new();
    file.take(most.saturating_add(1))
        .read_to_end(&mut text)
        .map_err(|e| ModelRefused::Io(e.kind()))?;
    let (model, inputs) = parse(&text)?;
    if model.root == *root {
        Ok(Some(ModelRun {
            model: Arc::new(model),
            inputs: Arc::new(inputs),
            stamp: file_stat(&meta),
        }))
    } else {
        Err(ModelRefused::OtherRoot)
    }
}

/// A link is its target as written, as the script has it; a directory on the way may be one, for
/// all that comes of it is whether the content is the same.
fn found(path: &Path, text: bool) -> Found {
    let nothing = Found {
        content: None,
        text: None,
    };
    let Ok(meta) = fs::symlink_metadata(path) else {
        return nothing;
    };
    if meta.is_symlink() {
        let target = fs::read_link(path).ok();
        let target = target.as_deref().and_then(Path::to_str);
        return Found {
            content: target.map(|target| Content::Link(target.into())),
            text: None,
        };
    }
    let jar = path.extension().is_some_and(|end| end == "jar");
    if meta.len() > if jar { JAR_LIMIT } else { DIGEST_LIMIT } {
        return Found {
            content: meta.is_file().then_some(Content::Size(meta.len())),
            text: None,
        };
    }
    if jar {
        let digest = open_plain(path).ok().and_then(jar_digest);
        return Found {
            content: digest.map(Content::Digest),
            text: None,
        };
    }
    match open_plain(path).ok().and_then(whole) {
        Some(bytes) => Found {
            content: Some(Content::Digest(digest(&bytes))),
            text: text.then(|| String::from_utf8_lossy(&bytes).into()),
        },
        None => nothing,
    }
}

/// All of a file, or `None` when it is over [`DIGEST_LIMIT`] or cannot be read.
fn whole(file: File) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    file.take(DIGEST_LIMIT.saturating_add(1))
        .read_to_end(&mut bytes)
        .ok()?;
    u64::try_from(bytes.len())
        .is_ok_and(|len| len <= DIGEST_LIMIT)
        .then_some(bytes)
}

/// The digest of a JAR, read piece by piece; `None` when it grew over [`JAR_LIMIT`] or cannot be read.
fn jar_digest(file: File) -> Option<Sha256> {
    let (mut hasher, mut piece, mut read) = (Hasher::new(), Vec::new(), 0_u64);
    let mut rest = file.take(JAR_LIMIT.saturating_add(1));
    loop {
        piece.clear();
        let more = rest.by_ref().take(PIECE).read_to_end(&mut piece).ok()?;
        if more == 0 {
            return (read <= JAR_LIMIT).then(|| Sha256(hasher.finalize().into()));
        }
        hasher.update(&piece);
        read = read.saturating_add(u64::try_from(more).ok()?);
    }
}

fn changed_entries(model: &ProjectModel) -> Box<[EntryId]> {
    let changed = |(at, entry): (u32, &jfl_application::PathEntry)| match (&entry.place, &entry.jar)
    {
        (Place::Outside(uri), Some(was)) if !same(uri, was) => Some(EntryId(at)),
        _ => None,
    };
    (0..)
        .zip(model.entries.iter())
        .filter_map(changed)
        .collect()
}

/// By size and time of change, links followed as `javac` follows them.
fn same(uri: &FileUri, was: &JarStat) -> bool {
    fs::metadata(uri.path()).is_ok_and(|now| {
        now.is_file()
            && now.len() == was.size
            && now.mtime() == was.mtime.secs
            && same_nanos(now.mtime_nsec(), was.mtime.nanos)
    })
}

/// Older JVMs cut a file's time to milliseconds or microseconds, so `was` is compared as finely as
/// it was written.
///
/// Pinned by: `disk::tests`.
fn same_nanos(now: i64, was: u32) -> bool {
    let was = i64::from(was);
    now == was
        || [1_000_i64, 1_000_000].into_iter().any(|unit| {
            was.checked_rem(unit) == Some(0) && now.checked_div(unit) == was.checked_div(unit)
        })
}

/// Every file that Gradle reads from its user home before a build, then and now.
fn changed_settings(model: &ProjectModel) -> Box<[FileUri]> {
    let mut changed: Vec<FileUri> = model
        .user
        .iter()
        .filter(|(uri, was)| settings_digest(Path::new(uri.path())) != Some(*was))
        .map(|(uri, _)| uri.clone())
        .collect();
    let known = |path: &str| model.user.iter().any(|(uri, _)| uri.path() == path);
    for path in settings_now(Path::new(model.home.path())) {
        if let Some(path) = path.to_str()
            && !known(path)
            && let Ok(uri) = FileUri::from_path(path)
        {
            changed.push(uri);
        }
    }
    changed.sort();
    changed.dedup();
    changed.into_boxed_slice()
}

/// The settings files there are, at most [`INIT_SCRIPTS`] of `init.d`. What cannot be listed is
/// given itself, and is then a file that the model does not know.
fn settings_now(home: &Path) -> Vec<PathBuf> {
    let mut found: Vec<PathBuf> = SETTINGS
        .into_iter()
        .map(|name| home.join(name))
        .filter(|path| path.is_file())
        .collect();
    let scripts = home.join("init.d");
    match fs::read_dir(&scripts) {
        Ok(entries) => {
            for (at, entry) in entries.enumerate() {
                match entry {
                    Ok(entry) if at < INIT_SCRIPTS => {
                        found.extend(Some(entry.path()).filter(|path| path.is_file()));
                    }
                    _ => {
                        found.push(scripts);
                        break;
                    }
                }
            }
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(_) => found.push(scripts),
    }
    found
}

/// The digest of a settings file, links followed as Gradle follows them; `None` for what is no
/// regular file, is too large or cannot be read.
fn settings_digest(path: &Path) -> Option<Sha256> {
    let bytes = whole(open(path, OFlags::empty()).ok()?)?;
    Some(digest(&bytes))
}

/// The SHA-256 of `bytes`.
#[must_use]
pub fn digest(bytes: &[u8]) -> Sha256 {
    Sha256(Hasher::digest(bytes).into())
}

#[cfg(test)]
mod tests {
    use super::same_nanos;

    #[test]
    fn should_compare_a_time_as_finely_as_it_was_written_when_a_jvm_cut_it() {
        // given
        let now = 123_456_789;

        // when
        let same = [123_456_789, 123_456_000, 123_000_000].map(|was| same_nanos(now, was));
        let other = [123_456_788, 123_455_000, 122_000_000, 0].map(|was| same_nanos(now, was));

        // then
        assert_eq!(same, [true; 3]);
        assert_eq!(other, [false; 4]);
    }
}
