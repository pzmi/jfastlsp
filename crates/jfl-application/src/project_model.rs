//! The `ProjectModelSource` port (plan §5.7, §6.4, ADR 0048): the Gradle model that our init script
//! wrote when the user ran it, and whether what it names outside the worktree is as it was then.
//!
//! **What a model says:** what each Java compile task of one build was given: its class path in
//! order, its source roots, its release and arguments. **It rests on the inputs of that run**: a
//! model is current while no file that the build may have read has changed ([`RunInputs`],
//! compared by the caller, for they are in the worktree), nor the user's own Gradle settings, nor
//! the JARs ([`ProjectModelSource::outside`]).
//!
//! **Untrusted.** Any program of the user's may have written it, build scripts among them. An
//! implementation refuses it whole ([`ModelRefused`]) or gives one whose every index is in range
//! and whose every path is a [`Place`]; it never gives a part of it.
//!
//! **Shared between worktrees.** What is below the build's root is relative to it
//! ([`Place::Inside`]), so a caller looks it up in the worktree it answers for.
//!
//! The `project_model` contract suite (`jfl_testkit::contracts::project_model`, ver §5) checks every
//! implementation against these promises.

use core::future::Future;
use std::sync::Arc;

use jfl_domain::{FileUri, RelPath};

use crate::blocking::Interrupted;
use crate::source_tree::{FileStat, MTime};

pub mod current;
pub mod layout;
pub mod reader;
pub mod sources;
pub mod tasks;

/// A SHA-256 digest, as the init script writes it: the JVM that runs it has no other in common
/// with us.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Sha256(pub [u8; 32]);

/// Where a file or directory that a model names is.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Place {
    /// The build's root itself.
    Root,
    /// Below the build's root, in whichever worktree is asked about.
    Inside(RelPath),
    /// Anywhere else on this machine.
    Outside(FileUri),
}

/// What a file held when the script ran.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Content {
    /// Its bytes' digest.
    Digest(Sha256),
    /// A symbolic link, with its target as written.
    Link(Box<str>),
    /// Too large to digest: its size alone, which proves nothing about its content.
    Size(u64),
}

/// A file that the build may have read, below the build's root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Input {
    /// Its path from the build's root.
    pub path: RelPath,
    /// What it held.
    pub content: Content,
}

/// Who made an entry of a class path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Origin {
    /// A project of the build, and which of its source sets where the entry is that set's own
    /// output (a repackaged JAR has none).
    Module {
        /// The project's path in the tree of builds, `:core`.
        project: Box<str>,
        /// The source set.
        set: Option<Box<str>>,
    },
    /// A library, by its coordinates, `group:name:version`.
    Library(Box<str>),
    /// Named by its path alone: a file dependency, an annotation processor.
    Unknown,
}

/// A JAR as it was when the script ran.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JarStat {
    /// Its length in bytes.
    pub size: u64,
    /// Its last modification.
    pub mtime: MTime,
    /// Its digest, where its path does not hold one already (Gradle's own cache does).
    pub sha256: Option<Sha256>,
}

/// What `javac` finds in a JAR of the processor path, by the services that it names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Runs {
    /// Annotation processors, which it runs unasked.
    pub processor: bool,
    /// Plugins of the compiler, which it runs by name, or unasked where one says so.
    pub plugin: bool,
}

/// An entry of one or more class paths.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PathEntry {
    /// Where it is.
    pub place: Place,
    /// Whose it is.
    pub origin: Origin,
    /// The task that makes it.
    pub made_by: Option<Box<str>>,
    /// The regular file that was there; `None` for a directory and for an entry not made yet.
    pub jar: Option<JarStat>,
    /// Nothing was there: the build had not made it.
    pub absent: bool,
    /// What `javac` runs of it on a processor path; `None` where nobody looked, and for what is no JAR that can be read.
    pub runs: Option<Runs>,
}

impl PathEntry {
    /// Whether it is of a kind that is known and compared, so that a task on it may claim something: the classes and
    /// resources of a source set, whose sources are the worktree's; a library's file outside the build's root, by its size
    /// and time ([`OutsideChanges::entries`]); a file below the root, by its digest ([`Self::compared_inside`]).
    ///
    /// Anything else is not: what a task makes, a directory of classes, a file that was not there and may come, a file
    /// outside the root that no configuration gave. The same file may be on several tasks' class paths, and which of them have
    /// it from their own configuration only the script knows: [`NoClaim::Origin`].
    ///
    /// Pinned by: `project_model::tasks::tests::should_claim_nothing_when_an_entry_is_of_no_known_kind`.
    #[must_use]
    pub const fn is_known(&self) -> bool {
        match (&self.origin, &self.place) {
            (Origin::Module { set: Some(_), .. }, _) => true,
            (Origin::Library(_), Place::Outside(_)) => self.jar.is_some() && self.made_by.is_none(),
            _ => self.compared_inside().is_some(),
        }
    }

