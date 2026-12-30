//! Which model serves the builds of which worktree, and how much is read again for it, over a
//! repository and models in memory.

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::{Arc, Mutex};
    use std::time::Duration;

    use jfl_application::project_model::current::{
        Listed, Looker, Parts, Seen, Stale, Standing, Unwatched,
    };
    use jfl_application::project_model::reader::{
        BuildModelState, MAX_CANDIDATES, ModelReader, Models,
    };
    use jfl_application::project_model::tasks::{CompileTasks, TaskOf};
    use jfl_application::source_tree::FileStat;
    use jfl_application::{
        CompileTask, Content, EntryId, Found, Input, JarStat, MTime, ModelRefused, ModelRun,
        NearDir, Origin, OutsideChanges, PathEntry, Place, ProjectModel, ProjectModelSource,
        RunInputs, Sha256,
    };
    use jfl_domain::{FileUri, RelPath};
    use jfl_testkit::exec::{InlinePool, block_on};
    use jfl_testkit::fakes::clock::FakeWallClock;
    use jfl_testkit::fakes::project_model::{Asked, FakeModels};
    use jfl_testkit::fakes::repo_probe::FakeRepoProbe;

    const JAR: &str = "/cache/lib.jar";
    const FILES: [(&str, &str); 4] = [
        ("app/src/main/java/A.java", "class A {}"),
        ("build.gradle", "x"),
        ("inc/settings.gradle", "i"),
        ("settings.gradle", "s"),
    ];

    fn uri(path: &str) -> FileUri {
        FileUri::from_path(path).unwrap()
    }

    fn path(text: &str) -> RelPath {
        RelPath::new(text).unwrap()
    }

    fn digest(text: &str) -> Sha256 {
        let mut digest = [0; 32];
        for (to, from) in digest.iter_mut().zip(text.bytes()) {
            *to = from;
        }
        Sha256(digest)
    }

    /// The source, which may have a model written while a run of the reader is under way.
    #[derive(Clone, Default)]
    struct Source {
        models: FakeModels,
        meanwhile: Arc<Mutex<Option<(FileUri, ProjectModel, RunInputs)>>>,
    }

    impl ProjectModelSource for Source {
        async fn read(&self, root: &FileUri) -> Result<Option<ModelRun>, ModelRefused> {
            self.models.read(root).await
        }

        async fn stamp(&self, root: &FileUri) -> Result<Option<FileStat>, ModelRefused> {
            self.models.stamp(root).await
        }

        async fn stamp_of_all(&self) -> Result<Option<FileStat>, ModelRefused> {
            self.models.stamp_of_all().await
        }

        async fn stats(
            &self,
            root: &FileUri,
            paths: Arc<[RelPath]>,
        ) -> Result<Box<[Option<FileStat>]>, ModelRefused> {
            let meanwhile = self.meanwhile.lock().unwrap().take();
            if let Some((root, model, inputs)) = meanwhile {
                self.models.put(root, Ok((model, inputs)));
            }
            self.models.stats(root, paths).await
        }

        async fn nearest(
            &self,
            root: &FileUri,
            dirs: Arc<[Box<str>]>,
        ) -> Result<Box<[Option<NearDir>]>, ModelRefused> {
            self.models.nearest(root, dirs).await
        }

        async fn contents(
            &self,
            root: &FileUri,
            paths: Arc<[RelPath]>,
            text: bool,
        ) -> Result<Box<[Found]>, ModelRefused> {
            self.models.contents(root, paths, text).await
        }

        async fn settings(&self, model: Arc<ProjectModel>) -> Result<Box<[FileUri]>, ModelRefused> {
            self.models.settings(model).await
        }

        async fn outside(&self, model: Arc<ProjectModel>) -> Result<OutsideChanges, ModelRefused> {
            self.models.outside(model).await
        }
    }

    type Reader = ModelReader<Source, FakeWallClock, InlinePool, FakeRepoProbe>;

    /// A repository at `/r` with linked worktrees `/r/w1` and `/r/w2`, which all hold [`FILES`].
    struct World {
        source: Source,
        probe: FakeRepoProbe,
        reader: Reader,
        open: BTreeSet<FileUri>,
    }

    fn looker(source: &Source, late_events: bool) -> Looker<Source, FakeWallClock, InlinePool> {
        Looker {
            source: source.clone(),
            clock: FakeWallClock::at(1000),
            pool: InlinePool,
            granularity: Duration::from_millis(10),
            late_events,
        }
    }

    const ROOTS: [&str; 3] = ["/r", "/r/w1", "/r/w2"];

    impl World {
        fn new() -> Self {
            let (source, probe) = (Source::default(), FakeRepoProbe::new());
            let files = FILES.map(|(file, text)| (file, text.as_bytes()));
            probe.init(&uri("/r"), &files).unwrap();
            for worktree in ["w1", "w2"] {
                let at = uri(&format!("/r/{worktree}"));
                probe.add_worktree(&uri("/r"), &at, worktree).unwrap();
            }
            let world = Self {
                reader: ModelReader::new(looker(&source, false), probe.clone()),
                source,
                probe,
                open: ROOTS.into_iter().map(uri).collect(),
            };
            for root in ROOTS {
                for (file, text) in FILES {
                    world.write(root, file, text);
                }
            }
            world.source.models.set_jar(uri(JAR), Some(jar(1)));
            world
        }

        fn write(&self, root: &str, file: &str, text: &str) {
            let at = uri(&format!("{root}/{file}"));
            self.probe.write(&at, text.as_bytes()).unwrap();
            let holds = (Content::Digest(digest(text)), text.into());
            self.source.models.set_file(at, Some(holds));
        }

        fn remove(&self, root: &str, file: &str) {
            let at = uri(&format!("{root}/{file}"));
            self.probe.remove(&at).unwrap();
            self.source.models.set_file(at, None);
        }

        /// The script was run at `root` when it held [`FILES`].
        fn made(&self, root: &str, at_ms: u64) {
            let (model, inputs) = model(root, at_ms);
            self.source.models.put(uri(root), Ok((model, inputs)));
        }

        /// A run of the reader for `due`, and what it asked of the source.
        fn run(&mut self, due: &[&str]) -> (Models, Asked) {
            self.run_as(due, false)
        }

        fn run_as(&mut self, due: &[&str], whole: bool) -> (Models, Asked) {
            let _before = self.source.models.asked();
            let due: Vec<FileUri> = due.iter().copied().map(uri).collect();
            let models = block_on(self.reader.run(&self.open, &due, whole)).unwrap();
            (models, self.source.models.asked())
        }
    }

    fn jar(secs: i64) -> JarStat {
        JarStat {
            size: 1,
            mtime: MTime { secs, nanos: 0 },
            sha256: None,
        }
    }

    /// One task, on one JAR; the build includes `inc`.
    fn model(root: &str, made_ms: u64) -> (ProjectModel, RunInputs) {
        let model = ProjectModel {
            root: uri(root),
            gradle: "9.9.1".into(),
            made_ms,
            home: uri("/home/.gradle"),
            builds: Box::new([Place::Inside(path("inc"))]),
            projects: Box::default(),
            no_claim: Box::default(),
            unlisted: Box::default(),
            user: Box::default(),
            entries: Box::new([PathEntry {
                place: Place::Outside(uri(JAR)),
                origin: Origin::Library("made:lib:1".into()),
                made_by: None,
                jar: Some(jar(1)),
                absent: false,
                runs: None,
            }]),
            compiles: Box::new([CompileTask {
                task: ":app:compileJava".into(),
                set: Some("main".into()),
                class_path: Box::new([EntryId(0)]),
                processors: Box::default(),
                roots: Box::new([Place::Inside(path("app/src/main/java"))]),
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
            }]),
        };
        let counted = FILES.iter().filter(|(file, _)| !file.ends_with(".java"));
        let inputs = counted.map(|(file, text)| Input {
            path: path(file),
            content: Content::Digest(digest(text)),
        });
        let inputs = RunInputs {
            inputs: inputs.collect(),
            changed: Box::default(),
        };
        (model, inputs)
    }

    /// The state of the only build of the view at `root`.
    fn only<'a>(models: &'a Models, root: &str) -> &'a BuildModelState {
        let [build] = &*models[&uri(root)].builds else {
            panic!("not one build: {:?}", models[&uri(root)]);
        };
        assert_eq!(&*build.dir, "");
        &build.model
    }

    /// Where the model of the view at `root` was made, when, and how it stands.
    fn told(models: &Models, root: &str) -> (String, u64, Standing) {
        match only(models, root) {
            BuildModelState::Read {
                tasks, standing, ..
            } => {
                let model = tasks.model();
                (
                    model.root.path().to_owned(),
                    model.made_ms,
                    standing.clone(),
                )
            }
            other => panic!("{other:?}"),
        }
    }

    fn table<'a>(models: &'a Models, root: &str) -> &'a Arc<CompileTasks> {
        match only(models, root) {
            BuildModelState::Read { tasks, .. } => tasks,
            other => panic!("{other:?}"),
        }
    }

    fn because(reason: Stale) -> Standing {
        Standing::NotCurrent {
            reasons: Box::new([reason]),
            more: 0,
        }
    }

    /// What no event of a view's watch tells of is asked of the disk; what one tells of is not.
    #[test]
    fn should_ask_the_disk_for_what_the_watch_does_not_cover_when_an_answer_rests_on_a_look() {
        // given: each change alone, after a look at a build with a script that has two names and one in a build's output
        type Change = fn(&World);
        let changes: [(&str, Change, bool); 9] = [
            ("nothing", |_| (), true),
            (
                "a covered file",
                |world| world.write("/r", "build.gradle", "y"),
                true,
            ),
            (
                "a JAR outside",
                |world| world.source.models.set_jar(uri(JAR), Some(jar(9))),
                true,
            ),
            (
                "one of two names",
                |world| world.write("/r", "two.gradle", "y"),
                false,
            ),
            (
                "in the output",
                |world| world.write("/r", "app/build/gen.gradle", "y"),
                false,
            ),
            (
                "gone from the output",
                |world| world.remove("/r", "app/build/gen.gradle"),
                false,
            ),
            (
                "the user's settings",
                |world| {
                    let settings = uri("/home/.gradle/init.gradle");
                    world
                        .source
                        .models
                        .set_settings(settings, Some(digest("i")));
                },
                false,
            ),
            ("another model", |world| world.made("/r", 2), false),
            (
                "below an agent's directory that is no worktree",
                |world| world.write("/r", ".claude/worktrees/gen.gradle", "y"),
                false,
            ),
        ];

        for (what, change, expected) in changes {
            let mut world = World::new();
            world.write("/r", "two.gradle", "x");
            world.source.models.set_links(&uri("/r/two.gradle"), 2);
            world.write("/r", "app/build/gen.gradle", "x");
            world.write("/r", ".claude/worktrees/gen.gradle", "x");
            world.made("/r", 1);
            let (models, _) = world.run(&["/r"]);
            let BuildModelState::Read { unwatched, .. } = only(&models, "/r") else {
                panic!("no model");
            };

            // when
            change(&world);
            let same = block_on(unwatched.is_as_it_was(&world.source));

            // then
            assert_eq!(same, expected, "{what}");
        }
    }

    /// As on macOS, where what comes later is not known.
    #[test]
    fn should_ask_the_disk_for_every_file_when_an_event_may_come_after_a_later_one() {
        for (late_events, expected) in [(false, true), (true, false)] {
            // given
            let mut world = World::new();
            world.reader =
                ModelReader::new(looker(&world.source, late_events), world.probe.clone());
            world.made("/r", 1);
            let (models, _) = world.run(&["/r"]);
            let BuildModelState::Read { unwatched, .. } = only(&models, "/r") else {
                panic!("no model");
            };
            let before = block_on(unwatched.is_as_it_was(&world.source));

            // when: a file that the watch covers is written
            world.write("/r", "build.gradle", "y");
            let after = block_on(unwatched.is_as_it_was(&world.source));

            // then
            assert_eq!((before, after), (true, expected), "{late_events}");
        }
    }

    /// The files are as they were, but Git lists one of them no more: from then on no event tells of it.
    #[test]
    fn should_ask_the_disk_for_a_jar_when_git_lists_it_no_more() {
        // given: a JAR on a class path, listed at the first look and not at the second
        let model = with_a_jar_inside();
        let source = FakeModels::default();
        let at = uri("/r/sub/x.jar");
        source.set_file(at.clone(), Some((Content::Digest(digest("1")), "1".into())));
        source.put(
            uri("/r"),
            Ok((
                model.clone(),
                RunInputs {
                    inputs: Box::default(),
                    changed: Box::default(),
                },
            )),
        );
        let stamp = block_on(source.stamp(&uri("/r"))).unwrap().unwrap();
        let looker = Looker {
            source: source.clone(),
            clock: FakeWallClock::at(1000),
            pool: InlinePool,
            granularity: Duration::from_millis(10),
            late_events: false,
        };
        let look = |listed: &[&str], last: Option<&Arc<Seen>>| {
            let listed = Arc::new(Listed::new(listed.iter().copied().map(path), 0));
            block_on(looker.look(&uri("/r"), &listed, Parts::of([&model]), last)).unwrap()
        };
        let first = look(&["sub/x.jar"], None);
        let second = look(&[], Some(&first));

        // when
        source.set_file(at, Some((Content::Digest(digest("2")), "2".into())));
        let same = [first, second].map(|seen| {
            let unwatched = Unwatched::new(uri("/r"), seen, Arc::new(model.clone()), stamp);
            block_on(unwatched.is_as_it_was(&source))
        });

        // then
        assert_eq!(same, [true, false]);
    }

    fn with_a_jar_inside() -> ProjectModel {
        let (mut model, _) = model("/r", 1);
        model.builds = Box::default();
        model.entries = Box::new([PathEntry {
            place: Place::Inside(path("sub/x.jar")),
            origin: Origin::Unknown,
            made_by: None,
            jar: Some(JarStat {
                sha256: Some(digest("1")),
                ..jar(1)
            }),
            absent: false,
            runs: None,
        }]);
        model
    }

    #[test]
    fn should_not_rest_on_a_file_the_watch_does_not_cover_when_it_was_written_just_before_the_look()
    {
        // given: a file with two names, written at the very time of the look
        let mut world = World::new();
        world.write("/r", "two.gradle", "x");
        world.source.models.set_links(&uri("/r/two.gradle"), 2);
        world.source.models.set_mtime(&uri("/r/two.gradle"), 1000);
        world.made("/r", 1);
        let (models, _) = world.run(&["/r"]);
        let BuildModelState::Read { unwatched, .. } = only(&models, "/r") else {
            panic!("no model");
        };

        // when
        let same = block_on(unwatched.is_as_it_was(&world.source));

        // then
        assert!(!same);
    }

    #[test]
    fn should_name_each_build_without_a_model_when_none_was_made() {
        // given
        let mut world = World::new();

        // when
        let (models, asked) = world.run(&["/r"]);

        // then
        let builds: Vec<(&str, bool)> = models[&uri("/r")]
            .builds
            .iter()
            .map(|build| {
                let missing = matches!(build.model, BuildModelState::Missing);
                (&*build.dir, missing)
            })
            .collect();
        assert_eq!(builds, [("", true), ("inc", true)]);
        assert_eq!(asked, Asked::default());
        assert_eq!(models.len(), 1);
    }

    #[test]
    fn should_list_the_files_again_when_a_model_was_made_or_all_is_asked_for() {
        // given: a build that came after the first look, of a repository without a model
        let mut world = World::new();
        let _ = world.run(&["/r"]);
        world.write("/r", "new/settings.gradle", "n");
        let builds = |models: &Models| models[&uri("/r")].builds.len();

        // when
        let (after_a_request, _) = world.run(&["/r"]);
        let (whole, _) = world.run_as(&["/r"], true);
        world.write("/r", "newer/settings.gradle", "n");
        world.made("/r/inc", 1);
        let (with_a_model, _) = world.run(&["/r"]);

        // then
        assert_eq!(
            [&after_a_request, &whole, &with_a_model].map(builds),
            [2, 3, 4]
        );
    }

    #[test]
    fn should_keep_one_model_for_all_worktrees_when_it_is_current_in_each() {
        // given
        let mut world = World::new();
        world.made("/r", 1);

        // when
        let (models, first) = world.run(&ROOTS);
        let (_, again) = world.run(&ROOTS);

        // then
        for root in ROOTS {
            assert_eq!(told(&models, root), ("/r".into(), 1, Standing::Current));
            assert!(Arc::ptr_eq(table(&models, "/r"), table(&models, root)));
        }
        assert_eq!((first.models, again), (1, Asked::default()));
    }

    #[test]
    fn should_read_what_changed_and_the_model_once_when_one_worktree_changed() {
        // given
        let mut world = World::new();
        world.made("/r", 1);
        world.run(&ROOTS);
        world.write("/r/w1", "build.gradle", "y");
        world.write("/r/w2", "settings.gradle", "t");

        // when
        let (models, asked) = world.run(&ROOTS);
        let (_, again) = world.run(&ROOTS);

        // then: of a script that changed, the build's other code is read too, for its names
        let changed = |file| because(Stale::Changed(path(file)));
        assert_eq!(told(&models, "/r").2, Standing::Current);
        assert_eq!(told(&models, "/r/w1").2, changed("build.gradle"));
        assert_eq!(told(&models, "/r/w2").2, changed("settings.gradle"));
        let expected = Asked {
            models: 1,
            files: 6,
        };
        assert_eq!(asked, expected);
        assert_eq!(again, Asked::default());
    }

    #[test]
    fn should_be_current_again_when_a_file_that_was_added_is_gone() {
        // given: settings alone, and code that names a file which counts by that alone
        for added in [
            vec![("extra.properties", "a=1")],
            vec![("extra.gradle", "from 'note.txt'"), ("note.txt", "n")],
        ] {
            let mut world = World::new();
            world.made("/r", 1);
            for (file, text) in &added {
                world.write("/r", file, text);
            }
            let (with, _) = world.run(&["/r"]);
            world.remove("/r", added[0].0);

            // when
            let (without, _) = world.run(&["/r"]);

            // then
            let mut reasons: Vec<Stale> = added
                .iter()
                .map(|(file, _)| Stale::Added(path(file)))
                .collect();
            reasons.sort();
            let reasons = reasons.into_boxed_slice();
            assert_eq!(
                told(&with, "/r").2,
                Standing::NotCurrent { reasons, more: 0 }
            );
            assert_eq!(told(&without, "/r").2, Standing::Current);
        }
    }

    #[test]
    fn should_take_no_model_of_another_repository_when_its_files_are_the_same() {
        // given
        let mut world = World::new();
        let files = FILES.map(|(file, text)| (file, text.as_bytes()));
        world.probe.init(&uri("/other"), &files).unwrap();
        for (file, text) in FILES {
            world.write("/other", file, text);
        }
        world.open.insert(uri("/other"));
        world.made("/other", 1);

        // when
        let (models, _) = world.run(&["/r", "/other"]);

        // then
        assert_eq!(told(&models, "/other").2, Standing::Current);
        let builds = &models[&uri("/r")].builds;
        assert!(
            builds
                .iter()
                .all(|build| matches!(build.model, BuildModelState::Missing))
        );
    }

    #[test]
    fn should_compare_with_the_newest_few_when_many_worktrees_have_a_model() {
        // given: only the oldest of five would be current
        let mut world = World::new();
        for worktree in ["w3", "w4", "w5"] {
            let at = uri(&format!("/r/{worktree}"));
            world.probe.add_worktree(&uri("/r"), &at, worktree).unwrap();
            world.open.insert(at);
        }
        world.made("/r/w1", 1);
        for n in 2..=5_u64 {
            let at = format!("/r/w{n}");
            let (model, mut inputs) = model(&at, n);
            inputs.inputs[0].content = Content::Digest(digest("y"));
            world.source.models.put(uri(&at), Ok((model, inputs)));
        }

        // when
        let (models, _) = world.run(&["/r"]);

        // then
        assert_eq!(MAX_CANDIDATES, 4);
        let changed = because(Stale::Changed(path("build.gradle")));
        assert_eq!(told(&models, "/r"), ("/r/w5".into(), 5, changed));
    }

    #[test]
    fn should_take_its_own_model_and_then_the_newest_when_several_were_made() {
        // given
        let mut world = World::new();
        world.made("/r", 5);
        world.made("/r/w1", 1);
        world.made("/r/w2", 7);

        // when
        let (all_current, _) = world.run(&ROOTS);
        world.write("/r/w1", "build.gradle", "y");
        let (changed, _) = world.run(&ROOTS);
        let (mut of_w2, inputs) = model("/r/w2", 8);
        of_w2.gradle = "8.14.3".into();
        let mut inputs = inputs;
        inputs.inputs[0].content = Content::Digest(digest("y"));
        world.source.models.put(uri("/r/w2"), Ok((of_w2, inputs)));
        let (made_again, _) = world.run(&ROOTS);

        // then
        assert_eq!(
            told(&all_current, "/r/w1"),
            ("/r/w1".into(), 1, Standing::Current)
        );
        let own = because(Stale::Changed(path("build.gradle")));
        assert_eq!(told(&changed, "/r/w1"), ("/r/w1".into(), 1, own));
        assert_eq!(
            told(&made_again, "/r/w1"),
            ("/r/w2".into(), 8, Standing::Current)
        );
        assert_eq!(
            told(&made_again, "/r/w2"),
            ("/r".into(), 5, Standing::Current)
        );
    }

    #[test]
    fn should_tell_of_a_refused_model_and_not_read_it_again_when_its_file_is_the_same() {
        // given
        let mut world = World::new();
        let why = ModelRefused::Malformed { line: 1, column: 9 };
        world.source.models.put(uri("/r"), Err(why.clone()));

        // when
        let (models, first) = world.run(&["/r"]);
        let (_, again) = world.run(&["/r"]);

        // then
        let build = &models[&uri("/r")].builds[0];
        let BuildModelState::Refused { of, why: told } = &build.model else {
            panic!("{build:?}");
        };
        assert_eq!((of, told), (&uri("/r"), &why));
        assert_eq!((first.models, again.models), (1, 0));
    }

    #[test]
    fn should_claim_nothing_for_a_task_when_a_jar_of_its_changed_since() {
        // given
        let mut world = World::new();
        world.made("/r", 1);
        let (before, _) = world.run(&["/r"]);
        world.source.models.set_jar(uri(JAR), Some(jar(2)));

        // when
        let (after, asked) = world.run(&["/r"]);

        // then
        let file = path("app/src/main/java/A.java");
        assert!(matches!(table(&before, "/r").task(&file), TaskOf::One(_)));
        assert!(matches!(
            table(&after, "/r").task(&file),
            TaskOf::NoClaim(_)
        ));
        let BuildModelState::Read { changed_jars, .. } = only(&after, "/r") else {
            panic!("no model");
        };
        assert_eq!((*changed_jars, asked), (1, Asked::default()));
    }

    #[test]
    fn should_not_be_current_when_the_user_s_own_settings_changed() {
        // given
        let mut world = World::new();
        world.made("/r", 1);
        world.run(&["/r"]);
        let settings = uri("/home/.gradle/gradle.properties");
        world
            .source
            .models
            .set_settings(settings.clone(), Some(digest("a=1")));

        // when
        let (models, _) = world.run(&["/r"]);

        // then
        assert_eq!(told(&models, "/r").2, because(Stale::Settings(settings)));
    }

    #[test]
    fn should_compare_with_the_newer_model_when_the_script_ends_meanwhile() {
        // given: a model of another build file is read, and replaced before what it rests on is
        let mut world = World::new();
        world.made("/r", 1);
        world.run(&["/r"]);
        world.write("/r", "build.gradle", "y");
        let (model, mut inputs) = model("/r", 2);
        inputs.inputs[0].content = Content::Digest(digest("y"));
        *world.source.meanwhile.lock().unwrap() = Some((uri("/r"), model, inputs));

        // when
        let (models, _) = world.run(&["/r"]);

        // then
        assert_eq!(told(&models, "/r"), ("/r".into(), 2, Standing::Current));
    }

    #[test]
    fn should_let_go_of_everything_when_no_view_is_open() {
        // given
        let mut world = World::new();
        world.made("/r", 1);
        let (models, _) = world.run(&ROOTS);
        let table = Arc::downgrade(table(&models, "/r"));
        drop(models);
        let held = (world.reader.held_bytes() > 0, table.strong_count() > 0);
        world.open.clear();

        // when
        let (models, _) = world.run(&[]);

        // then
        assert_eq!(held, (true, true));
        assert!(models.is_empty());
        assert_eq!((world.reader.held_bytes(), table.strong_count()), (0, 0));
    }
}
