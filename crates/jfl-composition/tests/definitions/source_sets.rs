//! What is known of a test's name once the build says what its tests are compiled against (PROJ-02): the standard source
//! layout (`layout.rs`) makes an answer likely, and a current model confirms it, or says otherwise, for each source set by itself.
//! The rule is `jfl_application::project_model::layout`; here it is asked by whole queries.

use std::sync::Arc;

use jfl_application::library_names::{LibraryReader, Wanted};
use jfl_application::project_model::current::{Standing, Unwatched};
use jfl_application::project_model::layout::SourceSets;
use jfl_application::project_model::reader::{BuildModel, BuildModelState, ViewModels};
use jfl_application::project_model::sources::UnlistedSources;
use jfl_application::project_model::tasks::CompileTasks;
use jfl_application::{
    CompileTask, EntryId, FileStat, JarStat, Jdk, MTime, NoClaim, Origin, PathEntry, Place,
    ProjectModel, QueryCache, Reason, Runs,
};
use jfl_domain::{Envelope, IncompleteReason, Location, Premise, RelPath, TargetStatus};
use jfl_testkit::contracts::library_indexer::ClassFile;
use jfl_testkit::exec::{InlinePool, block_on};
use jfl_testkit::fakes::library_files::MemoryLibraryFiles;
use jfl_testkit::fakes::library_indexer::{TextIndexer, text};

use super::given::{World, uri};
use super::layout::{Known, UNREADABLE, known, last};

const T: &str = "package p;\npublic class T { public static int f() { return 1; } }\n";
const TEST: &str = "package p;\nclass U { T t; }\n";
const MAIN_FILE: &str = "m/src/main/java/p/T.java";
const TEST_FILE: &str = "m/src/test/java/p/U.java";

fn place(path: &str) -> Place {
    match path {
        "" => Place::Root,
        path => match path.strip_prefix('/') {
            Some(_) => Place::Outside(uri(path)),
            None => Place::Inside(RelPath::new(path).unwrap()),
        },
    }
}

/// An entry of a class path: `:m:main`, what `:m:compileJava` makes; `:m:`, a JAR of that project; `lib`, a library.
fn entry(written: &str) -> PathEntry {
    let (origin, made_by) = match written.rsplit_once(':') {
        None => (Origin::Library("made:lib:1".into()), None),
        Some((project, set)) => {
            let origin = Origin::Module {
                project: project.into(),
                set: (!set.is_empty()).then(|| set.into()),
            };
            let made_by = match set {
                "" => format!("{project}:jar"),
                "main" => format!("{project}:compileJava"),
                set => format!("{project}:compile_{set}"),
            };
            (origin, Some(made_by.into()))
        }
    };
    let library = matches!(origin, Origin::Library(_));
    PathEntry {
        place: match library {
            true => place("/cache/lib.jar"),
            false => place(&format!("out/{}", written.replace(':', "_"))),
        },
        origin,
        made_by,
        jar: library.then_some(JAR),
        absent: !library,
        runs: None,
    }
}

const JAR: JarStat = JarStat {
    size: 1,
    mtime: MTime { secs: 0, nanos: 0 },
    sha256: None,
};

/// A build of modules with a main and a test source set each, the test's class path as given.
struct Build {
    /// Where it is in the view.
    dir: &'static str,
    standing: Standing,
    /// The module's directory, its tests' source directories, their class path, and whether nothing may rest on the tests' task.
    modules: Vec<(&'static str, Vec<&'static str>, Vec<&'static str>, bool)>,
    /// What else is so in its model.
    more: fn(&mut ProjectModel),
}

impl Build {
    /// `m`, whose tests are compiled against its main sources.
    fn plain() -> Self {
        Self::of(&[":m:main", "lib"])
    }

