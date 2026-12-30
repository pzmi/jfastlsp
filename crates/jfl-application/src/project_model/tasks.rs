//! Which compile task a file belongs to, and which model a file belongs to.
//!
//! [`CompileTasks`] is built once from a model, off every request's path; a request looks one file
//! up in it, by the directories the file is in. Everything is relative to the build's root, so the
//! table of a model made in another worktree serves this one: the file asked about is this
//! worktree's.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use jfl_domain::RelPath;

use super::current::in_source_root;
use super::sources::project_of;
use super::{CompileTask, EntryId, NoClaim, PathEntry, Place, ProjectModel, Reason};

/// The most build roots of one view (PROJ-01).
pub const MAX_BUILDS: usize = 16;

/// What a model says of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskOf<'a> {
    /// No task compiles it.
    None,
    /// This one does, and nothing speaks against what the model says of it.
    One(&'a CompileTask),
    /// This one does, but the model claims nothing for it: its own reasons or the whole run's
    /// ([`CompileTask::no_claim`], [`ProjectModel::no_claim`]), an entry of its class path or its processors' that changed
    /// since or is of no kind that is compared ([`PathEntry::is_known`]), or a bootstrap class path.
    NoClaim(&'a CompileTask),
    /// Several do, or it is not known whether one does: the build leaves out some files of this
    /// source root, and the file was not among those it compiled.
    Unsure,
}

/// The compile tasks of a model by the files they compile.
#[derive(Debug)]
pub struct CompileTasks {
    model: Arc<ProjectModel>,
    /// Source roots, `""` for the build's own; the tasks' positions, ascending.
    roots: HashMap<Box<str>, Vec<u32>>,
    /// Files outside their task's source roots, and all sources of a task that lists them.
    files: HashMap<Box<str>, Vec<u32>>,
    /// The tasks that nothing may rest on, by position.
    no_claim: Box<[bool]>,
}

impl CompileTasks {
    /// The table of `model`, some of whose JARs are not as they were
    /// ([`OutsideChanges::entries`](super::OutsideChanges::entries), ascending).
    #[must_use]
    pub fn of(model: Arc<ProjectModel>, changed: &[EntryId]) -> Self {
        let mut roots: HashMap<Box<str>, Vec<u32>> = HashMap::new();
        let mut files: HashMap<Box<str>, Vec<u32>> = HashMap::new();
        let put = |table: &mut HashMap<Box<str>, Vec<u32>>, at: u32, place: &Place| {
            // What lies outside the build's root is no file of the worktree.
            if let Some(path) = inside(place) {
                let tasks = table.entry(path.into()).or_default();
                if tasks.last() != Some(&at) {
                    tasks.push(at);
                }
            }
        };
        for (at, task) in (0..).zip(model.compiles.iter()) {
            for root in &task.roots {
                put(&mut roots, at, root);
            }
            for file in task.stray.iter().chain(task.only.iter().flatten()) {
                put(&mut files, at, file);
            }
        }
        let on_a_changed_jar = |ids: &[EntryId]| {
            !changed.is_empty() && ids.iter().any(|id| changed.binary_search(id).is_ok())
        };
        let known = |ids: &[EntryId]| {
            ids.iter().all(|id| {
                let at = usize::try_from(id.0).ok();
                let entry = at.and_then(|at| model.entries.get(at));
                entry.is_some_and(PathEntry::is_known)
            })
        };
        let no_claim = model
            .compiles
            .iter()
            .map(|task| {
                let on = [&*task.class_path, &*task.processors];
                !(model.no_claim.is_empty() && task.no_claim.is_empty())
                    || task.bootstrap
                    || on
                        .into_iter()
                        .any(|ids| on_a_changed_jar(ids) || !known(ids))
            })
            .collect();
        Self {
            model,
            roots,
            files,
            no_claim,
        }
    }

    /// The model it was built from.
    #[must_use]
    pub const fn model(&self) -> &Arc<ProjectModel> {
        &self.model
    }

    /// How many tasks nothing may rest on.
    #[must_use]
    pub fn without_a_claim(&self) -> usize {
        self.no_claim.iter().filter(|no| **no).count()
    }

    /// The first task on whose class path something may have another version tomorrow with no build file changing, and what: a
    /// build may have decided by it what another task is given, and leaves no word of that. No task where the build itself asked for it.
    #[must_use]
    pub fn open_version(&self) -> Option<(Option<&str>, &str)> {
        fn first(reasons: &[Reason]) -> Option<&str> {
            let open = |reason: &&Reason| {
                matches!(
                    reason.why,
                    NoClaim::Changing | NoClaim::Resolved | NoClaim::Metadata
                )
            };
            let reason = reasons.iter().find(open)?;
            Some(reason.of.first().map_or("", |of| of))
        }
        let mut tasks = self.model.compiles.iter();
        tasks
            .find_map(|task| Some((Some(&*task.task), first(&task.no_claim)?)))
            .or_else(|| Some((None, first(&self.model.no_claim)?)))
    }

    /// What comes on the class path of `task` before what its project's main sources are made into, where that is on it: a class of
    /// main's may be another one's there, and nothing rests on the model ([`super::layout`]).
    #[must_use]
    pub fn ahead_of_main(&self, task: &CompileTask) -> Option<&PathEntry> {
        let main = |task: &&CompileTask| task.set.as_deref() == Some("main");
        let mut mains = self.model.compiles.iter().filter(main);
        let main = mains.find(|main| project_of(main) == project_of(task))?;
        let mut entries = task
            .class_path
            .iter()
            .filter_map(|id| self.model.entry(*id));
        let first = entries.next()?;
        let made = |entry: &PathEntry| entry.made_by.as_ref() == Some(&main.task);
        (task.task != main.task && !made(first) && entries.any(made)).then_some(first)
    }

    /// The task that compiles `file`, given from the build's root.
    ///
    /// One lookup for each directory the file is in.
    ///
    /// Pinned by: `project_model::tasks::tests`.
    #[must_use]
    pub fn task(&self, file: &RelPath) -> TaskOf<'_> {
        let named = self.files.get(file.as_str()).map_or(&[][..], Vec::as_slice);
        let mut met: Option<u32> = None;
        // Whether `at` is the only task so far.
        let mut one = |at: u32| *met.get_or_insert(at) == at;
        if !named.iter().all(|at| one(*at)) {
            return TaskOf::Unsure;
        }
        for directory in directories(file) {
            for at in self.roots.get(directory).into_iter().flatten() {
                let listed = self.at(*at).is_some_and(|task| task.only.is_some());
                if (listed && !named.contains(at)) || !one(*at) {
                    return TaskOf::Unsure;
                }
            }
        }
        let Some(at) = met else {
            return TaskOf::None;
        };
        let claims = usize::try_from(at)
            .ok()
            .and_then(|at| self.no_claim.get(at))
            == Some(&false);
        match self.at(at) {
            Some(task) if claims => TaskOf::One(task),
            Some(task) => TaskOf::NoClaim(task),
            None => TaskOf::None,
        }
    }

    fn at(&self, at: u32) -> Option<&CompileTask> {
        self.model.compiles.get(usize::try_from(at).ok()?)
    }
}

