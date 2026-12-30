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
        Listed, Looker, Parts, Stale, Standing, standing,
    };
    use jfl_application::{
        Content, Input, JarStat, MTime, Origin, PathEntry, Place, ProjectModel, RunInputs,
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
