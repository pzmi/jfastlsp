//! What the current models of a view's builds say of its source layout: whether a test is compiled against the main sources
//! beside it (PROJ-02, ADR 0049).
//!
//! **What holds for a yes** (each source set by itself, and nothing else makes one):
//!
//! 1. the innermost build that both files are in has a current model, and no build of the view is unknown;
//! 2. exactly one task compiles each file, and its model claims something for it ([`TaskOf::One`]);
//! 3. the class path of the test's task starts with what the main sources' task makes: else another class of the name may come first,
//!    of a library, or of Kotlin's or Groovy's output of the test's set or of main's, there or not yet;
//! 4. in each source directory of the test's task the view has files, and none of them may declare the type unseen: else a
//!    type of the test's own may be meant; nor may a file there that Git does not list, nor one of the test's generated sources
//!    ([`super::sources`]), which is asked again when the answer is there;
//! 5. what `javac` runs beside itself for the test's task writes no class ([`writes_no_class`]): else a generator may write one of
//!    the name, and nothing shows it before the first build;
//! 6. no task of the build has a version on its class path that may change with no build file changing
//!    ([`CompileTasks::open_version`]): a build may choose by it what the tests are given, and the model has no word of that;
//! 7. in no directory that a task of the build compiles, or writes sources or classes to, is there another class of the name,
//!    whether or not Git ignores it. The disk is asked when the answer is there ([`SourceSets::are_as_they_were`]);
//! 8. each JAR of the test's class path was read, wherever it is, and is still that file when the answer is there. Whether one of them
//!    or of the caches has the class is asked beside this ([`crate::library_names::LibraryNames::copy_of`]).
//!
//! A no says that the test's class path has nothing of the project's own. Whatever is neither is not known, and what rests on the
//! layout stays likely.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

use jfl_domain::{FileUri, RelPath};

use super::current::{Standing, Unwatched};
use super::reader::{BuildModelState, ViewModels};
use super::sources::{directories_of, project_of};
use super::tasks::{CompileTasks, TaskOf, innermost};
use super::{
    CompileTask, EntryId, JarStat, Origin, PathEntry, Place, ProjectModel, ProjectModelSource, Runs,
};
use crate::source_tree::FileStat;

/// Whether a build bears a premise out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Borne {
    /// It does. The test is compiled with a JDK of this release (`8`, `21`).
    Yes(u32),
    /// It says otherwise.
    No,
    /// It says nothing that anything may rest on.
    Unknown,
}

/// By the build's directory from the view's root; `None` where nothing rests on its model.
type Builds = BTreeMap<Box<str>, Option<(Arc<CompileTasks>, Unwatched)>>;

/// By a build's directory and a source directory of it.
type Held = BTreeMap<(Box<str>, Box<str>), bool>;

/// The source sets of a view, by the current models of its builds, for one answer ([`Self::for_an_answer`]).
#[derive(Debug, Clone)]
pub struct SourceSets {
    builds: Arc<Builds>,
    /// Whether they said anything but [`Borne::Unknown`].
    said: Arc<AtomicBool>,
    /// What their yes holds for.
    rests: Arc<Mutex<Rests>>,
    /// Whether the view of the answer has each file there that Git listed at the look.
    held: Arc<Mutex<Held>>,
}

/// What a yes holds for.
#[derive(Debug, Default)]
struct Rests {
    /// The classes.
    classes: BTreeSet<Class>,
    /// The JARs of the class paths, as they were read.
    jars: BTreeMap<FileUri, FileStat>,
    /// The source directories of the tests, by their build.
    sources: BTreeMap<Box<str>, BTreeSet<Box<str>>>,
    /// The directories of the class paths, whoever makes them and wherever they stand, by their build.
    directories: BTreeMap<Box<str>, BTreeSet<EntryId>>,
}

/// A class of main's that a test is said to mean.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Class {
    /// Its build's directory in the view.
    build: Box<str>,
    /// Where the task that compiles it writes classes.
    output: Option<Place>,
    /// Its file, from the build's directory.
    file: RelPath,
    /// Its name as a path, `a/b/C`.
    name: Box<str>,
}

/// The most files that the disk is asked for beside a model's own, 1 to 2 µs each. A build of 700 compile tasks has 2,100 for a
/// class; with more, nothing rests on the model.
pub const MAX_OTHERS: usize = 16_384;

