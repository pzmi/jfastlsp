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
    use jfl_application::project_model::layout::{Borne, SourceSets};
    use jfl_application::project_model::reader::{
        BuildModelState, MAX_CANDIDATES, ModelReader, Models,
    };
    use jfl_application::project_model::sources::{MAX_BYTES, MAX_UNLISTED};
    use jfl_application::project_model::tasks::{CompileTasks, TaskOf};
    use jfl_application::source_tree::FileStat;
    use jfl_application::{
        CompileTask, Content, EntryId, Found, Input, JarStat, JavaBelow, Jdk, MTime, ModelRefused,
        ModelRun, NearDir, Origin, OutsideChanges, PathEntry, Place, ProjectModel,
        ProjectModelSource, RunInputs, Sha256,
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

        async fn are_free(
            &self,
            root: &FileUri,
            paths: Arc<[RelPath]>,
        ) -> Result<bool, ModelRefused> {
            self.models.are_free(root, paths).await
        }

        async fn nearest(
            &self,
            root: &FileUri,
            dirs: Arc<[Box<str>]>,
        ) -> Result<Box<[Option<NearDir>]>, ModelRefused> {
            self.models.nearest(root, dirs).await
        }

        async fn java_below(
            &self,
            root: &FileUri,
            dir: Box<str>,
        ) -> Result<Option<JavaBelow>, ModelRefused> {
            self.models.java_below(root, dir).await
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

    const T: &str = "app/src/main/java/p/T.java";
    const TEST: &str = "app/src/test/java/p/U.java";

    /// A build whose tests are compiled from two directories, one for generated sources beside them, against main's output.
    fn tested() -> World {
        tested_with(|_| {})
    }

    /// The same, of whose model something else is so.
    fn tested_with(more: impl FnOnce(&mut ProjectModel)) -> World {
        let world = World::new();
        for (file, text) in [
            (T, "package p; class T {}"),
            (TEST, "package p; class U { T t; }"),
        ] {
            world.write("/r", file, text);
        }
        let (mut model, inputs) = model("/r", 1);
        let output = Place::Inside(path("app/build/classes"));
        model.entries = Box::new([PathEntry {
            place: output.clone(),
            origin: Origin::Module {
                project: ":app".into(),
                set: Some("main".into()),
            },
            made_by: Some(":app:compileJava".into()),
            jar: None,
            absent: true,
            runs: None,
        }]);
        let mut main = model.compiles[0].clone();
        main.class_path = Box::default();
        main.output = Some(output);
        let mut test = main.clone();
        (test.task, test.set) = (":app:compileTestJava".into(), Some("test".into()));
        test.class_path = Box::new([EntryId(0)]);
        test.output = Some(Place::Inside(path("app/build/test-classes")));
        test.roots = ["app/src/test/java", "app/src/extra"]
            .map(|dir| Place::Inside(path(dir)))
            .into();
        test.generated = Some(Place::Inside(path("app/build/generated")));
        test.jdk = Some(Jdk {
            home: uri("/jdk"),
            version: "21".into(),
            vendor: "made".into(),
        });
        model.compiles = Box::new([main, test]);
        more(&mut model);
        world.source.models.put(uri("/r"), Ok((model, inputs)));
        world
    }

    /// The source sets that a look finds in `world`, and whether they say yes to the class that its test names.
    fn asked(world: &mut World) -> (SourceSets, bool) {
        let (models, _) = world.run(&["/r"]);
        let sets = SourceSets::of(&models[&uri("/r")]).unwrap();
        let yes = says_yes(&sets, |_| true);
        (sets, yes)
    }

    /// Whether `sets` say yes where the view of the answer `has` these files whole.
    fn says_yes(sets: &SourceSets, has: impl Fn(&RelPath) -> bool) -> bool {
        let borne = sets.compiled_against(&path(TEST), &path(T), "p/T", |_| true, has, |_| None);
        matches!(borne, Borne::Yes(_))
    }

    /// A file that Git does not list says what `holds` says.
    fn hidden(world: &World, file: &str, holds: Option<(Content, &str)>) {
        let holds = holds.map(|(content, text)| (content, text.into()));
        world
            .source
            .models
            .set_file(uri(&format!("/r/{file}")), holds);
    }

    #[test]
    fn should_say_nothing_of_a_test_s_class_when_a_source_that_git_does_not_list_may_declare_it() {
        // given: a file of the test's source directories that Git does not list
        let text = |text: &'static str| (Content::Digest(digest("x")), text);
        let two = "package p; class Other {} class T {}";
        let cases = [
            ("a second class", "app/src/test/java/p/Gen.java", text(two)),
            (
                "another directory than its package's",
                "app/src/test/java/gen/T.java",
                text("package p; class T {}"),
            ),
            (
                "a second source directory",
                "app/src/extra/XGen.java",
                text(two),
            ),
            (
                "a generated file",
                "app/build/generated/p/Other.java",
                text(two),
            ),
            (
                "an escape",
                "app/src/extra/X.java",
                text("class \\u0054 {}"),
            ),
            (
                "an error",
                "app/src/extra/X.java",
                text("class X { void f( { }}} class T {"),
            ),
            (
                "no UTF-8",
                "app/src/extra/X.java",
                text("class \u{fffd} {}"),
            ),
            (
                "a character in the keyword that javac leaves out",
                "app/src/extra/X.java",
                text("package p; cl\u{ad}ass T {}"),
            ),
            (
                "a character behind the name that javac leaves out",
                "app/src/extra/X.java",
                text("package p; class T\u{200d} {}"),
            ),
            (
                "a name that is the ending alone",
                "app/src/extra/.java",
                text("package p; class T {}"),
            ),
            (
                "one that cannot be read",
                "app/src/extra/X.java",
                (Content::Size(9), ""),
            ),
            ("another language", "app/src/extra/X.kt", text("class X")),
            (
                "a link",
                "app/src/extra/X.java",
                (Content::Link("../X.java".into()), ""),
            ),
            (
                "a repository of its own",
                "app/src/extra/sub/.git/HEAD",
                text(""),
            ),
        ];

        for (what, file, holds) in cases {
            // when: it comes after a look; and is there at the next; and is gone
            let mut world = tested();
            let (sets, before) = asked(&mut world);
            let held = block_on(sets.are_as_they_were(&world.source));
            hidden(&world, file, Some(holds));
            let after = block_on(sets.are_as_they_were(&world.source));
            let (_, with_it) = asked(&mut world);
            hidden(&world, file, None);
            let (sets, gone) = asked(&mut world);
            let held_again = block_on(sets.are_as_they_were(&world.source));

            // then
            assert_eq!(
                (before, held, after),
                (true, true, false),
                "{what}, after the look"
            );
            assert_eq!((with_it, gone, held_again), (false, true, true), "{what}");
        }

        // And one of another language that Git lists.
        let mut world = tested();
        world.write("/r", "app/src/test/java/p/K.kt", "class K");
        assert!(!asked(&mut world).1);
    }

    #[test]
    fn should_say_nothing_of_a_test_s_class_when_the_view_of_the_answer_lacks_a_source_that_git_listed()
     {
        // given: another source of the test's, which Git lists when its directories are walked
        let mut world = tested();
        let other = "app/src/extra/p/Gen.java";
        world.write("/r", other, "package p; class Gen {}");
        let (sets, _) = asked(&mut world);

        // when: views of later answers have all, lack one of these two, or lack main's, which is in no directory of the test's
        let [all, without, without_the_test, without_main] = ["", other, TEST, T]
            .map(|lacks| says_yes(&sets.for_an_answer(), |file| file.as_str() != lacks));

        // then
        assert_eq!(
            (all, without, without_the_test, without_main),
            (true, false, false, true)
        );
    }

    #[test]
    fn should_know_a_test_s_class_when_the_sources_that_git_does_not_list_have_other_names() {
        // given: as many files as are read, which only use the name
        let mut world = tested();
        let of = |n: usize| format!("app/build/generated/p/N{n}.java");
        // Written a while ago, however many there are.
        let write = |world: &World, file: &str| {
            let text = "package p; class N { T t; }";
            hidden(world, file, Some((Content::Digest(digest("n")), text)));
            let at = uri(&format!("/r/{file}"));
            world.source.models.set_mtime(&at, 900);
        };
        for n in 0..MAX_UNLISTED {
            write(&world, &of(n));
        }

        // when
        let (sets, known) = asked(&mut world);
        let held = block_on(sets.are_as_they_were(&world.source));
        let (_, read) = world.run(&["/r"]);
        // One is written again; one is of more bytes than are read; one was just written; and there is one more.
        let change = |world: &mut World, change: &dyn Fn(&World)| {
            change(world);
            asked(world).1
        };
        let at = uri(&format!("/r/{}", of(0)));
        let sized = |world: &World, size| {
            world.source.models.set_size(&at, size);
            world.source.models.set_mtime(&at, 900);
        };
        sized(&world, 8);
        let held_with_another = block_on(sets.are_as_they_were(&world.source));
        let rewritten = change(&mut world, &|world| sized(world, 7));
        let too_large = change(&mut world, &|world| sized(world, MAX_BYTES + 1));
        let settled = change(&mut world, &|world| sized(world, 7));
        let just_written = change(&mut world, &|world| {
            world.source.models.set_mtime(&at, 1000)
        });
        let settled_again = change(&mut world, &|world| world.source.models.set_mtime(&at, 900));
        let generated = uri("/r/app/build/generated/p");
        let [just_changed, settled_dir] = [1000, 900].map(|secs| {
            change(&mut world, &|world| {
                world.source.models.set_dir_mtime(&generated, secs);
            })
        });
        let one_more = change(&mut world, &|world| {
            write(world, "app/build/generated/p/More.java");
        });

        // then: what did not change is not read again
        assert_eq!((known, held, read.files), (true, true, 0));
        assert_eq!((rewritten, settled, settled_again), (true, true, true));
        assert_eq!((too_large, just_written, one_more), (false, false, false));
        assert_eq!((just_changed, settled_dir), (false, true));
        assert!(!held_with_another);
    }

    #[test]
    fn should_hold_when_what_comes_is_not_at_the_place_of_a_source_directory_that_is_not_there() {
        // given: generated sources that no build wrote yet, in a module that something is just being written into, as `jfl`'s own
        // cookie is into the worktree's root before each answer
        let text = || Some((Content::Digest(digest("g")), "class Kept {}"));
        let link = || Some((Content::Link("other".into()), ""));
        for (what, comes, holds, want) in [
            ("a file beside it", "app/notes.txt", text(), true),
            (
                "one in its parent, which was not there",
                "app/build/log.txt",
                text(),
                true,
            ),
            (
                "the directory",
                "app/build/generated/p/Kept.java",
                text(),
                false,
            ),
            ("a file in its place", "app/build/generated", text(), false),
            ("a file in its parent's place", "app/build", text(), false),
            ("a link in its place", "app/build/generated", link(), false),
            ("a link in its parent's place", "app/build", link(), false),
        ] {
            let mut world = tested();
            world.source.models.set_dir_mtime(&uri("/r/app"), 1000);
            let (sets, known) = asked(&mut world);
            let held = |world: &World| block_on(sets.are_as_they_were(&world.source));
            let before = held(&world);

            // when
            hidden(&world, comes, holds);
            let with_it = held(&world);
            hidden(&world, comes, None);
            let without = held(&world);

            // then
            assert_eq!(
                (known, before, with_it, without),
                (true, true, want, true),
                "{what}"
            );
        }
    }

    #[test]
    fn should_not_hold_when_a_source_comes_beside_one_that_git_does_not_list_and_that_is_as_it_was()
    {
        // given: a generated file that declares nothing of the name, written a while ago
        let mut world = tested();
        let text = |text| Some((Content::Digest(digest("g")), text));
        let kept = "app/build/generated/p/Kept.java";
        hidden(&world, kept, text("package p; class Kept {}"));
        let at = uri(&format!("/r/{kept}"));
        world.source.models.set_mtime(&at, 900);
        let (sets, known) = asked(&mut world);
        let held = block_on(sets.are_as_they_were(&world.source));

        // when: another comes into its directory, with the name
        let beside = "app/build/generated/p/Gen.java";
        hidden(&world, beside, text("package p; class T {}"));
        let after = block_on(sets.are_as_they_were(&world.source));

        // then
        assert_eq!((known, held, after), (true, true, false));
    }

    #[test]
    fn should_not_hold_when_a_source_outside_the_build_has_the_same_path_there_as_main_s_file() {
        // given: main's file right below the build's root, and another task's source directory outside
        let mut world = tested_with(|model| {
            let mut compiles = core::mem::take(&mut model.compiles).into_vec();
            compiles[0].roots = Box::default();
            compiles[0].stray = Box::new([Place::Inside(path("p/T.java"))]);
            let mut other = compiles[0].clone();
            (other.task, other.stray) = (":other:compileJava".into(), Box::default());
            other.roots = Box::new([Place::Outside(uri("/other"))]);
            compiles.push(other);
            model.compiles = compiles.into();
        });
        world.write("/r", "p/T.java", "package p; class T {}");
        let (models, _) = world.run(&["/r"]);
        let sets = SourceSets::of(&models[&uri("/r")]).unwrap();
        let main = path("p/T.java");
        let borne = sets.compiled_against(&path(TEST), &main, "p/T", |_| true, |_| true, |_| None);
        let held = block_on(sets.are_as_they_were(&world.source));

        // when: a file of the same path comes there
        let there = (Content::Digest(digest("o")), "package p; class T {}".into());
        let other = uri("/other/p/T.java");
        world.source.models.set_file(other, Some(there));
        let after = block_on(sets.are_as_they_were(&world.source));

        // then: main's own file is no other class, and that one is
        assert_eq!((borne, held, after), (Borne::Yes(21), true, false));
    }

    #[test]
    fn should_not_hold_when_a_directory_of_the_class_path_is_a_file_or_a_link_by_now() {
        // given: another module's output behind main's, which was not there when the build was run
        for place in [
            Place::Inside(path("k/out")),
            Place::Outside(uri("/elsewhere/out")),
        ] {
            let mut world = tested_with(|model| {
                let mut entries = core::mem::take(&mut model.entries).into_vec();
                let origin = Origin::Module {
                    project: ":k".into(),
                    set: Some("main".into()),
                };
                entries.push(PathEntry {
                    place: place.clone(),
                    origin,
                    made_by: None,
                    ..entries[0].clone()
                });
                model.entries = entries.into();
                model.compiles[1].class_path = Box::new([EntryId(0), EntryId(1)]);
            });
            let at = match &place {
                Place::Outside(at) => at.clone(),
                _ => uri("/r/k/out"),
            };
            let put = |world: &World, below: &str, content: Option<Content>| {
                let file = uri(&format!("{}{below}", at.path()));
                let holds = content.map(|content| (content, "".into()));
                world.source.models.set_file(file, holds);
            };
            let (sets, known) = asked(&mut world);
            let held = |world: &World| block_on(sets.are_as_they_were(&world.source));
            let bytes = || Some(Content::Digest(digest("o")));

            // when: another class comes there, then this one, and then a JAR or a link is there itself
            let not_there = held(&world);
            put(&world, "/p/Other.class", bytes());
            let without = held(&world);
            put(&world, "/p/T.class", bytes());
            let with = held(&world);
            put(&world, "/p/T.class", None);
            put(&world, "/p/Other.class", None);
            put(&world, "", bytes());
            let a_file = held(&world);
            put(&world, "", Some(Content::Link("other".into())));
            let a_link = held(&world);

            // then
            assert_eq!((known, not_there, without), (true, true, true), "{place:?}");
            assert_eq!((with, a_file, a_link), (false, false, false), "{place:?}");
        }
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
