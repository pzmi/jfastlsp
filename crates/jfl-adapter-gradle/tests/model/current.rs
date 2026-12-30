//! Whether a model is current, over files on a disk: each thing that the rule counts ends it, and
//! what it does not count leaves it.

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::fs;
    use std::path::Path;
    use std::sync::Arc;
    use std::time::Duration;

    use jfl_adapter_gradle::disk::{DiskModels, digest};
    use jfl_adapter_gradle::parse::parse;
    use jfl_application::project_model::current::{
        Listed, Looker, Parts, Seen, Stale, Standing, Unwatched, standing,
    };
    use jfl_application::{
        Content, Input, JarStat, MTime, Origin, PathEntry, Place, ProjectModel, ProjectModelSource,
        RunInputs,
    };
    use jfl_domain::{FileUri, RelPath};
    use jfl_testkit::exec::{InlinePool, block_on};
    use jfl_testkit::fakes::clock::FakeWallClock;

    use crate::support::{Scratch, fixture};

    /// A build with a plugin in `buildSrc` that reads `conf/versions.txt`, and an included build.
    const FILES: [(&str, &str); 14] = [
        ("settings.gradle", "includeBuild 'inc'"),
        ("build.gradle", ""),
        ("gradle.properties", "a=1"),
        ("gradle/libs.versions.toml", "[versions]"),
        ("app/gradle.lockfile", "made:lib:1=compileClasspath"),
        ("gradlew", "#!/bin/sh"),
        (
            "buildSrc/src/main/java/Conv.java",
            "class Conv { String f = \"conf/versions.txt\"; }",
        ),
        ("inc/build.gradle", ""),
        ("inc/src/main/java/Inc.java", "class Inc {}"),
        ("conf/versions.txt", "lib=1"),
        ("conf/other.txt", "1"),
        ("README.md", "# made"),
        ("app/src/main/java/a/A.java", "class A {}"),
        ("app/src/main/resources/a.properties", "a=1"),
    ];

    fn path(text: &str) -> RelPath {
        RelPath::new(text).unwrap()
    }

    fn write(dir: &Path, file: &str, text: &str) {
        let file = dir.join(file);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, text).unwrap();
    }

    /// A checkout of [`FILES`].
    struct Checkout {
        dir: Scratch,
        listed: BTreeSet<RelPath>,
    }

    impl Checkout {
        fn new() -> Self {
            let dir = Scratch::new("current");
            for (file, text) in FILES {
                write(dir.path(), file, text);
            }
            let listed = FILES.iter().map(|(file, _)| path(file)).collect();
            Self { dir, listed }
        }

        fn write(&mut self, file: &str, text: &str) {
            write(self.dir.path(), file, text);
            self.listed.insert(path(file));
        }

        fn standing(&self, (model, inputs): &(ProjectModel, RunInputs)) -> Standing {
            let looker = Looker {
                source: DiskModels::new(self.dir.path(), InlinePool),
                clock: FakeWallClock::at(i64::MAX >> 32),
                pool: InlinePool,
                granularity: Duration::ZERO,
                late_events: false,
            };
            let root = FileUri::from_path(self.dir.path().to_str().unwrap()).unwrap();
            let listed = Arc::new(Listed::new(self.listed.iter().cloned(), 0));
            let seen = block_on(looker.look(&root, &listed, Parts::of([model]), None)).unwrap();
            standing(model, inputs, &listed, &seen)
        }
    }

    /// The model that a run in a checkout of [`FILES`] gives: every file but the main build's own
    /// sources is an input.
    fn model() -> (ProjectModel, RunInputs) {
        let text = fs::read(fixture("golden/edges-9.9.json")).unwrap();
        let (mut model, mut inputs) = parse(&text).unwrap();
        // Of another build.
        (model.projects, model.entries) = (Box::default(), Box::default());
        model.unlisted = Box::default();
        model.builds = ["buildSrc", "inc"]
            .map(|dir| Place::Inside(path(dir)))
            .into();
        inputs.inputs = FILES
            .iter()
            .filter(|(file, _)| *file != "app/src/main/java/a/A.java")
            .map(|(file, text)| Input {
                path: path(file),
                content: Content::Digest(digest(text.as_bytes())),
            })
            .collect();
        (model, inputs)
    }

    fn because(reason: Stale) -> Standing {
        Standing::NotCurrent {
            reasons: Box::new([reason]),
            more: 0,
        }
    }

    /// A JAR on a class path is read though Git lists it not: in a repository of its own, or behind a link.
    #[test]
    fn should_see_a_jar_written_when_it_lies_where_no_watch_of_the_build_is() {
        for at in ["sub/lib/x.jar", "linked/x.jar", "ignored/x.jar"] {
            // given
            let dir = Scratch::new("unheard-jar");
            let root = dir.path().join("r");
            for (file, text) in FILES {
                write(&root, file, text);
            }
            fs::create_dir_all(root.join("sub/.git")).unwrap();
            fs::create_dir(dir.path().join("elsewhere")).unwrap();
            std::os::unix::fs::symlink(dir.path().join("elsewhere"), root.join("linked")).unwrap();
            write(&root, at, "1");
            let uri = |name: &str| FileUri::from_path(dir.path().join(name).to_str().unwrap());
            let (mut model, inputs) = model();
            (model.root, model.home) = (uri("r").unwrap(), uri("home").unwrap());
            model.user = Box::default();
            model.entries = Box::new([PathEntry {
                place: Place::Inside(path(at)),
                origin: Origin::Unknown,
                made_by: None,
                jar: Some(JarStat {
                    size: 1,
                    mtime: MTime { secs: 0, nanos: 0 },
                    sha256: Some(digest(b"1")),
                }),
                absent: false,
                runs: None,
            }]);
            let model = Arc::new(model);
            let source = DiskModels::new(dir.path(), InlinePool);
            fs::create_dir(dir.path().join("models")).unwrap();
            fs::write(source.path_of(&model.root), "{}").unwrap();
            let looker = Looker {
                source: source.clone(),
                clock: FakeWallClock::at(i64::MAX >> 32),
                pool: InlinePool,
                granularity: Duration::ZERO,
                late_events: false,
            };
            let listed = Arc::new(Listed::new(FILES.iter().map(|(file, _)| path(file)), 0));
            let look = |last: Option<&Arc<Seen>>| {
                let parts = Parts::of([&*model]);
                block_on(looker.look(&model.root, &listed, parts, last)).unwrap()
            };
            let seen = look(None);
            let before = standing(&model, &inputs, &listed, &seen);
            let stamp = block_on(source.stamp(&model.root)).unwrap().unwrap();
            let unwatched = Unwatched::new(
                model.root.clone(),
                Arc::clone(&seen),
                Arc::clone(&model),
                stamp,
            );
            let same_before = block_on(unwatched.is_as_it_was(&source));

            // when
            write(&root, at, "another");
            let same = block_on(unwatched.is_as_it_was(&source));
            let after = standing(&model, &inputs, &listed, &look(Some(&seen)));

            // then
            assert_eq!((before, same_before), (Standing::Current, true), "{at}");
            assert!(!same, "{at}");
            assert_eq!(after, because(Stale::Changed(path(at))), "{at}");
        }
    }

    /// What the build's code names counts wherever it lies, in a source root or where Git ignores it, and as well when it was not
    /// there before; and what the script did not list of it is new.
    #[test]
    fn should_not_be_current_when_a_file_that_the_build_s_code_names_changed_or_came() {
        const CODE: &str = "file('app/src/main/resources/v.txt'); file(\"$dir/key.txt\"); \
                            file(\"$rootDir/later/l.txt\"); file('build/made.txt')";
        const TRACKED: &str = "app/src/main/resources/v.txt";
        const IGNORED: &str = "secret/key.txt";
        type Change = fn(&mut Checkout, &mut ProjectModel, &mut RunInputs);
        let cases: [(&str, Change, Option<Stale>); 9] = [
            ("nothing", |_, _, _| (), None),
            (
                "one in a source root",
                |here, _, _| here.write(TRACKED, "2"),
                Some(Stale::Changed(path(TRACKED))),
            ),
            (
                "one in a source root that the script forgot",
                |_, _, inputs| {
                    let of = inputs.inputs.iter();
                    inputs.inputs = of.filter(|i| i.path.as_str() != TRACKED).cloned().collect();
                },
                Some(Stale::Added(path(TRACKED))),
            ),
            (
                "an ignored one",
                |here, _, _| write(here.dir.path(), IGNORED, "2"),
                Some(Stale::Changed(path(IGNORED))),
            ),
            (
                "an ignored one that is gone",
                |here, _, _| fs::remove_file(here.dir.path().join(IGNORED)).unwrap(),
                Some(Stale::Removed(path(IGNORED))),
            ),
            (
                "an ignored one that changed while the script ran",
                |_, _, inputs| inputs.changed = Box::new([path(IGNORED)]),
                Some(Stale::ChangedDuringTheRun(path(IGNORED))),
            ),
            (
                "an ignored one that comes later",
                |here, _, _| write(here.dir.path(), "later/l.txt", "1"),
                Some(Stale::Added(path("later/l.txt"))),
            ),
            (
                "one from the code's own directory",
                |here, _, inputs| {
                    here.write("inc/build.gradle", "file('own.txt')");
                    let of = inputs.inputs.iter_mut();
                    for input in of.filter(|input| input.path.as_str() == "inc/build.gradle") {
                        input.content = Content::Digest(digest(b"file('own.txt')"));
                    }
                    write(here.dir.path(), "inc/own.txt", "1");
                },
                Some(Stale::Added(path("inc/own.txt"))),
            ),
            (
                "what a build writes",
                |here, _, _| write(here.dir.path(), "build/made.txt", "1"),
                None,
            ),
        ];

        for (what, change, expected) in cases {
            // given
            let (mut model, mut inputs) = model();
            let mut here = Checkout::new();
            here.write("build.gradle", CODE);
            here.write(TRACKED, "1");
            write(here.dir.path(), IGNORED, "1");
            let input = |file: &str, text: &str| Input {
                path: path(file),
                content: Content::Digest(digest(text.as_bytes())),
            };
            let of = inputs
                .inputs
                .iter()
                .filter(|i| i.path.as_str() != "build.gradle");
            let of = of
                .cloned()
                .chain([input("build.gradle", CODE), input(TRACKED, "1")]);
            inputs.inputs = of.collect();
            model.unlisted = Box::new([input(IGNORED, "1")]);

            // when
            change(&mut here, &mut model, &mut inputs);
            let standing = here.standing(&(model, inputs));

            // then
            let expected = expected.map_or(Standing::Current, because);
            assert_eq!(standing, expected, "{what}");
        }
    }

    /// A file that was not there at the look, where no watch of the build tells that it came; with `late_events` no watch is
    /// trusted to.
    #[test]
    fn should_see_a_file_come_when_no_watch_tells_of_it() {
        let cases = [
            ("nothing", None, false, true),
            (
                "a named one in a directory that is watched",
                Some("app/new.txt"),
                false,
                true,
            ),
            (
                "a named one in an ignored directory",
                Some("secret/new.txt"),
                false,
                false,
            ),
            (
                "a named one in a directory that comes too",
                Some("secret/a/new.txt"),
                false,
                false,
            ),
            (
                "a named one, with late events",
                Some("app/new.txt"),
                true,
                false,
            ),
            (
                "the build's properties, with late events",
                Some("local.properties"),
                true,
                false,
            ),
            (
                "a JAR beside another, with late events",
                Some("libs/b.jar"),
                true,
                false,
            ),
            (
                "a script of a project, with late events",
                Some("app/build.gradle"),
                true,
                false,
            ),
            (
                "a script beside a listed file in a directory named as output",
                Some("tools/bin/new.gradle"),
                false,
                false,
            ),
            (
                "a source, with late events",
                Some("app/src/main/java/a/B.java"),
                true,
                true,
            ),
        ];
        for (what, new, late_events, expected) in cases {
            // given: an ignored `secret/`
            let dir = Scratch::new("comes");
            let root = dir.path().join("r");
            let code = "file('app/new.txt'); file('secret/new.txt'); file('secret/a/new.txt')";
            for (file, text) in FILES.into_iter().chain([
                ("build.gradle", code),
                ("libs/a.jar", "a"),
                ("tools/bin/run.sh", ""),
            ]) {
                write(&root, file, text);
            }
            write(&root, "secret/other.txt", "");
            let uri = |name: &str| FileUri::from_path(dir.path().join(name).to_str().unwrap());
            let (mut model, _) = model();
            (model.root, model.home) = (uri("r").unwrap(), uri("home").unwrap());
            (model.user, model.projects) = (Box::default(), Box::new([Place::Inside(path("app"))]));
            let model = Arc::new(model);
            let source = DiskModels::new(dir.path(), InlinePool);
            fs::create_dir(dir.path().join("models")).unwrap();
            fs::write(source.path_of(&model.root), "{}").unwrap();
            let looker = Looker {
                source: source.clone(),
                clock: FakeWallClock::at(i64::MAX >> 32),
                pool: InlinePool,
                granularity: Duration::ZERO,
                late_events,
            };
            let files = FILES
                .iter()
                .map(|(file, _)| path(file))
                .chain([path("libs/a.jar"), path("tools/bin/run.sh")]);
            let listed = Arc::new(Listed::new(files, 0));
            let look = looker.look(&model.root, &listed, Parts::of([&*model]), None);
            let seen = block_on(look).unwrap();
            let stamp = block_on(source.stamp(&model.root)).unwrap().unwrap();
            let unwatched = Unwatched::new(model.root.clone(), seen, Arc::clone(&model), stamp);

            // when
            if let Some(new) = new {
                write(&root, new, "1");
            }
            let same = block_on(unwatched.is_as_it_was(&source));

            // then
            assert_eq!(same, expected, "{what}");
        }
    }

    /// Each is written through a path that no watch of the build has.
    #[test]
    fn should_see_a_change_that_no_watch_tells_of_when_an_answer_rests_on_a_look() {
        // given: a build file with a second name outside, a Gradle user home and the model's own file
        type Change = fn(&Path);
        let changes: [(&str, Change, bool); 5] = [
            ("nothing", |_| (), true),
            (
                "a covered file",
                |dir| write(dir, "r/gradle.properties", "a=2"),
                true,
            ),
            (
                "the second name",
                |dir| fs::write(dir.join("other"), "another").unwrap(),
                false,
            ),
            (
                "the user's settings",
                |dir| write(dir, "home/init.d/a.gradle", ""),
                false,
            ),
            (
                "another model",
                |dir| {
                    let mut models = fs::read_dir(dir.join("models")).unwrap();
                    fs::write(models.next().unwrap().unwrap().path(), "{ }").unwrap();
                },
                false,
            ),
        ];

        for (what, change, expected) in changes {
            let dir = Scratch::new("unwatched");
            for (file, text) in FILES {
                write(&dir.path().join("r"), file, text);
            }
            fs::hard_link(dir.path().join("r/build.gradle"), dir.path().join("other")).unwrap();
            let uri = |name: &str| FileUri::from_path(dir.path().join(name).to_str().unwrap());
            let (mut model, _) = model();
            (model.root, model.home) = (uri("r").unwrap(), uri("home").unwrap());
            model.user = Box::default();
            let model = Arc::new(model);
            let source = DiskModels::new(dir.path(), InlinePool);
            fs::create_dir(dir.path().join("models")).unwrap();
            fs::write(source.path_of(&model.root), "{}").unwrap();
            let looker = Looker {
                source: source.clone(),
                clock: FakeWallClock::at(i64::MAX >> 32),
                pool: InlinePool,
                granularity: Duration::ZERO,
                late_events: false,
            };
            let listed = Arc::new(Listed::new(FILES.iter().map(|(file, _)| path(file)), 0));
            let parts = Parts::of([&*model]);
            let seen = block_on(looker.look(&model.root, &listed, parts, None)).unwrap();
            let stamp = block_on(source.stamp(&model.root)).unwrap().unwrap();
            let unwatched = Unwatched::new(model.root.clone(), seen, Arc::clone(&model), stamp);

            // when
            change(dir.path());
            let same = block_on(unwatched.is_as_it_was(&source));

            // then
            assert_eq!(same, expected, "{what}");
        }
    }

    #[test]
    fn should_be_current_when_another_checkout_holds_the_same() {
        // given
        let (model, here) = (model(), Checkout::new());

        // when
        let standing = here.standing(&model);

        // then
        assert_eq!(standing, Standing::Current);
    }

    #[test]
    fn should_not_be_current_when_a_file_that_counts_changed_or_went() {
        // given
        let counted = [
            "settings.gradle",
            "build.gradle",
            "gradle.properties",
            "gradle/libs.versions.toml",
            "app/gradle.lockfile",
            "gradlew",
            "inc/build.gradle",
            "inc/src/main/java/Inc.java",
            "conf/versions.txt",
        ];

        for file in counted {
            let (model, mut here) = (model(), Checkout::new());
            here.write(file, "another");

            // when
            let changed = here.standing(&model);
            fs::remove_file(here.dir.path().join(file)).unwrap();
            let gone = here.standing(&model);
            here.listed.remove(&path(file));
            let unlisted = here.standing(&model);

            // then
            assert_eq!(changed, because(Stale::Changed(path(file))));
            assert_eq!(gone, because(Stale::Removed(path(file))));
            assert_eq!(unlisted, because(Stale::Removed(path(file))));
        }
    }

    #[test]
    fn should_not_be_current_when_a_file_that_counts_is_new() {
        // given
        let new = [
            "app/build.gradle",
            "gradle/any.txt",
            "buildSrc/src/main/java/New.java",
            "inc/notes.md",
            "app/src/main/java/module-info.java",
            "app/versions.txt",
        ];

        for file in new {
            let (model, mut here) = (model(), Checkout::new());
            here.write(file, "");

            // when
            let standing = here.standing(&model);

            // then
            assert_eq!(standing, because(Stale::Added(path(file))));
        }
    }

    #[test]
    fn should_stay_current_when_what_changed_is_a_source_or_a_document() {
        // given
        let (model, mut here) = (model(), Checkout::new());
        here.write("app/src/main/java/a/A.java", "class A { int x; }");
        here.write("app/src/main/java/a/B.java", "class B {}");
        here.write("app/src/main/resources/a.properties", "a=2");
        here.write("README.md", "# another");
        here.write("CHANGELOG.md", "new");
        here.write("conf/other.txt", "2");

        // when
        let standing = here.standing(&model);

        // then
        assert_eq!(standing, Standing::Current);
    }

    #[test]
    fn should_not_be_current_when_the_run_itself_saw_a_change() {
        // given
        let (mut model, here) = (model(), Checkout::new());
        model.1.changed = Box::new([path("README.md"), path("build.gradle")]);

        // when
        let standing = here.standing(&model);

        // then
        let during = Stale::ChangedDuringTheRun(path("build.gradle"));
        assert_eq!(standing, because(during));
    }

    #[test]
    fn should_not_be_current_when_an_included_build_is_out_of_sight() {
        // given
        let outside = Place::Outside(FileUri::from_path("/elsewhere/build").unwrap());

        for build in [outside, Place::Inside(path("submodule"))] {
            let (mut model, here) = (model(), Checkout::new());
            model.0.builds = model
                .0
                .builds
                .iter()
                .cloned()
                .chain([build.clone()])
                .collect();

            // when
            let standing = here.standing(&model);

            // then
            assert_eq!(standing, because(Stale::BuildElsewhere(build)));
        }
    }

    #[test]
    fn should_not_be_current_when_a_project_or_a_link_is_not_looked_into() {
        // given: a repository of its own, a file behind a link, a directory behind one
        let sub = Place::Inside(path("sub"));
        let mut cases = Vec::new();
        let (mut model_of_sub, here) = (model(), Checkout::new());
        model_of_sub.0.projects = Box::new([Place::Inside(path("app")), sub.clone()]);
        cases.push((model_of_sub, here, Stale::ProjectElsewhere(sub)));
        for link in ["linked.gradle", "gradle"] {
            let (mut model, mut here) = (model(), Checkout::new());
            let at = here.dir.path().join(link);
            if link == "gradle" {
                fs::rename(&at, here.dir.path().join("conf/gradle")).unwrap();
                here.listed.remove(&path("gradle/libs.versions.toml"));
                let kept = model
                    .1
                    .inputs
                    .iter()
                    .filter(|input| !input.path.as_str().starts_with("gradle/"));
                model.1.inputs = kept.cloned().collect();
            }
            let target = format!("conf/{link}");
            jfl_testkit::fixtures::symlink(Path::new(&target), &at).unwrap();
            here.listed.insert(path(link));
            let input = Input {
                path: path(link),
                content: Content::Link(target.into()),
            };
            model.1.inputs = model.1.inputs.iter().cloned().chain([input]).collect();
            cases.push((model, here, Stale::Link(path(link))));
        }

        for (model, here, expected) in cases {
            // when
            let standing = here.standing(&model);

            // then
            assert_eq!(standing, because(expected));
        }
    }

    /// The script follows the link, and has the digest of what it leads to.
    #[test]
    fn should_say_that_a_jar_is_a_link_when_it_is_one() {
        // given
        let (mut model, here) = (model(), Checkout::new());
        write(here.dir.path(), "lib/there", "jar");
        let link = here.dir.path().join("lib/linked.jar");
        jfl_testkit::fixtures::symlink(Path::new("there"), &link).unwrap();
        model.0.entries = Box::new([PathEntry {
            place: Place::Inside(path("lib/linked.jar")),
            origin: Origin::Unknown,
            made_by: None,
            jar: Some(JarStat {
                size: 3,
                mtime: MTime { secs: 1, nanos: 0 },
                sha256: Some(digest(b"jar")),
            }),
            absent: false,
            runs: None,
        }]);

        // when
        let standing = here.standing(&model);

        // then
        assert_eq!(standing, because(Stale::Link(path("lib/linked.jar"))));
    }

    /// `lib/kept.jar` is listed by Git and `lib/ignored.jar` is not; both are on a class path.
    #[test]
    fn should_not_be_current_when_a_jar_below_the_root_is_another_or_new() {
        // given: the ignored one is over the size to which another file is digested
        let large = "j".repeat(9 * 1024 * 1024);
        let with_jars = || {
            let (mut model, mut here) = (model(), Checkout::new());
            here.write("lib/kept.jar", "kept");
            write(here.dir.path(), "lib/ignored.jar", &large);
            let entry = |(name, text): (&str, &str)| PathEntry {
                place: Place::Inside(path(&format!("lib/{name}.jar"))),
                origin: Origin::Unknown,
                made_by: None,
                jar: Some(JarStat {
                    size: 1,
                    mtime: MTime { secs: 1, nanos: 0 },
                    sha256: Some(digest(text.as_bytes())),
                }),
                absent: false,
                runs: None,
            };
            model.0.entries = [("kept", "kept"), ("ignored", &large)].map(entry).into();
            let input = Input {
                path: path("lib/kept.jar"),
                content: Content::Digest(digest(b"kept")),
            };
            model.1.inputs = model.1.inputs.iter().cloned().chain([input]).collect();
            (model, here)
        };
        let (model, here) = with_jars();
        assert_eq!(here.standing(&model), Standing::Current);
        let jar = |name: &str| match name {
            "resource" => path("app/src/main/resources/lib/a.jar"),
            _ => path(&format!("lib/{name}.jar")),
        };

        for (name, expected) in [
            ("kept", Stale::Changed(jar("kept"))),
            ("ignored", Stale::Changed(jar("ignored"))),
            ("new", Stale::Added(jar("new"))),
            ("resource", Stale::Added(jar("resource"))),
        ] {
            let (model, mut here) = with_jars();
            write(here.dir.path(), jar(name).as_str(), "another");
            if !["kept", "ignored"].contains(&name) {
                here.listed.insert(jar(name));
            }

            // when
            let standing = here.standing(&model);

            // then
            assert_eq!(standing, because(expected));
        }
    }

    #[test]
    fn should_be_current_when_git_still_lists_a_file_that_was_gone_at_the_run() {
        // given
        let (model, mut here) = (model(), Checkout::new());
        here.listed.insert(path("old.gradle"));

        // when
        let standing = here.standing(&model);

        // then
        assert_eq!(standing, Standing::Current);
    }

    #[test]
    fn should_ask_for_a_module_descriptor_by_its_presence_when_its_text_changed() {
        // given
        let file = "app/src/main/java/module-info.java";
        let (mut model, mut here) = (model(), Checkout::new());
        let input = Input {
            path: path(file),
            content: Content::Digest(digest(b"module m {}")),
        };
        model.1.inputs = model.1.inputs.iter().cloned().chain([input]).collect();
        here.write(file, "module m { requires n; }");

        // when
        let standing = here.standing(&model);

        // then
        assert_eq!(standing, Standing::Current);
    }
}