impl SourceSets {
    /// Those of `models`; `None` where no answer could rest on one.
    #[must_use]
    pub fn of(models: &ViewModels) -> Option<Self> {
        if models.left_out > 0 || models.failed.is_some() {
            return None;
        }
        let current = |model: &BuildModelState| match model {
            BuildModelState::Read {
                tasks,
                standing: Standing::Current,
                unwatched,
                ..
            } if tasks.open_version().is_none() => Some((Arc::clone(tasks), unwatched.clone())),
            _ => None,
        };
        let builds = models.builds.iter();
        let builds: Builds = builds
            .map(|build| (build.dir.clone(), current(&build.model)))
            .collect();
        let any = builds.values().any(Option::is_some);
        any.then(|| Self {
            builds: Arc::new(builds),
            said: Arc::default(),
            rests: Arc::default(),
            held: Arc::default(),
        })
    }

    /// The same, that have said nothing yet.
    #[must_use]
    pub fn for_an_answer(&self) -> Self {
        Self {
            builds: Arc::clone(&self.builds),
            said: Arc::default(),
            rests: Arc::default(),
            held: Arc::default(),
        }
    }

    /// Whether `test` is compiled against `main`, both given from the view's root, for the class `name` of `main` (`a/b/C`). `sees`
    /// says of a source directory, given from there too, that no type of that name is in it unseen, `has` of a source file there that the
    /// view has all that it declares, and `read` which file was read of a JAR, if it was.
    ///
    /// Pinned by: `jfl-composition`'s `tests/definitions/source_sets.rs`.
    #[must_use]
    pub fn compiled_against(
        &self,
        test: &RelPath,
        main: &RelPath,
        name: &str,
        sees: impl FnMut(&str) -> bool,
        has: impl Fn(&RelPath) -> bool,
        read: impl Fn(&FileUri) -> Option<FileStat>,
    ) -> Borne {
        let borne = self.borne(test, main, name, sees, has, read);
        let borne = borne.unwrap_or(Borne::Unknown);
        if borne != Borne::Unknown {
            self.said.store(true, Ordering::Relaxed);
        }
        borne
    }

    /// The JARs of the class paths, with what the models say of each: another list is another build's, or the build's after it changed.
    #[must_use]
    pub fn jars(&self) -> BTreeMap<FileUri, Option<JarStat>> {
        let mut jars = BTreeMap::new();
        for (tasks, unwatched) in self.builds.values().flatten() {
            let model = tasks.model();
            let paths = model.compiles.iter().flat_map(|task| &task.class_path);
            let ids: BTreeSet<EntryId> = paths.copied().collect();
            for entry in ids.into_iter().filter_map(|id| model.entry(id)) {
                if !is_a_directory(entry) {
                    let file = entry.file_in(unwatched.root());
                    jars.extend(file.map(|file| (file, entry.jar)));
                }
            }
        }
        jars
    }

    /// Whether anything in the answer may rest on them.
    #[must_use]
    pub fn said(&self) -> bool {
        self.said.load(Ordering::Relaxed)
    }

    /// Whether what no event of the view's watch tells of is still as the look found it ([`Unwatched::is_as_it_was`]), in every
    /// build that has a say; and whether no class that they said yes for is anywhere else that a task of its build reads
    /// or writes ([`Self::others`]), and each JAR of its class path is the file that was read.
    ///
    /// Pinned by: `jfl-composition`'s `tests/definitions/source_sets.rs`.
    pub async fn are_as_they_were<S: ProjectModelSource>(&self, source: &S) -> bool {
        let Some(others) = self.others() else {
            return false;
        };
        for (root, paths) in others {
            if source.are_free(&root, paths.into()).await != Ok(true) {
                return false;
            }
        }
        let sources = {
            let rests = self.rests.lock().unwrap_or_else(PoisonError::into_inner);
            rests.sources.clone()
        };
        for (build, dirs) in sources {
            let Some(Some((_, unwatched))) = self.builds.get(&build) else {
                return false;
            };
            let (sources, root) = (unwatched.sources(), unwatched.root());
            if !sources.are_as_they_were(source, root, &dirs).await {
                return false;
            }
        }
        let (jars, was): (Vec<RelPath>, Vec<FileStat>) = {
            let rests = self.rests.lock().unwrap_or_else(PoisonError::into_inner);
            let jars = rests.jars.iter();
            let below = |(jar, stat): (&FileUri, &FileStat)| {
                Some((RelPath::new(jar.path().strip_prefix('/')?).ok()?, *stat))
            };
            let Some(jars) = jars.map(below).collect::<Option<Vec<_>>>() else {
                return false;
            };
            jars.into_iter().unzip()
        };
        if !jars.is_empty() {
            let Ok(top) = FileUri::from_path("/") else {
                return false;
            };
            let now = source.stats(&top, jars.into()).await;
            if !now.is_ok_and(|now| {
                now.iter()
                    .eq(was.into_iter().map(Some).collect::<Vec<_>>().iter())
            }) {
                return false;
            }
        }
        for (_, unwatched) in self.builds.values().flatten() {
            if !unwatched.is_as_it_was(source).await {
                return false;
            }
        }
        true
    }