fn inside(place: &Place) -> Option<&str> {
    match place {
        Place::Root => Some(""),
        Place::Inside(path) => Some(path.as_str()),
        Place::Outside(_) => None,
    }
}

/// The directories that `file` is in, innermost first, the root (`""`) last.
fn directories(file: &RelPath) -> impl Iterator<Item = &str> {
    fn above<'a>(directory: &&'a str) -> Option<&'a str> {
        let directory: &'a str = directory;
        if directory.is_empty() {
            return None;
        }
        Some(directory.rsplit_once('/').map_or("", |(parent, _)| parent))
    }
    core::iter::successors(Some(file.directory()), above)
}

/// The builds of a view: the directories of the settings files it lists.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct BuildRoots {
    /// Their directories from the view's root, `""` for the root itself; at most [`MAX_BUILDS`],
    /// the ones nearest to the root.
    roots: BTreeSet<Box<str>>,
    /// How many more there are.
    left_out: usize,
}

impl BuildRoots {
    /// The builds among the files `listed` of a view. A settings file in a source root belongs to a
    /// test's data.
    ///
    /// Pinned by: `project_model::tasks::tests`.
    #[must_use]
    pub fn of<'a>(listed: impl IntoIterator<Item = &'a RelPath>) -> Self {
        let found: BTreeSet<(usize, &str)> = listed
            .into_iter()
            .filter(|path| {
                ["settings.gradle", "settings.gradle.kts"].contains(&path.file_name())
                    && !in_source_root(path)
            })
            .map(|path| (path.components().count(), path.directory()))
            .collect();
        Self {
            left_out: found.len().saturating_sub(MAX_BUILDS),
            roots: found
                .into_iter()
                .take(MAX_BUILDS)
                .map(|(_, directory)| directory.into())
                .collect(),
        }
    }

    /// The directories, sorted.
    pub fn roots(&self) -> impl Iterator<Item = &str> {
        self.roots.iter().map(|root| &**root)
    }

    /// How many settings files are over [`MAX_BUILDS`].
    #[must_use]
    pub const fn left_out(&self) -> usize {
        self.left_out
    }

    /// Takes out the builds that are part of another: `models` has the model of each build that has
    /// one, by its root, and an included build is in the model of the one that includes it.
    pub fn join_included(&mut self, models: &BTreeMap<Box<str>, Arc<ProjectModel>>) {
        for (root, model) in models {
            for build in model.builds.iter().filter_map(inside) {
                let build = match (&**root, build) {
                    (_, "") => continue,
                    ("", build) => build.into(),
                    (root, build) => format!("{root}/{build}"),
                };
                self.roots.remove(build.as_str());
            }
        }
    }

    /// The innermost build that `file` is in, and the file's path from there.
    #[must_use]
    pub fn build_of(&self, file: &RelPath) -> Option<(&str, RelPath)> {
        innermost(file, |directory| {
            self.roots.get(directory).map(|root| &**root)
        })
    }
}