    /// Its path on this machine, in the build whose root is `root`.
    #[must_use]
    pub fn file_in(&self, root: &FileUri) -> Option<FileUri> {
        match &self.place {
            Place::Root => None,
            Place::Inside(path) => root.join(path).ok(),
            Place::Outside(file) => Some(file.clone()),
        }
    }

    /// The file below the build's root whose digest is compared, where this is one.
    #[must_use]
    pub const fn compared_inside(&self) -> Option<(&RelPath, Sha256)> {
        match (self, &self.origin) {
            (_, Origin::Module { set: Some(_), .. }) => None,
            (
                Self {
                    place: Place::Inside(path),
                    made_by: None,
                    jar:
                        Some(JarStat {
                            sha256: Some(digest),
                            ..
                        }),
                    ..
                },
                _,
            ) => Some((path, *digest)),
            _ => None,
        }
    }
}

/// An entry's position in [`ProjectModel::entries`]; in range in every model given out.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EntryId(pub u32);

/// Why the model claims nothing for a compile task.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum NoClaim {
    /// A version that may change with no build file changing: a range, `latest.*`, a snapshot.
    Changing,
    /// A file outside the build's root that the source set's own configuration did not give: which one it is, and by what
    /// version, nobody says.
    Origin,
    /// A rule of the build, a substitution or a forced version chose a module, and not one fixed version: or that it did is
    /// not certain.
    Rule,
    /// A module that does not resolve.
    Unresolved,
    /// Actions were added to the task, which may change what `javac` is given.
    Actions,
    /// A source path is set, so `javac` finds sources by itself.
    SourcePath,
    /// An argument that is not on the script's short list of those that leave alone where `javac` finds a class.
    Arguments,
    /// Another program than the JDK's `javac` is run, or that of another JDK.
    Executable,
    /// The JVM that `javac` runs in has an argument that is not on the script's short list of those that do no harm.
    JvmArguments,
    /// A rule on what modules say of themselves may call one a changing version, and what it said of these is not known.
    Metadata,
    /// The build itself resolved something whose version may change, and may have decided by what it found.
    Resolved,
    /// Something could not be read.
    Error,
    /// Of the whole run: the command line gave it more than the task, properties or another script. Only in
    /// [`ModelRefused::Bare`].
    Command,
    /// Of the whole run: Gradle had properties that are not what its files say, from the environment or from a file that
    /// changed since. Only in [`ModelRefused::Bare`].
    Properties,
    /// Of the whole run: the user's own settings changed while it lasted, or are more than are compared.
    Settings,
    /// Of the whole run: another Gradle ran than the project's wrapper asks for.
    Wrapper,
    /// Of the whole run: Git does not ignore a directory that the build writes in. A file that counts and comes there later is
    /// written where no event of the view's watch tells of it.
    Output,
}

/// A [`NoClaim`] and what it is about, as Gradle names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Reason {
    /// The kind.
    pub why: NoClaim,
    /// The modules, paths or messages.
    pub of: Box<[Box<str>]>,
}

/// The JDK that a task compiles with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Jdk {
    /// Where it is.
    pub home: FileUri,
    /// Its version as it names itself.
    pub version: Box<str>,
    /// Its vendor.
    pub vendor: Box<str>,
}

/// One Java compile task and what it was given.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CompileTask {
    /// Its path in the tree of builds, `:app:compileJava`.
    pub task: Box<str>,
    /// The source set it compiles; `None` for a task that the build added.
    pub set: Option<Box<str>>,
    /// The class path in order. With a `module-info.java` Gradle splits it into module path and
    /// class path, by each JAR's own descriptor.
    pub class_path: Box<[EntryId]>,
    /// The annotation processors' path.
    pub processors: Box<[EntryId]>,
    /// The source set's directories, whether or not they are there.
    pub roots: Box<[Place]>,
    /// Sources it compiles that are below none of `roots`.
    pub stray: Box<[Place]>,
    /// The sources below `roots` one by one, where the build leaves some out: whether it compiles
    /// a file that is not among them is not known.
    pub only: Option<Box<[Place]>>,
    /// Where annotation processors write sources.
    pub generated: Option<Place>,
    /// Where the classes go.
    pub output: Option<Place>,
    /// `--release`.
    pub release: Option<u32>,
    /// `-source`, as the build writes it.
    pub source: Option<Box<str>>,
    /// `-target`, as the build writes it.
    pub target: Option<Box<str>>,
    /// The arguments the build adds that a rule may ask for: the release, what replaces the JDK's own classes, annotation
    /// processors and compiler plugins by name.
    pub args: Box<[Box<str>]>,
    /// There are others, which the script does not write: one may be a secret.
    pub other_args: bool,
    /// The sources' encoding, where the task's own option sets one. One among the arguments comes after it for `javac` and is
    /// not here ([`Self::other_args`]): it changes how a text is read, not which class is found.
    pub encoding: Option<Box<str>>,
    /// The build sets a bootstrap class path, so `java.*` need not be the JDK's own. An argument that does as
    /// much is a reason of the script's ([`NoClaim::Arguments`]).
    pub bootstrap: bool,
    /// It compiles a `module-info.java`.
    pub modular: bool,
    /// The JDK.
    pub jdk: Option<Jdk>,
    /// Why nothing may rest on this task; empty when something may.
    pub no_claim: Box<[Reason]>,
}