    /// The files that would be another class of a name that they said yes for, by the directory that they are in or below:
    /// the source of it where a task has sources or its processors write them, but for main's own, and its class file where a task
    /// writes classes and in each directory of the tests' class paths, but for the one that main's own task makes. And each such
    /// directory itself: where a JAR is by now, or a link, nobody looked. A source that has another file's name is known beside this
    /// ([`super::sources::UnlistedSources`]), and one that is not generated yet is not among them.
    /// `None` where they are more than [`MAX_OTHERS`].
    fn others(&self) -> Option<BTreeMap<FileUri, Vec<RelPath>>> {
        let mut others: BTreeMap<FileUri, Vec<RelPath>> = BTreeMap::new();
        let mut count = 0_usize;
        let rests = self.rests.lock().unwrap_or_else(PoisonError::into_inner);
        for class in &rests.classes {
            let (tasks, unwatched) = self.builds.get(&class.build)?.as_ref()?;
            let compiles = &tasks.model().compiles;
            // Each directory once: two source sets may have the same one.
            let mut places = BTreeSet::new();
            for task in compiles {
                places.extend(task.roots.iter().map(|at| (at, "java")));
                places.extend(task.generated.iter().map(|at| (at, "java")));
                let made = task.output.iter();
                places.extend(
                    made.filter(|at| Some(*at) != class.output.as_ref())
                        .map(|at| (at, "class")),
                );
            }
            // What no such task makes: resources, another compiler's classes, the output of an included build.
            let on_paths = rests.directories.get(&class.build).into_iter().flatten();
            for id in on_paths {
                let at = &tasks.model().entry(*id)?.place;
                if Some(at) != class.output.as_ref() {
                    places.insert((at, "class"));
                }
            }
            for (at, end) in places {
                count = count.checked_add(1).filter(|count| *count <= MAX_OTHERS)?;
                let name = format!("{}.{end}", class.name);
                let (root, path) = match at {
                    Place::Root => (unwatched.root(), name),
                    Place::Inside(dir) => (unwatched.root(), format!("{dir}/{name}")),
                    Place::Outside(dir) => (dir, name),
                };
                let path = RelPath::new(&path).ok()?;
                if root == unwatched.root() && path == class.file {
                    continue;
                }
                match others.get_mut(root) {
                    Some(paths) => paths.push(path),
                    None => {
                        others.insert(root.clone(), vec![path]);
                    }
                }
            }
        }
        let top = FileUri::from_path("/").ok()?;
        for (build, on_paths) in &rests.directories {
            let (tasks, unwatched) = self.builds.get(build)?.as_ref()?;
            for id in on_paths {
                let (root, path) = match &tasks.model().entry(*id)?.place {
                    Place::Root => continue,
                    Place::Inside(dir) => (unwatched.root(), dir.clone()),
                    Place::Outside(dir) => {
                        (&top, RelPath::new(dir.path().strip_prefix('/')?).ok()?)
                    }
                };
                count = count.checked_add(1).filter(|count| *count <= MAX_OTHERS)?;
                others.entry(root.clone()).or_default().push(path);
            }
        }
        Some(others)
    }