/// The innermost directory with `file` in it that `root` knows as a build, and the file's path from there.
pub(super) fn innermost<'r>(
    file: &RelPath,
    root: impl FnMut(&str) -> Option<&'r str>,
) -> Option<(&'r str, RelPath)> {
    let root = directories(file).find_map(root)?;
    let below = match root {
        "" => file.as_str(),
        root => file.as_str().strip_prefix(root)?.strip_prefix('/')?,
    };
    Some((root, RelPath::new(below).ok()?))
}

#[cfg(test)]
mod tests {
    use jfl_domain::FileUri;

    use super::*;
    use crate::project_model::{JarStat, Origin, Reason, Sha256};
    use crate::source_tree::MTime;

    fn path(text: &str) -> RelPath {
        RelPath::new(text).unwrap()
    }

    fn place(text: &str) -> Place {
        match text {
            "." => Place::Root,
            text if text.starts_with('/') => Place::Outside(FileUri::from_path(text).unwrap()),
            text => Place::Inside(path(text)),
        }
    }

    fn task(name: &str, roots: &[&str]) -> CompileTask {
        CompileTask {
            task: name.into(),
            set: None,
            class_path: Box::default(),
            processors: Box::default(),
            roots: roots.iter().copied().map(place).collect(),
            stray: Box::default(),
            only: None,
            generated: None,
            output: None,
            release: None,
            source: None,
            target: None,
            args: Box::default(),
            other_args: false,
            encoding: None,
            bootstrap: false,
            modular: false,
            jdk: None,
            no_claim: Box::default(),
        }
    }

    fn library() -> PathEntry {
        PathEntry {
            place: Place::Outside(FileUri::from_path("/cache/l.jar").unwrap()),
            origin: Origin::Library("made:l:1".into()),
            made_by: None,
            jar: Some(JarStat {
                size: 1,
                mtime: MTime { secs: 0, nanos: 0 },
                sha256: None,
            }),
            absent: false,
            runs: None,
        }
    }

    fn model(builds: &[&str], compiles: Vec<CompileTask>) -> Arc<ProjectModel> {
        let uri = |path| FileUri::from_path(path).unwrap();
        Arc::new(ProjectModel {
            root: uri("/main"),
            gradle: "9.9.1".into(),
            made_ms: 0,
            home: uri("/home/.gradle"),
            builds: builds.iter().copied().map(place).collect(),
            projects: Box::default(),
            no_claim: Box::default(),
            unlisted: Box::default(),
            user: Box::default(),
            entries: vec![library(); 8].into(),
            compiles: compiles.into_boxed_slice(),
        })
    }