/// The model of one build, included builds with it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProjectModel {
    /// The root it was made in; another worktree's when a model is shared.
    pub root: FileUri,
    /// The Gradle that ran.
    pub gradle: Box<str>,
    /// When, in milliseconds since the Unix epoch, by that machine's clock.
    pub made_ms: u64,
    /// Gradle's user home of that run.
    pub home: FileUri,
    /// The roots of `buildSrc` and of the included builds.
    pub builds: Box<[Place]>,
    /// The directories of all projects, `Root` left out, that were there.
    pub projects: Box<[Place]>,
    /// Why nothing may rest on any task; empty when something may.
    pub no_claim: Box<[Reason]>,
    /// The user's own Gradle settings.
    pub user: Box<[(FileUri, Sha256)]>,
    /// The files below the root that the build's code names, or that plugins read by custom, and that Git does not list, as
    /// they were.
    pub unlisted: Box<[Input]>,
    /// Every entry of the class paths, each once.
    pub entries: Box<[PathEntry]>,
    /// The compile tasks.
    pub compiles: Box<[CompileTask]>,
}

impl ProjectModel {
    /// The entry `id` of a class path or a processor path.
    #[must_use]
    pub fn entry(&self, id: EntryId) -> Option<&PathEntry> {
        self.entries.get(usize::try_from(id.0).ok()?)
    }
}

/// The files that a model rests on: read again where a comparison needs them, and not kept, for they
/// are most of a model.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RunInputs {
    /// The files below the root that Git lists, but for the main build's own sources.
    pub inputs: Box<[Input]>,
    /// Inputs that changed while the script ran, so that nothing says which content was read.
    pub changed: Box<[RelPath]>,
}

/// A model as its file has it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelRun {
    /// What it says.
    pub model: Arc<ProjectModel>,
    /// What it rests on.
    pub inputs: Arc<RunInputs>,
    /// The file: another run makes another ([`ProjectModelSource::stamp`]).
    pub stamp: FileStat,
}

/// What a model may hold no more of ([`ModelRefused::TooMuch`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Bound {
    /// Bytes of the file.
    Bytes,
    /// Values, all together: the numbers of the class paths above all.
    Values,
    /// Strings, all together.
    Strings,
    /// Bytes of one string.
    StringBytes,
}

/// Why a model that is there is not used.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ModelRefused {
    /// The run was no plain one, so the script wrote why and nothing else: more on its command line, or properties that no
    /// file says ([`NoClaim::Command`], [`NoClaim::Properties`]).
    #[error("the model was made by a run with more than the build's files")]
    Bare(Box<[Reason]>),
    /// It is no regular file of this user's alone.
    #[error("the model's file is not a regular file that only this user may write")]
    NotOurs,
    /// It could not be read.
    #[error("the model's file could not be read: {0}")]
    Io(std::io::ErrorKind),
    /// Over a bound.
    #[error("the model holds more than its bound: {0:?}")]
    TooMuch(Bound),
    /// Written by another version of the script: run it again.
    #[error("the model was written by another version of the script")]
    OtherVersion,
    /// Not the shape that the script writes.
    #[error("the model is malformed at line {line}, column {column}")]
    Malformed {
        /// The line, from 1.
        line: usize,
        /// The column, from 1.
        column: usize,
    },
    /// A path or an index in it is not one that it may hold.
    #[error("the model names what it may not: {0}")]
    BadValue(&'static str),
    /// It is of another build than the one asked for.
    #[error("the model is of another root")]
    OtherRoot,
    /// The pool shut down, or the job panicked.
    #[error("reading the model was interrupted")]
    Interrupted,
}

impl From<Interrupted> for ModelRefused {
    fn from(_: Interrupted) -> Self {
        Self::Interrupted
    }
}

/// What has changed outside the worktree since the model was made.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct OutsideChanges {
    /// The entries [`Place::Outside`] whose size or modification time is another, or that are
    /// gone, ascending. An entry that was a directory or absent is never here.
    pub entries: Box<[EntryId]>,
    /// The user's Gradle settings that changed, came or went, sorted: the whole model is then not
    /// current.
    pub user: Box<[FileUri]>,
}