    fn of(class_path: &[&'static str]) -> Self {
        Self {
            dir: "",
            standing: Standing::Current,
            modules: vec![("m", vec!["m/src/test/java"], class_path.to_vec(), false)],
            more: |_| {},
        }
    }

    fn state(&self) -> BuildModelState {
        let (mut entries, mut compiles) = (Vec::new(), Vec::new());
        for (module, roots, class_path, refused) in &self.modules {
            let first = u32::try_from(entries.len()).unwrap();
            entries.extend(class_path.iter().map(|written| entry(written)));
            let last = u32::try_from(entries.len()).unwrap();
            let main = format!("{module}/src/main/java");
            compiles.push(task(module, "main", &[&main], Vec::new(), false));
            let class_path = (first..last).map(EntryId).collect();
            compiles.push(task(module, "test", roots, class_path, *refused));
        }
        let root = uri(super::given::ROOT);
        let mut model = ProjectModel {
            root: root.clone(),
            gradle: "9.9.1".into(),
            made_ms: 0,
            home: uri("/home/.gradle"),
            builds: Box::default(),
            projects: Box::default(),
            no_claim: Box::default(),
            unlisted: Box::default(),
            user: Box::default(),
            entries: entries.into(),
            compiles: compiles.into(),
        };
        (self.more)(&mut model);
        let model = Arc::new(model);
        let at = MTime { secs: 0, nanos: 0 };
        let stamp = FileStat {
            size: 0,
            mtime: at,
            inode: 0,
            ctime: at,
            links: 1,
        };
        BuildModelState::Read {
            unwatched: Unwatched::new(root, Arc::default(), Arc::clone(&model), stamp)
                .with_sources(Arc::new(nothing_unlisted(&model))),
            tasks: Arc::new(CompileTasks::of(model, &[])),
            standing: self.standing.clone(),
            changed_jars: 0,
        }
    }
}

/// Every source directory of a model, with no file that Git does not list.
fn nothing_unlisted(model: &ProjectModel) -> UnlistedSources {
    let of = |task: &CompileTask| {
        let dirs = task.roots.iter().chain(&task.generated);
        let inside = dirs.filter_map(|dir| match dir {
            Place::Inside(dir) => Some(dir.as_str().into()),
            Place::Root | Place::Outside(_) => None,
        });
        inside.collect::<Vec<Box<str>>>()
    };
    UnlistedSources::with_none(model.compiles.iter().flat_map(of))
}

fn jdk(version: &str) -> Jdk {
    Jdk {
        home: uri("/jdk"),
        version: version.into(),
        vendor: "made".into(),
    }
}

fn task(
    module: &str,
    set: &str,
    roots: &[&str],
    class_path: Vec<EntryId>,
    refused: bool,
) -> CompileTask {
    let name = if set == "main" {
        "compileJava"
    } else {
        "compileTestJava"
    };
    let reason = Reason {
        why: NoClaim::Actions,
        of: Box::default(),
    };
    CompileTask {
        task: format!(":{module}:{name}").into(),
        set: Some(set.into()),
        class_path: class_path.into(),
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
        jdk: Some(jdk("21.0.5+11-LTS")),
        no_claim: if refused {
            Box::new([reason])
        } else {
            Box::default()
        },
    }
}

fn sets(builds: &[Build]) -> Option<SourceSets> {
    SourceSets::of(&view_models(builds))
}

fn view_models(builds: &[Build]) -> ViewModels {
    ViewModels {
        builds: builds
            .iter()
            .map(|build| BuildModel {
                dir: build.dir.into(),
                model: build.state(),
            })
            .collect(),
        left_out: 0,
        failed: None,
        looked_at: Arc::default(),
    }
}

/// The JAR of the class paths here, and another version of it in the cache.
const ON_THE_PATH: &str = "lib.jar";
const CACHED: &str = "2/lib.jar";
/// A JAR that a source set of another module writes its classes into.
const OF_A_MODULE: &str = "k.jar";

const fn class(entry: &'static str, name: &'static str) -> ClassFile {
    ClassFile {
        entry,
        name,
        supertypes: &["java/lang/Object"],
        fields: &[],
        methods: &[],
        types: &[],
    }
}

/// JARs of the cache, each by its path and its bytes.
type Jars<'a> = &'a [(&'a str, &'a [u8])];

/// What a cache says that has these JARs, to views with the packages `p`, `q`, `org.slf4j` and `org.other` whose builds name the first
/// and [`OF_A_MODULE`].
fn holding(jars: Jars<'_>) -> QueryCache {
    let files = MemoryLibraryFiles::default();
    for (path, jar) in jars {
        files.write(&uri("/cache"), path, jar);
    }
    let mut reader = LibraryReader::new(files, TextIndexer, vec![uri("/cache")]);
    let given = jars.iter().map(|(path, _)| *path);
    let named = given
        .filter(|path| *path == OF_A_MODULE)
        .chain([ON_THE_PATH]);
    let wanted = Wanted {
        packages: ["p", "q", "org/slf4j", "org/other"].map(Box::from).into(),
        jars: named.map(|jar| uri(&format!("/cache/{jar}"))).collect(),
        ..Wanted::default()
    };
    let names = block_on(reader.read(&InlinePool, wanted)).unwrap();
    let cache = QueryCache::new(jfl_composition::languages::resolvers());
    cache.set_libraries(Arc::new(names));
    cache
}

/// The JAR of the class paths is read, and has no class of the view's names.
fn cache() -> QueryCache {
    let of = text(&[class("lib/Out.class", "lib/Out")]);
    holding(&[(ON_THE_PATH, of.as_bytes())])
}

fn world<'a>(files: impl IntoIterator<Item = &'a (&'a str, &'a str)>) -> World {
    let files = files
        .into_iter()
        .map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec()));
    World::new(files.collect())
}