    fn name(of: TaskOf<'_>) -> String {
        match of {
            TaskOf::None => "none".into(),
            TaskOf::One(task) => task.task.to_string(),
            TaskOf::NoClaim(task) => format!("no claim {}", task.task),
            TaskOf::Unsure => "unsure".into(),
        }
    }

    #[test]
    fn should_give_the_task_of_a_file_when_one_source_root_holds_it() {
        // given
        let mut stray = task("stray", &["/outside/src"]);
        stray.stray = Box::new([place("more/x/More.java")]);
        let model = model(
            &[],
            vec![
                task("main", &["app/src/main/java", "app/gen"]),
                task("test", &["app/src/test/java"]),
                stray,
            ],
        );
        let tasks = CompileTasks::of(model, &[]);
        let cases = [
            ("app/src/main/java/a/A.java", "main"),
            ("app/src/main/java/A.java", "main"),
            ("app/gen/G.java", "main"),
            ("app/src/test/java/a/A.java", "test"),
            ("more/x/More.java", "stray"),
            ("more/x/Other.java", "none"),
            ("app/src/main/javax/A.java", "none"),
            ("app/src/main/java", "none"),
            ("A.java", "none"),
        ];

        for (file, expected) in cases {
            // when
            let found = tasks.task(&path(file));

            // then
            assert_eq!(name(found), expected, "{file}");
        }
    }

    #[test]
    fn should_be_unsure_when_several_tasks_compile_a_file_or_one_may_leave_it_out() {
        // given
        let mut filtered = task("filtered", &["f/java"]);
        filtered.only = Some(Box::new([place("f/java/In.java")]));
        let model = model(
            &[],
            vec![
                task("whole", &["src"]),
                task("part", &["src/part"]),
                task("twice", &["twice", "twice"]),
                filtered,
            ],
        );
        let tasks = CompileTasks::of(model, &[]);
        let cases = [
            ("src/A.java", "whole"),
            ("src/part/A.java", "unsure"),
            ("twice/A.java", "twice"),
            ("f/java/In.java", "filtered"),
            ("f/java/New.java", "unsure"),
        ];

        for (file, expected) in cases {
            // when
            let found = tasks.task(&path(file));

            // then
            assert_eq!(name(found), expected, "{file}");
        }
    }

    #[test]
    fn should_hold_every_file_when_a_source_root_is_the_build_s_own_root() {
        // given
        let tasks = CompileTasks::of(model(&[], vec![task("all", &["."])]), &[]);

        // when
        let found = ["A.java", "a/b/C.java"].map(|file| name(tasks.task(&path(file))));

        // then
        assert_eq!(found, ["all", "all"]);
    }

    #[test]
    fn should_claim_nothing_when_a_task_has_a_reason_or_one_of_its_jars_changed() {
        // given
        let mut reason = task("reason", &["a"]);
        reason.no_claim = Box::new([Reason {
            why: NoClaim::Changing,
            of: Box::default(),
        }]);
        let on = |name, root, jars: &[u32]| {
            let mut task = task(name, &[root]);
            task.class_path = jars.iter().copied().map(EntryId).collect();
            task
        };
        let model = model(
            &[],
            vec![reason, on("old", "b", &[4, 7]), on("same", "c", &[4])],
        );

        // when
        let tasks = CompileTasks::of(model, &[EntryId(5), EntryId(7)]);

        // then
        let found = ["a/A.java", "b/A.java", "c/A.java"].map(|file| name(tasks.task(&path(file))));
        assert_eq!(found, ["no claim reason", "no claim old", "same"]);
        assert_eq!(tasks.without_a_claim(), 2);
    }