impl OutsideChanges {
    /// Nothing changed.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty() && self.user.is_empty()
    }
}

/// What a file below a build's root holds now.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// Its content as the script would write it; `None` when nothing is there, or nothing that can
    /// be read.
    pub content: Option<Content>,
    /// Its text, where it was asked for and the file was digested; what is not UTF-8 is replaced.
    pub text: Option<Box<str>>,
}

/// A directory below a build's root (`""` for the root), and its stat.
pub type NearDir = (Box<str>, FileStat);

/// What lies below a source directory ([`ProjectModelSource::java_below`]), from the build's root.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaBelow {
    /// The directory and each one below it, with its stat; where it is not there, the nearest one above it that is, alone.
    pub dirs: Box<[(Box<str>, FileStat)]>,
    /// The files that a compiler for the JVM may read as sources, by their names ([`crate::languages::source_kind`]).
    pub files: Box<[RelPath]>,
}

/// The models that the init script wrote, by the root of their build.
pub trait ProjectModelSource: Send + Sync + 'static {
    /// The model of the build whose root is `root` (canonical), `None` where none was made.
    /// Never a part of one, and never another build's. Cancel-safe (it only reads).
    fn read(
        &self,
        root: &FileUri,
    ) -> impl Future<Output = Result<Option<ModelRun>, ModelRefused>> + Send;

    /// The file of that model, `None` where there is none or it cannot be looked at: while it is the
    /// same, so is what [`read`](Self::read) gives. Cancel-safe.
    fn stamp(
        &self,
        root: &FileUri,
    ) -> impl Future<Output = Result<Option<FileStat>, ModelRefused>> + Send;

    /// What changes whenever a model is written, any one; `None` before the first. Cancel-safe.
    fn stamp_of_all(&self) -> impl Future<Output = Result<Option<FileStat>, ModelRefused>> + Send;

    /// The stat of each of `paths` below `root`, one for each, in order: a link's own, `None` where
    /// [`contents`](Self::contents) has nothing to say. Cancel-safe.
    fn stats(
        &self,
        root: &FileUri,
        paths: Arc<[RelPath]>,
    ) -> impl Future<Output = Result<Box<[Option<FileStat>]>, ModelRefused>> + Send;

    /// Whether there is nothing at any of `paths` below `root`, links above it followed: it is not found, or is a directory. Whatever
    /// else came of asking says no: a file of any kind or a link there, a file where a directory above it should be, no right to look.
    /// Cancel-safe.
    ///
    /// Pinned by: `jfl_testkit::contracts::project_model`'s case `says_where_nothing_is`.
    fn are_free(
        &self,
        root: &FileUri,
        paths: Arc<[RelPath]>,
    ) -> impl Future<Output = Result<bool, ModelRefused>> + Send;

    /// The nearest directory to each of `dirs` below `root` (`""` for the root) that is there, itself or one above it, and its
    /// stat, which changes with every entry that comes or goes: one for each, in order, a link to a directory being that
    /// directory. `None` where that cannot be said. Cancel-safe.
    fn nearest(
        &self,
        root: &FileUri,
        dirs: Arc<[Box<str>]>,
    ) -> impl Future<Output = Result<Box<[Option<NearDir>]>, ModelRefused>> + Send;

    /// What lies below the source directory `dir` of the build at `root` (`""` for the root), to the bottom. The stat of a directory is
    /// taken before its entries are read. `None` where that is not all known: one of them cannot be read, or there is a link,
    /// a `.git`, a name that is no text, or more than an implementation walks. Cancel-safe.
    fn java_below(
        &self,
        root: &FileUri,
        dir: Box<str>,
    ) -> impl Future<Output = Result<Option<JavaBelow>, ModelRefused>> + Send;

    /// What each of `paths` below `root` holds, one answer for each, in order; with its text when
    /// `text`. Cancel-safe.
    fn contents(
        &self,
        root: &FileUri,
        paths: Arc<[RelPath]>,
        text: bool,
    ) -> impl Future<Output = Result<Box<[Found]>, ModelRefused>> + Send;

    /// The user's Gradle settings that are not as when `model` was made: [`OutsideChanges::user`] alone, for an answer that
    /// rests on it. Cancel-safe.
    fn settings(
        &self,
        model: Arc<ProjectModel>,
    ) -> impl Future<Output = Result<Box<[FileUri]>, ModelRefused>> + Send;

    /// What `model` names outside its build's root and is not as it was. A file that cannot be
    /// looked at has changed. Cancel-safe.
    fn outside(
        &self,
        model: Arc<ProjectModel>,
    ) -> impl Future<Output = Result<OutsideChanges, ModelRefused>> + Send;
}