/// Every place of a list, whatever is known of it.
fn places(list: &Envelope) -> Vec<Location> {
    let possible = list.possible().iter().map(|hit| hit.location.clone());
    let mut places: Vec<_> = list.exact().iter().cloned().chain(possible).collect();
    places.sort_unstable();
    places
}

#[test]
fn should_know_a_test_s_name_by_the_build_only_when_its_source_set_bears_the_layout_out() {
    // given: what the build says, and how `T` is then known in a test of `m`
    let with = |change: fn(&mut Build)| {
        let mut build = Build::plain();
        change(&mut build);
        vec![build]
    };
    let cases: Vec<(&str, Vec<Build>, Known)> = vec![
        ("no build", Vec::new(), Known::Likely),
        ("against main", vec![Build::plain()], Known::Proved),
        (
            "the test's own output of another compiler before main",
            vec![Build::of(&[":m:test", ":m:main", "lib"])],
            Known::Likely,
        ),
        (
            "an output of its own project before main, the task in no source set",
            with(|build| {
                build.modules[0].2.insert(0, ":m:");
                build.more = |m| m.compiles[1].set = None;
            }),
            Known::Likely,
        ),
        (
            "against main, the task in no source set",
            with(|build| build.more = |m| m.compiles[1].set = None),
            Known::Proved,
        ),
        (
            "a source by itself beside the tests' directory",
            with(|build| build.more = |m| m.compiles[1].stray = Box::new([place("gen/p/T.java")])),
            Known::Likely,
        ),
        (
            "one task for main's sources and the tests",
            with(|build| {
                build.more = |m| {
                    let mut both = m.compiles[0].clone();
                    both.roots = ["m/src/main/java", "m/src/test/java"].map(place).into();
                    m.compiles = Box::new([both]);
                };
            }),
            Known::Proved,
        ),
        (
            "a library before main",
            vec![Build::of(&["lib", ":m:main"])],
            Known::Likely,
        ),
        (
            "another module before main",
            vec![Build::of(&[":k:main", ":m:main"])],
            Known::Likely,
        ),
        (
            "main packed into a JAR",
            vec![Build::of(&[":m:", "lib"])],
            Known::Likely,
        ),
        (
            "against a published version of it",
            vec![Build::of(&["lib"])],
            Known::No,
        ),
        (
            "against another module alone",
            vec![Build::of(&[":k:main"])],
            Known::No,
        ),
        ("against nothing", vec![Build::of(&[])], Known::No),
        (
            "tests in a second directory, all of it read",
            with(|build| build.modules[0].1.push("other")),
            Known::Proved,
        ),
        (
            "a task that nothing may rest on",
            with(|build| build.modules[0].3 = true),
            Known::Likely,
        ),
        (
            "tests in a directory that the view has nothing of",
            with(|build| build.modules[0].1.push("m/build/generated/test")),
            Known::Likely,
        ),
        (
            "tests in a directory outside",
            with(|build| build.modules[0].1.push("/elsewhere")),
            Known::Likely,
        ),
        (
            "tests in a second directory with a file that is not read",
            with(|build| build.modules[0].1.push("more")),
            Known::Likely,
        ),
        (
            "tests in no source set",
            with(|build| build.modules[0].1 = vec!["m/src/other/java"]),
            Known::Likely,
        ),
        (
            "a model that is not current",
            with(|build| {
                build.standing = Standing::NotCurrent {
                    reasons: Box::default(),
                    more: 1,
                };
            }),
            Known::Likely,
        ),
        (
            "a build of its own inside, with no model",
            vec![
                Build::plain(),
                Build {
                    dir: "m",
                    standing: Standing::NotCurrent {
                        reasons: Box::default(),
                        more: 1,
                    },
                    modules: Vec::new(),
                    more: |_| {},
                },
            ],
            Known::Likely,
        ),
    ];

    for (what, builds, want) in cases {
        let written = [
            (MAIN_FILE, T),
            ("more/p/M.java", "package p;\nclass M {}\n"),
            ("other/p/O.java", "package p;\nclass O {}\n"),
            (TEST_FILE, TEST),
        ];
        let mut files: Vec<_> = written
            .iter()
            .map(|(path, text)| ((*path).to_owned(), text.as_bytes().to_vec()))
            .collect();
        files.push(("more/p/K.kt".to_owned(), UNREADABLE.to_vec()));
        let mut world = World::new(files);
        let used = last(&world, TEST_FILE, " T t").saturating_sub(2);
        world.source_sets = sets(&builds);

        // when
        let answer = world.def(TEST_FILE, used, &cache());

        // then: no model makes an answer complete
        assert_eq!(known(&answer), want, "{what}: {answer:?}");
        assert!(!answer.complete(), "{what}");
        if want == Known::Proved {
            let by_model = IncompleteReason::TargetByModel(Premise::StandardLayout);
            assert!(answer.incomplete_because().contains(&by_model), "{what}");
            assert_eq!(
                answer.target().map(|target| target.status),
                Some(TargetStatus::Exact)
            );
        }
    }
}