    #[test]
    fn should_claim_nothing_when_an_entry_is_of_no_known_kind() {
        // given
        let inside = || Place::Inside(path("lib/a.jar"));
        let set = |set: Option<&str>| Origin::Module {
            project: ":m".into(),
            set: set.map(Into::into),
        };
        let digested = library().jar.map(|jar| JarStat {
            sha256: Some(Sha256([0; 32])),
            ..jar
        });
        let with = |change: &dyn Fn(&mut PathEntry)| {
            let mut entry = library();
            change(&mut entry);
            entry
        };
        let known = [
            library(),
            with(&|e| (e.origin, e.jar, e.absent) = (set(Some("main")), None, true)),
            with(&|e| (e.place, e.origin, e.jar) = (inside(), Origin::Unknown, digested)),
            with(&|e| (e.place, e.jar) = (inside(), digested)),
        ];
        let unknown = [
            with(&|e| e.origin = Origin::Unknown),
            with(&|e| (e.jar, e.absent) = (None, true)),
            with(&|e| e.jar = None),
            with(&|e| e.made_by = Some(":t".into())),
            with(&|e| (e.place, e.jar, e.made_by) = (inside(), digested, Some(":t".into()))),
            with(&|e| (e.origin, e.jar) = (set(None), None)),
            with(&|e| e.place = inside()),
        ];
        let claims = |entry: &PathEntry, of_processors: bool| {
            let mut task = task("t", &["a"]);
            let ids: Box<[EntryId]> = Box::new([EntryId(0)]);
            if of_processors {
                task.processors = ids;
            } else {
                task.class_path = ids;
            }
            let mut model = Arc::unwrap_or_clone(model(&[], vec![task]));
            model.entries = Box::new([entry.clone()]);
            CompileTasks::of(Arc::new(model), &[]).without_a_claim() == 0
        };

        // when
        let of = |entries: &[PathEntry]| -> Vec<[bool; 2]> {
            entries
                .iter()
                .map(|e| [false, true].map(|p| claims(e, p)))
                .collect()
        };

        // then
        assert_eq!(of(&known), [[true; 2]; 4]);
        assert_eq!(of(&unknown), [[false; 2]; 7]);
    }

    #[test]
    fn should_claim_nothing_when_the_whole_run_or_a_bootstrap_class_path_speaks_against_it() {
        // given
        let mut boot = task("boot", &["b"]);
        boot.bootstrap = true;
        let plain = model(&[], vec![task("t", &["a"]), boot]);
        let mut odd = Arc::unwrap_or_clone(Arc::clone(&plain));
        odd.no_claim = Box::new([Reason {
            why: NoClaim::Command,
            of: Box::default(),
        }]);

        // when
        let silent =
            [plain, Arc::new(odd)].map(|model| CompileTasks::of(model, &[]).without_a_claim());

        // then
        assert_eq!(silent, [1, 2]);
    }

    #[test]
    fn should_take_the_innermost_build_when_a_view_has_several() {
        // given
        let listed = [
            "settings.gradle",
            "inc/settings.gradle.kts",
            "deep/er/settings.gradle",
            "src/test/resources/it/settings.gradle",
            "settings.gradle.bak",
        ]
        .map(path);
        let mut builds = BuildRoots::of(&listed);
        let models = BTreeMap::from([(Box::from(""), model(&["inc", "/elsewhere"], vec![]))]);

        // when
        let before: Vec<String> = builds.roots().map(str::to_owned).collect();
        builds.join_included(&models);

        // then
        assert_eq!(before, ["", "deep/er", "inc"]);
        assert_eq!(builds.left_out(), 0);
        let build_of = |file: &str| builds.build_of(&path(file)).map(|(b, f)| (b.to_owned(), f));
        assert_eq!(
            build_of("inc/A.java"),
            Some((String::new(), path("inc/A.java")))
        );
        assert_eq!(
            build_of("deep/er/a/A.java"),
            Some(("deep/er".into(), path("a/A.java")))
        );
        assert_eq!(
            build_of("deep/A.java"),
            Some((String::new(), path("deep/A.java")))
        );
    }

    #[test]
    fn should_keep_the_builds_nearest_to_the_root_when_there_are_too_many() {
        // given
        let mut listed: Vec<RelPath> = (0..MAX_BUILDS + 2)
            .map(|n| path(&format!("a/b/m{n:02}/settings.gradle")))
            .collect();
        listed.push(path("z/settings.gradle"));

        // when
        let builds = BuildRoots::of(&listed);

        // then
        assert_eq!(builds.left_out(), 3);
        assert_eq!(builds.roots().count(), MAX_BUILDS);
        assert!(builds.roots().any(|root| root == "z"));
        assert_eq!(builds.build_of(&path("a/A.java")), None);
    }
}