    fn borne(
        &self,
        test: &RelPath,
        main: &RelPath,
        name: &str,
        mut sees: impl FnMut(&str) -> bool,
        has: impl Fn(&RelPath) -> bool,
        read: impl Fn(&FileUri) -> Option<FileStat>,
    ) -> Option<Borne> {
        let known = |dir: &str| self.builds.get_key_value(dir).map(|(root, _)| &**root);
        let at = |file| innermost(file, known);
        let ((build, test), (other, main)) = (at(test)?, at(main)?);
        if build != other {
            return None;
        }
        let (tasks, unwatched) = self.builds.get(build)?.as_ref()?;
        let (TaskOf::One(of_test), TaskOf::One(of_main)) = (tasks.task(&test), tasks.task(&main))
        else {
            return None;
        };
        let mut from_the_root = |place: &Place| match (build, place) {
            (_, Place::Outside(_)) => false,
            (dir, Place::Root) => sees(dir),
            ("", Place::Inside(path)) => sees(path.as_str()),
            (dir, Place::Inside(path)) => sees(&format!("{dir}/{path}")),
        };
        let mut entries = Vec::with_capacity(of_test.class_path.len());
        for id in &of_test.class_path {
            entries.push(tasks.model().entry(*id)?);
        }
        let mut seen = || {
            if !writes_no_class(of_test, tasks.model()) {
                return None;
            }
            let release = release_of(&of_test.jdk.as_ref()?.version)?;
            // A source that is in no directory of the set is by itself, and where it is nobody asked.
            let all = of_test.stray.is_empty() && of_test.roots.iter().all(&mut from_the_root);
            if !all {
                return None;
            }
            let dirs = directories_of(of_test)?;
            let simple = name.rsplit('/').next()?;
            let from_the_view = |file: &RelPath| match build {
                "" => has(file),
                dir => {
                    RelPath::new(&format!("{dir}/{}", file.as_str())).is_ok_and(|file| has(&file))
                }
            };
            // Asked once an answer: which files a view has is the same for every name.
            let has = |dir: &str, listed: &[RelPath]| {
                let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
                let key = (Box::from(build), Box::from(dir));
                *held
                    .entry(key)
                    .or_insert_with(|| listed.iter().all(from_the_view))
            };
            if !unwatched.sources().lack(&dirs, simple, has) {
                return None;
            }
            let (mut jars, mut directories) = (Vec::new(), Vec::new());
            for (id, entry) in of_test.class_path.iter().zip(&entries) {
                if is_a_directory(entry) {
                    directories.push(*id);
                } else {
                    let jar = entry.file_in(unwatched.root())?;
                    let file = read(&jar)?;
                    jars.push((jar, file));
                }
            }
            let class = Class {
                build: build.into(),
                output: of_main.output.clone(),
                file: main.clone(),
                name: name.into(),
            };
            let mut rests = self.rests.lock().unwrap_or_else(PoisonError::into_inner);
            rests.classes.insert(class);
            rests.jars.extend(jars);
            let on_paths = rests.directories.entry(build.into()).or_default();
            on_paths.extend(directories);
            let of_build = rests.sources.entry(build.into()).or_default();
            of_build.extend(dirs.into_iter().map(Into::into));
            Some(Borne::Yes(release))
        };
        if of_test.task == of_main.task {
            return seen();
        }
        let made = |entry: &&PathEntry| entry.made_by.as_ref() == Some(&of_main.task);
        let Some(at) = entries.iter().position(made) else {
            let elsewhere = |entry: &&PathEntry| match &entry.origin {
                Origin::Module { project, .. } => **project != *project_of(of_main),
                Origin::Library(_) => true,
                Origin::Unknown => false,
            };
            return entries.iter().all(elsewhere).then_some(Borne::No);
        };
        // Before main's own classes the class path may have the same class of another compiler: Kotlin's or Groovy's output of the test's
        // set or of main's, whether it is there yet or not.
        (at == 0).then(seen)?
    }
}

/// Whether an entry of a class path is a directory of a source set's output, which the disk is asked about; any other has to be a
/// JAR that was read.
const fn is_a_directory(entry: &PathEntry) -> bool {
    matches!(entry.origin, Origin::Module { set: Some(_), .. }) && entry.jar.is_none()
}

/// Whether nothing that `javac` runs for `task` beside itself writes a class that is not there already: it runs none, or each
/// entry of the processor path is a JAR that was looked into and has none but these.
///
/// - **Lombok's processor** (`org.projectlombok:lombok`): it adds to the classes that are being compiled, nested classes too. Of 1.18.38
///   `javac` made no other file, over the features of `tools/javac-bindings/lombok`.
/// - **Error Prone's plugin** (`com.google.errorprone:error_prone_core`): it reports on the sources, and has no processor. With
///   any other plugin on `javac`'s command line the task claims nothing (the script's `SAFE`).
///
/// A processor is known by the library that the model names, and never by its file. Whatever is not here refuses.
///
/// Pinned by: `jfl-composition`'s `tests/definitions/source_sets.rs`.
fn writes_no_class(task: &CompileTask, model: &ProjectModel) -> bool {
    let mut said = task.args.iter().filter(|arg| arg.starts_with("-proc:"));
    if said.clone().next().is_some() && said.all(|arg| &**arg == "-proc:none") {
        return true;
    }
    task.processors.iter().all(|id| {
        let Some(entry) = model.entry(*id) else {
            return false;
        };
        let of = |library: &str| match &entry.origin {
            Origin::Library(name) => name
                .strip_prefix(library)
                .is_some_and(|version| version.starts_with(':')),
            Origin::Module { .. } | Origin::Unknown => false,
        };
        let Some(Runs { processor, plugin }) = entry.runs else {
            return false;
        };
        (!processor || of("org.projectlombok:lombok"))
            && (!plugin || of("com.google.errorprone:error_prone_core"))
    })
}

/// The release of a JDK by its version as it names itself: `21.0.5+11-LTS`, `1.8.0_392`.
fn release_of(version: &str) -> Option<u32> {
    let mut numbers = version.split(|c: char| !c.is_ascii_digit());
    let first = numbers.next()?.parse().ok()?;
    if first == 1 {
        numbers.next()?.parse().ok()
    } else {
        Some(first)
    }
}