/// Puts a JAR of the library `name` on the processor path of `m`'s tests, of which the script saw that `javac` runs `runs`.
fn on_the_processor_path(model: &mut ProjectModel, name: &str, runs: Option<Runs>) {
    let mut entries = core::mem::take(&mut model.entries).into_vec();
    let at = EntryId(u32::try_from(entries.len()).unwrap());
    entries.push(PathEntry {
        place: place("/cache/a.jar"),
        origin: match name {
            "" => Origin::Unknown,
            name => Origin::Library(name.into()),
        },
        made_by: None,
        jar: Some(JAR),
        absent: false,
        runs,
    });
    model.entries = entries.into();
    model.compiles[1].processors = Box::new([at]);
}

const PROCESSOR: Option<Runs> = Some(Runs {
    processor: true,
    plugin: false,
});
const PLUGIN: Option<Runs> = Some(Runs {
    processor: false,
    plugin: true,
});
/// Another module `k` whose main sources cannot be known for `why`.
fn with_another_module(model: &mut ProjectModel, why: Reason) {
    let mut compiles = core::mem::take(&mut model.compiles).into_vec();
    let mut other = task("k", "main", &["k/src/main/java"], Vec::new(), false);
    other.no_claim = Box::new([why]);
    compiles.push(other);
    model.compiles = compiles.into();
}

const NOTHING: Option<Runs> = Some(Runs {
    processor: false,
    plugin: false,
});

#[test]
fn should_leave_a_test_s_name_likely_when_the_build_may_give_it_another_class() {
    // given: a build that bears the layout out but for one thing
    type Change = fn(&mut ProjectModel);
    let cases: [(&str, Change, Known); 18] = [
        (
            "Lombok",
            |m| on_the_processor_path(m, "org.projectlombok:lombok:1.18.38", PROCESSOR),
            Known::Proved,
        ),
        (
            "Error Prone",
            |m| on_the_processor_path(m, "com.google.errorprone:error_prone_core:2.49.0", PLUGIN),
            Known::Proved,
        ),
        (
            "a library that no processor is in",
            |m| on_the_processor_path(m, "com.google.guava:guava:33", NOTHING),
            Known::Proved,
        ),
        (
            "another processor",
            |m| on_the_processor_path(m, "org.mapstruct:mapstruct-processor:1", PROCESSOR),
            Known::Likely,
        ),
        (
            "a processor by a name that begins as Lombok's",
            |m| on_the_processor_path(m, "org.projectlombok:lombok-more:1", PROCESSOR),
            Known::Likely,
        ),
        (
            "a processor of no library",
            |m| on_the_processor_path(m, "", PROCESSOR),
            Known::Likely,
        ),
        (
            "another plugin",
            |m| on_the_processor_path(m, "org.projectlombok:lombok:1.18.38", PLUGIN),
            Known::Likely,
        ),
        (
            "a JAR that nobody looked into",
            |m| on_the_processor_path(m, "org.projectlombok:lombok:1.18.38", None),
            Known::Likely,
        ),
        (
            "a processor that is not run",
            |m| {
                on_the_processor_path(m, "org.mapstruct:mapstruct-processor:1", PROCESSOR);
                m.compiles[1].args = Box::new(["-proc:none".into()]);
            },
            Known::Proved,
        ),
        (
            "a processor that is run after all",
            |m| {
                on_the_processor_path(m, "org.mapstruct:mapstruct-processor:1", PROCESSOR);
                m.compiles[1].args = Box::new(["-proc:none".into(), "-proc:full".into()]);
            },
            Known::Likely,
        ),
        (
            "a version that may change on the class path of main",
            |m| m.compiles[0].no_claim = Box::new([changing()]),
            Known::Likely,
        ),
        (
            "a version that may change on the class path of another module",
            |m| with_another_module(m, changing()),
            Known::Likely,
        ),
        (
            "another module that nothing is known of",
            |m| {
                let why = NoClaim::Actions;
                with_another_module(
                    m,
                    Reason {
                        why,
                        of: Box::default(),
                    },
                );
            },
            Known::Proved,
        ),
        (
            "a version that may change of what the build itself asks for",
            |m| m.no_claim = Box::new([changing()]),
            Known::Likely,
        ),
        (
            "no word of the JDK",
            |m| m.compiles[1].jdk = None,
            Known::Likely,
        ),
        (
            "JDK 8",
            |m| m.compiles[1].jdk = Some(jdk("1.8.0_392")),
            Known::Proved,
        ),
        (
            "the newest JDK that is known",
            |m| m.compiles[1].jdk = Some(jdk("27-ea+3")),
            Known::Proved,
        ),
        (
            "a newer JDK",
            |m| m.compiles[1].jdk = Some(jdk("28")),
            Known::Likely,
        ),
    ];
    for (what, more, want) in cases {
        let mut world = world(&[(MAIN_FILE, T), (TEST_FILE, TEST)]);
        let used = last(&world, TEST_FILE, " T t").saturating_sub(2);
        let mut build = Build::plain();
        build.more = more;
        world.source_sets = sets(&[build]);

        // when
        let answer = world.def(TEST_FILE, used, &cache());

        // then
        assert_eq!(known(&answer), want, "{what}: {answer:?}");
    }
}

#[test]
fn should_leave_a_test_s_name_likely_when_a_build_of_the_view_was_left_out() {
    // given: a build that bears the layout out, and how many of the view were not looked at
    for (left_out, want) in [(0, Known::Proved), (1, Known::Likely)] {
        let mut world = world(&[(MAIN_FILE, T), (TEST_FILE, TEST)]);
        let used = last(&world, TEST_FILE, " T t").saturating_sub(2);
        world.source_sets = SourceSets::of(&ViewModels {
            left_out,
            ..view_models(&[Build::plain()])
        });

        // when
        let answer = world.def(TEST_FILE, used, &cache());

        // then
        assert_eq!(known(&answer), want, "{left_out}: {answer:?}");
    }
}

/// The path of main's class in its own build is that of a file of the tests' build, which the class path there has first.
#[test]
fn should_leave_a_test_s_name_likely_when_main_is_in_another_build() {
    // given: main's sources in the tests' build, or in one of their own
    let outer = || {
        let mut build = Build::plain();
        build.more = |m| m.compiles[0].roots = Box::new([place("p"), place("m/src/main/java")]);
        build
    };
    let of_its_own = Build {
        dir: "m/src/main/java",
        modules: Vec::new(),
        ..Build::plain()
    };
    for (what, builds, want) in [
        ("one build", vec![outer()], Known::Proved),
        ("two builds", vec![outer(), of_its_own], Known::Likely),
    ] {
        let mut world = world(&[(MAIN_FILE, T), (TEST_FILE, TEST)]);
        let used = last(&world, TEST_FILE, " T t").saturating_sub(2);
        world.source_sets = sets(&builds);

        // when
        let answer = world.def(TEST_FILE, used, &cache());

        // then
        assert_eq!(known(&answer), want, "{what}: {answer:?}");
    }
}

#[test]
fn should_leave_a_test_s_name_likely_when_a_file_that_is_not_read_may_be_in_the_package_of_an_import()
 {
    // given: a file beside the package `q`, in another language or unread, and what the test imports
    // One that is seen to declare the name anywhere leaves nothing to prove, imported or not.
    let cases: [(&str, &[u8], Known); 3] = [
        ("k/src/main/kotlin/q/K.kt", UNREADABLE, Known::Likely),
        ("k/src/main/java/q/X.java", UNREADABLE, Known::Likely),
        (
            "k/src/main/kotlin/q/K.kt",
            b"package q\nclass K\n",
            Known::Proved,
        ),
    ];
    for (path, text, importing) in cases {
        for (import, want) in [("", Known::Proved), ("import q.*;", importing)] {
            let test = format!("package p;\n{import}\nclass U {{ T t; }}\n");
            let written = [
                (MAIN_FILE, T.as_bytes()),
                (TEST_FILE, test.as_bytes()),
                (
                    "k/src/main/java/q/Q.java",
                    b"package q;\npublic class Q {}\n",
                ),
                (path, text),
            ];
            let files = written.map(|(path, text)| (path.to_owned(), text.to_vec()));
            let mut world = World::new(files.into());
            let used = last(&world, TEST_FILE, " T t").saturating_sub(2);
            world.source_sets = sets(&[Build::plain()]);

            // when
            let answer = world.def(TEST_FILE, used, &cache());

            // then
            let text = String::from_utf8_lossy(text);
            assert_eq!(known(&answer), want, "{path} {text} `{import}`: {answer:?}");
        }
    }
}

/// No model names Gradle's own API, and a module that is a plugin has it on its class path.
#[test]
fn should_leave_a_test_s_name_likely_when_gradle_s_own_api_may_have_the_class() {
    for (package, want) in [("org.other", Known::Proved), ("org.slf4j", Known::Likely)] {
        // given
        let dir = package.replace('.', "/");
        let [main, test] = ["main", "test"].map(|set| format!("m/src/{set}/java/{dir}"));
        let (main, test) = (format!("{main}/T.java"), format!("{test}/U.java"));
        let of_main = format!("package {package};\npublic class T {{}}\n");
        let of_test = format!("package {package};\nclass U {{ T t; }}\n");
        let mut world = world(&[(&*main, &*of_main), (&*test, &*of_test)]);
        let used = last(&world, &test, " T t").saturating_sub(2);
        world.source_sets = sets(&[Build::plain()]);

        // when
        let answer = world.def(&test, used, &cache());

        // then
        assert_eq!(known(&answer), want, "{package}: {answer:?}");
    }
}

/// `com.made:lib:1.+` on a class path.
fn changing() -> Reason {
    Reason {
        why: NoClaim::Changing,
        of: Box::new(["com.made:lib:1.+".into()]),
    }
}

#[test]
fn should_leave_a_test_s_name_likely_when_an_import_on_demand_may_offer_it() {
    // given: what a test imports, and the name of main's class that it uses
    let cases = [
        ("import q.*;", "T", Known::Proved),
        ("import q.*;", "Q", Known::Likely),
        ("import q.Q.*;", "T", Known::Proved),
        ("import q.Q.*;", "In", Known::Likely),
        ("import static q.Q.*;", "T", Known::Proved),
        ("import static q.Q.*;", "In", Known::Likely),
        ("import static q.Q.f;", "In", Known::Proved),
        ("import static lib.Out.*;", "T", Known::Likely),
        ("import java.util.*;", "T", Known::Proved),
        ("import java.util.*;", "List", Known::Likely),
        ("import java.util.Map;", "List", Known::Proved),
        ("import javax.sql.*;", "T", Known::Likely),
        ("import lib.*;", "T", Known::Likely),
        ("import module java.base;", "T", Known::Likely),
        ("", "Record", Known::Likely),
        ("", "Entry", Known::Proved),
    ];
    let q = "package q;\npublic class Q { public static class In {} public static int f; }\n";
    for (import, name, want) in cases {
        let main = format!("package p;\npublic class {name} {{}}\n");
        let test = format!("package p;\n{import}\nclass U {{ {name} t; }}\n");
        let main_file = format!("m/src/main/java/p/{name}.java");
        let mut world = world(&[
            (&*main_file, &*main),
            (TEST_FILE, &*test),
            ("k/src/main/java/q/Q.java", q),
        ]);
        let used = last(&world, TEST_FILE, &format!(" {name} t")).saturating_sub(2);
        world.source_sets = sets(&[Build::plain()]);

        // when
        let answer = world.def(TEST_FILE, used, &cache());

        // then
        assert_eq!(known(&answer), want, "`{import}` {name}: {answer:?}");
    }
}

#[test]
fn should_leave_a_test_s_name_likely_when_a_jar_has_the_class_or_was_not_read() {
    // given: what the JAR of the test's class path has, and another in the cache
    let (own, in_p, in_q) = (
        text(&[class("lib/Out.class", "lib/Out")]),
        text(&[class("p/T.class", "p/T")]),
        text(&[class("q/T.class", "q/T")]),
    );
    let (own, in_p, in_q) = (own.as_bytes(), in_p.as_bytes(), in_q.as_bytes());
    let cases: [(&str, Jars<'_>, Known, Known); 6] = [
        (
            "neither has it",
            &[(ON_THE_PATH, own), (CACHED, own)],
            Known::Proved,
            Known::Proved,
        ),
        (
            "the one on the class path has it",
            &[(ON_THE_PATH, in_p)],
            Known::Likely,
            Known::Likely,
        ),
        (
            "the other has it",
            &[(ON_THE_PATH, own), (CACHED, in_p)],
            Known::Likely,
            Known::Likely,
        ),
        (
            "the one on the class path is no JAR",
            &[(ON_THE_PATH, b"none")],
            Known::Likely,
            Known::Likely,
        ),
        (
            "it is not there",
            &[(CACHED, own)],
            Known::Likely,
            Known::Likely,
        ),
        (
            "one has the name in a package that is imported",
            &[(ON_THE_PATH, in_q)],
            Known::Proved,
            Known::Likely,
        ),
    ];
    for (what, jars, plain, importing) in cases {
        for (import, want) in [("", plain), ("import q.*;", importing)] {
            let test = format!("package p;\n{import}\nclass U {{ T t; }}\n");
            let q = "package q;\npublic class Q {}\n";
            let mut world = world(&[
                (MAIN_FILE, T),
                (TEST_FILE, &*test),
                ("k/src/main/java/q/Q.java", q),
            ]);
            let used = last(&world, TEST_FILE, " T t").saturating_sub(2);
            world.source_sets = sets(&[Build::plain()]);

            // when
            let answer = world.def(TEST_FILE, used, &holding(jars));

            // then
            assert_eq!(known(&answer), want, "{what} `{import}`: {answer:?}");
        }
    }
}

#[test]
fn should_leave_a_test_s_name_likely_when_a_source_set_s_output_is_a_jar_that_has_the_class_or_was_not_read()
 {
    // given: such a JAR behind main's output on the test's class path, which `javac` would ask first
    let texts = [
        text(&[class("lib/Out.class", "lib/Out")]),
        text(&[class("p/T.class", "p/T")]),
    ];
    let [none, has] = texts.each_ref().map(String::as_bytes);
    let cases: [(&str, Option<&[u8]>, Known); 4] = [
        ("it has other classes", Some(none), Known::Proved),
        ("it has the class", Some(has), Known::Likely),
        ("it is no JAR", Some(b"none"), Known::Likely),
        ("it is not there", None, Known::Likely),
    ];
    for (what, jar, want) in cases {
        let mut build = Build::of(&[":m:main", ":k:main", "lib"]);
        build.more = |m| {
            m.entries[1].place = place("/cache/k.jar");
            m.entries[1].jar = Some(JAR);
            m.entries[1].absent = false;
        };
        let mut world = world(&[(MAIN_FILE, T), (TEST_FILE, TEST)]);
        let used = last(&world, TEST_FILE, " T t").saturating_sub(2);
        world.source_sets = sets(&[build]);
        let jars: Vec<_> = [(ON_THE_PATH, none)]
            .into_iter()
            .chain(jar.map(|jar| (OF_A_MODULE, jar)))
            .collect();

        // when
        let answer = world.def(TEST_FILE, used, &holding(&jars));

        // then
        assert_eq!(known(&answer), want, "{what}: {answer:?}");
    }
}

/// `m` and `k`, each with a class, a test's subclass and use of it, and a test of `n` below the test of `m`.
const MODULES: [(&str, &str); 6] = [
    (
        MAIN_FILE,
        "package p;\npublic class T { public void go() {} }\n",
    ),
    (
        TEST_FILE,
        "package p;\npublic class U extends T { public void go() {} }\nclass W { T t; }\n",
    ),
    (
        "k/src/main/java/q/T.java",
        "package q;\npublic class T { public void go() {} }\n",
    ),
    (
        "k/src/test/java/q/U.java",
        "package q;\npublic class U extends T { public void go() {} }\nclass W { T t; }\n",
    ),
    (
        "n/src/test/java/r/V.java",
        "package r;\nimport p.U;\nclass V extends U { public void go() {} }\n",
    ),
    ("n/src/main/java/r/N.java", "package r;\nclass N {}\n"),
];

#[test]
fn should_confirm_each_source_set_alone_when_the_build_bears_out_one_and_not_another() {
    // given: `m`'s tests confirmed; of `k`'s nothing is known, or they are compiled against something else
    let of_k = |class_path: Vec<&'static str>, refused| {
        let mut build = Build::plain();
        let module = ("k", vec!["k/src/test/java"], class_path, refused);
        build.modules.push(module);
        vec![build]
    };
    for (what, builds, of_k) in [
        ("unknown", of_k(vec![":k:main"], true), Known::Likely),
        ("contradicted", of_k(vec!["lib"], false), Known::No),
    ] {
        let mut world = world(&MODULES);
        for (module, want) in [("m", Known::Proved), ("k", of_k)] {
            let package = if module == "m" { "p" } else { "q" };
            let main = format!("{module}/src/main/java/{package}/T.java");
            let test = format!("{module}/src/test/java/{package}/U.java");
            let used = last(&world, &test, " T t").saturating_sub(2);
            let (class, method) = (last(&world, &main, "class T"), last(&world, &main, "go"));
            let mut lists = |sets: Option<SourceSets>| {
                world.source_sets = sets;
                [
                    world.refs(&main, class, &cache()),
                    world.refs(&main, method, &cache()),
                    world.impls(&main, class, &cache()),
                    world.impls(&main, method, &cache()),
                    world.refs(&test, used, &cache()),
                    world.impls(&test, used, &cache()),
                ]
            };

            // when: a definition, the uses and what is below, with the build's word and without
            let without = lists(None);
            let with = lists(sets(&builds));
            let definition = world.def(&test, used, &cache());

            // then: by its own source set alone
            assert_eq!(known(&definition), want, "{what} {module}");
            let [uses, _, below, ..] = &with;
            let in_test = |hits: &[Location]| {
                hits.iter()
                    .filter(|at| at.uri.path().ends_with(&test))
                    .count()
            };
            let proved = [in_test(uses.exact()), in_test(below.exact())];
            let all = usize::from(want == Known::Proved);
            assert_eq!(proved, [2 * all, all], "{what} {module}: {with:?}");
            // and a list has the same places, and is complete only where it was
            for (with, without) in with.iter().zip(&without) {
                assert!(!with.complete() || without.complete(), "{what} {module}");
                if want == Known::Proved {
                    assert_eq!(places(with), places(without), "{what} {module}");
                }
            }
            for at in 0..4 {
                assert_eq!(places(&with[at]), places(&without[at]), "{what} {module}");
            }
        }
    }
}

#[test]
fn should_prove_a_subtype_in_another_module_s_tests_only_when_each_step_is_known() {
    // given: a test of `n` below the test of `m` that is below `m`'s class: the first step by an import, the second by the layout
    let of_two = MODULES.iter().filter(|(path, _)| !path.starts_with("k/"));
    let mut world = world(of_two);
    let class = last(&world, MAIN_FILE, "class T");
    let mut below = |sets: Option<SourceSets>| {
        world.source_sets = sets;
        let list = world.impls(MAIN_FILE, class, &cache());
        (list.exact().len(), list.possible().len())
    };

    // when
    let without = below(None);
    let with = below(sets(&[Build::plain()]));

    // then
    assert_eq!((without, with), ((0, 2), (2, 0)));
}
