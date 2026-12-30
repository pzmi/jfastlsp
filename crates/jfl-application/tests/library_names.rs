//! The table of the cached JARs' names, over the fakes of its two ports (PROJ-11).

use std::collections::BTreeSet;

use given::{read, root};
use jfl_application::MTime;
use jfl_application::library_files::{LibraryCaps, LibraryFiles};
use jfl_application::library_names::{
    Copy, Held, LibraryCounts, LibraryMember, LibraryNames, LibraryReader, RunCaps, Wanted,
};
use jfl_testkit::contracts::library_indexer::{ClassFile, Member};
use jfl_testkit::exec::{InlinePool, block_on};
use jfl_testkit::fakes::library_files::MemoryLibraryFiles;
use jfl_testkit::fakes::library_indexer::{TextIndexer, aar, text};

/// A class of `lib` with one method.
const fn of(
    entry: &'static str,
    name: &'static str,
    supertypes: &'static [&'static str],
    methods: &'static [Member],
) -> ClassFile {
    ClassFile {
        entry,
        name,
        supertypes,
        fields: &[],
        methods,
        types: &[],
    }
}

const fn method(name: &'static str) -> Member {
    Member {
        name,
        private: false,
    }
}

const OLD: ClassFile = of("lib/A.class", "lib/A", &["up/B"], &[method("old")]);
const NEW: ClassFile = of("lib/A.class", "lib/A", &["up/B"], &[method("new")]);
const UP: ClassFile = of("up/B.class", "up/B", &["java/lang/Object"], &[method("up")]);
const OWN: &[Member] = &[method("own")];
const CHECK: &[Member] = &[method("check")];
const APART: ClassFile = of("lib/C.class", "lib/C", &["java/lang/Object"], &[]);

/// Puts something into a cache.
type Put<'a> = &'a dyn Fn(&MemoryLibraryFiles);

fn wanted(names: &[&str]) -> BTreeSet<Box<str>> {
    names.iter().map(|&name| name.into()).collect()
}

/// Which of `names` are known to be methods of `of` or of what is above it, then which are not known.
fn methods<'n>(table: &LibraryNames, of: &str, names: &[&'n str]) -> [Vec<&'n str>; 2] {
    [Held::Has, Held::Unknown].map(|held| {
        let is = |name: &&&str| table.held(of, LibraryMember::Method, name) == held;
        names.iter().filter(is).copied().collect()
    })
}

/// [`ClassFile`]'s texts, for as many as a test makes.
fn leaked(names: Vec<String>) -> &'static [&'static str] {
    let names = names.into_iter().map(|name| &*name.leak());
    names.collect::<Vec<&'static str>>().leak()
}

#[cfg(test)]
mod given {
    use super::{
        InlinePool, LibraryFiles, LibraryNames, LibraryReader, MemoryLibraryFiles, RunCaps,
        TextIndexer, Wanted,
    };
    use super::{block_on, wanted};
    use jfl_domain::FileUri;

    pub(crate) fn root(name: &str) -> FileUri {
        FileUri::from_path(name).unwrap()
    }

    pub(crate) fn read(files: MemoryLibraryFiles, caps: RunCaps, asked: &[&str]) -> LibraryNames {
        let roots = vec![root("/gone"), root("/cache"), root("/other")];
        let mut reader = LibraryReader::new(files, TextIndexer, roots).with_caps(caps);
        block_on(reader.read(&InlinePool, wanted(asked))).unwrap()
    }

    /// What the JARs of `files` say of the classes of the packages `asked`, by `reader`'s next run.
    pub(crate) fn copies<F: LibraryFiles>(
        reader: &mut LibraryReader<F, TextIndexer>,
        asked: &[&str],
    ) -> LibraryNames {
        let wanted = Wanted {
            packages: wanted(asked),
            ..Wanted::default()
        };
        block_on(reader.read(&InlinePool, wanted)).unwrap()
    }
}

#[test]
fn should_say_what_is_above_a_type_when_a_type_is_asked_for() {
    // given: two versions in one cache, what they extend in another, and a cache that is not there
    let files = MemoryLibraryFiles::default();
    files.write(&root("/cache"), "a/1/a.jar", text(&[OLD, APART]).as_bytes());
    files.write(&root("/cache"), "a/2/a.jar", text(&[NEW]).as_bytes());
    files.write(&root("/other"), "b.jar", text(&[UP]).as_bytes());
    // when
    let names = read(files, RunCaps::default(), &["lib/A", "lib/None"]);
    // then: the names of both versions and of the type above, and nothing of a type that was not asked for
    let all = ["old", "new", "up", "none"];
    assert_eq!(
        methods(&names, "lib/A", &all),
        [vec!["old", "new", "up"], vec![]]
    );
    assert_eq!(names.held("lib/A", LibraryMember::Field, "up"), Held::Lacks);
    for unknown in ["lib/C", "lib/None", "up/B"] {
        assert_eq!(methods(&names, unknown, &all), [vec![], all.to_vec()]);
    }
    let counts = LibraryCounts {
        jars: 3,
        types: 2,
        whole_types: 1,
        ..LibraryCounts::default()
    };
    assert_eq!(names.counts(), counts);
}

#[test]
fn should_know_no_type_whole_when_a_jar_may_be_anywhere() {
    // given: a cache with a sound JAR, and one thing beside it that is not read
    let beside: [(&str, Put); 2] = [
        ("a JAR that is none", &|files| {
            files.write(&root("/cache"), "x.jar", b"none");
        }),
        ("a link", &|files| files.link(&root("/cache"), "x.jar")),
    ];
    for (what, put) in beside {
        let files = MemoryLibraryFiles::default();
        files.write(&root("/cache"), "a.jar", text(&[NEW, UP]).as_bytes());
        put(&files);
        // when
        let names = read(files, RunCaps::default(), &["lib/A"]);
        // then: what was read still counts
        let said = methods(&names, "lib/A", &["new", "none"]);
        assert_eq!(said, [vec!["new"], vec!["none"]], "{what}");
        assert_eq!(names.counts().whole_types, 0, "{what}");
    }
}

#[test]
fn should_know_no_type_whole_and_say_that_it_was_cut_when_a_cache_is_not_listed_to_its_end() {
    // given: a sound JAR, and one in a directory deeper than a listing goes, in that cache or in the one after it
    let deep = format!("{}x.jar", "d/".repeat(LibraryCaps::default().depth + 1));
    for (of, cut) in [
        (None, false),
        (Some("/cache"), true),
        (Some("/other"), true),
    ] {
        let files = MemoryLibraryFiles::default();
        files.write(&root("/cache"), "a.jar", text(&[NEW, UP]).as_bytes());
        files.write(&root("/other"), "b.jar", text(&[APART]).as_bytes());
        if let Some(of) = of {
            files.write(&root(of), &deep, text(&[OLD]).as_bytes());
        }
        // when
        let counts = read(files, RunCaps::default(), &["lib/A"]).counts();
        // then
        let said = (counts.cut, counts.whole_types, counts.passed_over);
        assert_eq!(said, (cut, usize::from(!cut), 0), "{of:?}");
    }
}

#[test]
fn should_lose_only_the_types_of_a_jar_when_the_jar_is_over_its_share() {
    // given: a JAR with a version of `lib.A` and many names, and sound ones; `evil` stands before them all
    let names: Vec<String> = (0..500)
        .map(|n| format!("up/{}{n}", "n".repeat(100)))
        .collect();
    let evil = ClassFile {
        supertypes: leaked(names),
        ..OLD
    };
    let other = of("own/D.class", "own/D", &["java/lang/Object"], OWN);
    let caps = [
        RunCaps {
            names_of_jar: 20_000,
            ..RunCaps::default()
        },
        RunCaps {
            bytes_of_jar: 20_000,
            ..RunCaps::default()
        },
    ];
    for caps in caps {
        let files = MemoryLibraryFiles::default();
        files.write(&root("/cache"), "a-evil.jar", text(&[evil]).as_bytes());
        files.write(&root("/cache"), "b.jar", text(&[NEW, UP]).as_bytes());
        files.write(&root("/cache"), "c.jar", text(&[other]).as_bytes());
        // when
        let names = read(files, caps, &["lib/A", "own/D"]);
        // then: `lib.A` has the names of the version that was read, and may have more
        let all = ["own", "new", "old", "up"];
        assert_eq!(
            methods(&names, "lib/A", &all),
            [vec!["new", "up"], vec!["own", "old"]]
        );
        let counts = names.counts();
        assert_eq!((counts.unread_jars, counts.cut), (1, false), "{caps:?}");
        // the other type is known whole where the JAR's packages were read
        let whole = caps.bytes_of_jar > 20_000;
        assert_eq!(counts.whole_types, usize::from(whole), "{caps:?}");
        let own = methods(&names, "own/D", &all);
        assert_eq!(own[0], ["own"]);
        assert_eq!(own[1].is_empty(), whole, "{caps:?}");
    }
}

#[test]
fn should_read_the_rest_when_a_run_follows_one_that_was_over_its_caps() {
    // given: more names than a run may keep, all of them of a type that nothing asks for later
    let names: Vec<String> = (0..500)
        .map(|n| format!("up/{}{n}", "n".repeat(100)))
        .collect();
    let evil = of("evil/A.class", "evil/A", leaked(names), &[]);
    let files = MemoryLibraryFiles::default();
    files.write(&root("/cache"), "a.jar", text(&[evil]).as_bytes());
    files.write(&root("/cache"), "b.jar", text(&[NEW, UP]).as_bytes());
    let caps = RunCaps {
        names: 84_000,
        ..RunCaps::default()
    };
    let mut reader = LibraryReader::new(files, TextIndexer, vec![root("/cache")]).with_caps(caps);
    let mut run = |asked: &[&str]| block_on(reader.read(&InlinePool, wanted(asked)));
    // when
    let both = run(&["evil/A", "lib/A"]).unwrap();
    let one = run(&["lib/A"]).unwrap();
    // then: the first costs that type alone, and the second is not cut by what the first kept
    assert!(
        both.counts().cut && both.counts().whole_types == 1,
        "{:?}",
        both.counts()
    );
    assert_eq!((one.counts().cut, one.counts().whole_types), (false, 1));
    assert_eq!(methods(&one, "lib/A", &["new", "up"])[0], ["new", "up"]);
}

#[test]
fn should_keep_places_for_the_others_when_one_jar_names_too_many_supertypes() {
    // given: a type with more supertypes than all may be asked for, by name before the other's parent
    let many: Vec<String> = (0..50).map(|n| format!("evil/T{n}")).collect();
    let evil = of("evil/A.class", "evil/A", leaked(many), CHECK);
    let files = MemoryLibraryFiles::default();
    files.write(&root("/cache"), "a.jar", text(&[evil]).as_bytes());
    files.write(&root("/cache"), "b.jar", text(&[NEW, UP]).as_bytes());
    let caps = RunCaps {
        types: 20,
        types_of_jar: 10,
        ..RunCaps::default()
    };
    // when
    let names = read(files, caps, &["evil/A", "lib/A"]);
    // then: what the first has is still known, what is above it is not, and the other is known whole
    let of_evil = ["check", "none"].map(|name| names.held("evil/A", LibraryMember::Method, name));
    assert_eq!(of_evil, [Held::Has, Held::Unknown]);
    assert_eq!(methods(&names, "lib/A", &["new", "up"])[0], ["new", "up"]);
    let counts = names.counts();
    assert_eq!(
        (counts.unread_jars, counts.whole_types, counts.cut),
        (1, 1, false)
    );
}

#[test]
fn should_stop_and_say_so_when_a_run_is_over_a_cap() {
    // given: each cap a little under what the two types take; the last is reached in the last round, by the second version
    let capped = [
        RunCaps {
            types: 1,
            ..RunCaps::default()
        },
        RunCaps {
            depth: 0,
            ..RunCaps::default()
        },
        RunCaps {
            names: 900,
            ..RunCaps::default()
        },
        RunCaps {
            bytes: 100,
            ..RunCaps::default()
        },
        RunCaps {
            steps: 3,
            ..RunCaps::default()
        },
        RunCaps {
            steps_of_type: 3,
            ..RunCaps::default()
        },
        RunCaps {
            names: 2_800,
            ..RunCaps::default()
        },
    ];
    for caps in capped {
        let files = MemoryLibraryFiles::default();
        files.write(&root("/cache"), "a.jar", text(&[NEW, UP]).as_bytes());
        files.write(&root("/other"), "b.jar", text(&[UP]).as_bytes());
        // when
        let names = read(files, caps, &["lib/A"]);
        // then
        assert!(names.counts().cut, "{caps:?}: {:?}", names.counts());
        assert_eq!(names.counts().whole_types, 0, "{caps:?}");
        assert_eq!(
            names.held("lib/A", LibraryMember::Method, "none"),
            Held::Unknown,
            "{caps:?}"
        );
    }
}

#[test]
fn should_walk_no_further_than_a_type_may_when_each_type_is_below_all() {
    // given: 200 types with all of them as supertypes, 40,000 in all, and one that is as others are
    let all: Vec<String> = (0..200).map(|n| format!("evil/T{n}")).collect();
    let all = leaked(all);
    let evil: Vec<ClassFile> = all
        .iter()
        .map(|&name| of(format!("{name}.class").leak(), name, all, CHECK))
        .collect();
    let files = MemoryLibraryFiles::default();
    files.write(&root("/cache"), "a.jar", text(&evil).as_bytes());
    files.write(&root("/cache"), "b.jar", text(&[NEW, UP]).as_bytes());
    let caps = RunCaps {
        steps_of_type: 10_000,
        ..RunCaps::default()
    };
    // when
    let names = read(files, caps, &["evil/T0", "lib/A"]);
    // then: it is not known, and the other is
    assert_eq!(
        names.held("evil/T0", LibraryMember::Method, "check"),
        Held::Unknown
    );
    assert_eq!(
        methods(&names, "lib/A", &["new", "none"]),
        [vec!["new"], vec![]]
    );
    let counts = names.counts();
    assert_eq!(
        (counts.types, counts.whole_types, counts.cut),
        (202, 1, true)
    );
}

#[test]
fn should_end_when_library_types_are_above_one_another() {
    // given
    let round = of("up/B.class", "up/B", &["lib/A"], &[]);
    let files = MemoryLibraryFiles::default();
    files.write(&root("/cache"), "a.jar", text(&[NEW, round]).as_bytes());
    // when
    let names = read(files, RunCaps::default(), &["lib/A"]);
    // then
    let counts = names.counts();
    assert_eq!(
        (counts.types, counts.whole_types, counts.cut),
        (2, 1, false)
    );
}

#[test]
fn should_read_again_only_what_changed_when_a_run_follows_another() {
    // given: a run over two JARs
    let files = std::sync::Arc::new(MemoryLibraryFiles::default());
    let cache = root("/cache");
    files.write(&cache, "a.jar", text(&[OLD]).as_bytes());
    files.write(&cache, "b.jar", text(&[UP]).as_bytes());
    let opened = opened::Opened::new(std::sync::Arc::clone(&files));
    let counted = opened.clone();
    let mut reader = LibraryReader::new(opened, TextIndexer, vec![cache.clone()]);
    let mut run = || {
        let names = block_on(reader.read(&InlinePool, wanted(&["lib/A"]))).unwrap();
        let [has, _] = methods(&names, "lib/A", &["old", "new"]);
        (has, names.counts().jars, counted.take())
    };
    let first = run();
    // when: nothing changed; one JAR has another version's bytes; one is gone
    let same = run();
    files.write(&cache, "a.jar", text(&[OLD, NEW, APART]).as_bytes());
    let changed = run();
    files.remove(&cache, "a.jar");
    let gone = run();
    // then: each JAR is opened for its packages and again for its types
    assert_eq!(first, (vec!["old"], 2, 4));
    assert_eq!(same, (vec!["old"], 2, 0));
    assert_eq!(changed, (vec!["old", "new"], 2, 2));
    assert_eq!(gone, (vec![], 1, 0));
}

#[cfg(test)]
mod opened {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    use jfl_application::SourceTreeError;
    use jfl_application::library_files::{LibraryCaps, LibraryFiles, LibraryListing};
    use jfl_domain::{FileUri, RelPath};
    use jfl_testkit::fakes::library_files::{MemoryFile, MemoryLibraryFiles};

    /// Counts how often a JAR is opened.
    #[derive(Clone)]
    pub(crate) struct Opened {
        files: Arc<MemoryLibraryFiles>,
        times: Arc<AtomicUsize>,
    }

    impl Opened {
        pub(crate) fn new(files: Arc<MemoryLibraryFiles>) -> Self {
            Self {
                files,
                times: Arc::default(),
            }
        }

        /// How often since the last call.
        pub(crate) fn take(&self) -> usize {
            self.times.swap(0, Ordering::Relaxed)
        }
    }

    impl LibraryFiles for Opened {
        type File = MemoryFile;

        async fn list(
            &self,
            root: &FileUri,
            caps: LibraryCaps,
        ) -> Result<LibraryListing, SourceTreeError> {
            self.files.list(root, caps).await
        }

        async fn open(
            &self,
            root: &FileUri,
            path: &RelPath,
        ) -> Result<MemoryFile, SourceTreeError> {
            self.times.fetch_add(1, Ordering::Relaxed);
            self.files.open(root, path).await
        }
    }
}

#[test]
fn should_tell_a_copy_from_none_and_from_not_known_when_a_class_is_asked_for() {
    // given: a JAR with two packages, a member type, and a class with the sign in its own name
    let member = of("lib/D$In.class", "lib/D$In", &["java/lang/Object"], &[]);
    let sign = of("lib/$S$1.class", "lib/$S$1", &["java/lang/Object"], &[]);
    let files = MemoryLibraryFiles::default();
    let jar = text(&[NEW, member, sign, UP]);
    files.write(&root("/cache"), "a.jar", jar.as_bytes());
    let mut reader = LibraryReader::new(files, TextIndexer, vec![root("/cache")]);
    // when
    let names = given::copies(&mut reader, &["lib", "none"]);
    // then
    let cases = [
        ("lib", "A", Copy::There),
        ("lib", "D", Copy::There),
        ("lib", "$S", Copy::There),
        ("lib", "In", Copy::None),
        ("none", "A", Copy::None),
        // no JAR has the package, though nobody asked
        ("other", "A", Copy::None),
        // one has it
        ("up", "None", Copy::Unknown),
    ];
    for (package, top, want) in cases {
        assert_eq!(names.copy_of(package, top), want, "{package} {top}");
    }
    let awaited = LibraryNames::awaited();
    assert_eq!(awaited.copy_of("none", "A"), Copy::Awaited);
    assert!(!awaited.has_no_class() && LibraryNames::default().has_no_class());
}

#[test]
fn should_say_which_file_was_read_when_a_jar_is_asked_for_by_name() {
    // given: a JAR of a cache, one that is in none, one of the cache that no listing gives, one that is no JAR, and none at all
    let files = MemoryLibraryFiles::default();
    let class = text(&[APART]);
    let named = [
        "/cache/a.jar",
        "/w/libs/b.jar",
        "/cache/c-sources.jar",
        "/w/d.jar",
        "/w/e.jar",
    ];
    for (dir, name) in [
        ("/cache", "a.jar"),
        ("/w/libs", "b.jar"),
        ("/cache", "c-sources.jar"),
    ] {
        files.write(&root(dir), name, class.as_bytes());
    }
    files.write(&root("/w"), "d.jar", b"none");
    files.write(&root("/w"), "f.jar", class.as_bytes());
    let mut reader = LibraryReader::new(files, TextIndexer, vec![root("/cache")]);
    let wanted = Wanted {
        packages: wanted(&["lib"]),
        jars: named.map(root).into(),
        ..Wanted::default()
    };
    // when: twice, for the second run knows what the first read
    for _ in 0..2 {
        let names = block_on(reader.read(&InlinePool, wanted.clone())).unwrap();
        // then: each is counted once, and has its class
        let read = named.map(|name| names.jar(&root(name)).is_some());
        assert_eq!(read, [true, true, true, false, false]);
        assert_eq!(names.jar(&root("/w/f.jar")), None);
        assert_eq!((names.counts().jars, names.counts().unread_jars), (4, 1));
        assert_eq!(names.copy_of("lib", "C"), Copy::There);
    }
}

#[test]
fn should_not_know_a_jar_when_it_was_written_as_the_run_began() {
    // given: a JAR written at ten seconds
    let files = MemoryLibraryFiles::default();
    let at = |secs| MTime { secs, nanos: 0 };
    files.write(&root("/cache"), "a.jar", b"x");
    files.write_over(&root("/cache"), "a.jar", text(&[APART]).as_bytes(), at(10));
    let mut reader = LibraryReader::new(files, TextIndexer, vec![root("/cache")]);
    let wanted = Wanted {
        jars: [root("/cache/a.jar")].into(),
        ..Wanted::default()
    };
    let names = block_on(reader.read(&InlinePool, wanted)).unwrap();
    // when: the run began before that, a second after it, and long after
    let known = [5, 11, 20].map(|began| {
        let (names, again) = names.clone().settled(at(began));
        (names.jar(&root("/cache/a.jar")).is_some(), again)
    });
    // then
    assert_eq!(known, [(false, false), (false, true), (true, false)]);
}

#[test]
fn should_follow_the_jars_when_a_class_comes_or_goes_between_two_runs() {
    // given: one reader, which keeps what it read of a JAR that did not change
    let files = std::sync::Arc::new(MemoryLibraryFiles::default());
    files.write(&root("/cache"), "a.jar", text(&[APART]).as_bytes());
    let opened = opened::Opened::new(std::sync::Arc::clone(&files));
    let counted = opened.clone();
    let mut reader = LibraryReader::new(opened, TextIndexer, vec![root("/cache")]);
    let (mut got, mut times) = (Vec::new(), Vec::new());
    // when: asked for another package first; then a second JAR comes, and goes
    for step in 0..4 {
        match step {
            2 => files.write(&root("/cache"), "b.jar", text(&[NEW]).as_bytes()),
            3 => files.remove(&root("/cache"), "b.jar"),
            _ => {}
        }
        let asked: &[&str] = if step == 0 { &["up"] } else { &["lib"] };
        let names = given::copies(&mut reader, asked);
        got.push([names.copy_of("lib", "A"), names.copy_of("lib", "C")]);
        times.push(counted.take());
    }
    // then
    let want = [
        [Copy::Unknown, Copy::Unknown],
        [Copy::None, Copy::There],
        [Copy::There, Copy::There],
        [Copy::None, Copy::There],
    ];
    assert_eq!(got, want);
    // and a JAR is opened for its packages, and once for the classes of each
    assert_eq!(times, [1, 1, 2, 0]);
}

#[test]
fn should_take_a_jar_as_having_the_class_when_the_jar_is_refused() {
    // given: a JAR that is over its share once its packages are known, and one of which nothing is known
    let files = std::sync::Arc::new(MemoryLibraryFiles::default());
    files.write(&root("/cache"), "a.jar", text(&[NEW]).as_bytes());
    let short = RunCaps {
        names_of_jar: 100,
        ..RunCaps::default()
    };
    let opened = opened::Opened::new(std::sync::Arc::clone(&files));
    let roots = vec![root("/cache")];
    let mut reader = LibraryReader::new(opened, TextIndexer, roots).with_caps(short);
    // when
    let one = given::copies(&mut reader, &["lib", "none"]);
    files.write(&root("/cache"), "b.jar", b"none");
    let two = given::copies(&mut reader, &["lib", "none"]);
    // then: the first may have a class of its own packages alone, and `status` counts both
    let of = |names: &LibraryNames| [names.copy_of("lib", "C"), names.copy_of("none", "A")];
    assert_eq!(of(&one), [Copy::Unknown, Copy::None]);
    assert_eq!(one.counts().unread_jars, 1);
    assert_eq!(of(&two), [Copy::Unknown, Copy::Unknown]);
    assert_eq!(two.counts().unread_jars, 2);
}

#[test]
fn should_read_the_jars_inside_when_a_library_is_an_android_archive() {
    // given: one with two JARs, of which the second has another version of a type of the first; then one that is broken
    let files = std::sync::Arc::new(MemoryLibraryFiles::default());
    let inside = [&[OLD, APART][..], &[NEW, UP]].map(text);
    // and a class of its own, as javac reads one
    let entries = [
        ("classes.jar", &*inside[0]),
        ("libs/a.jar", &*inside[1]),
        ("own/T.class", ""),
    ];
    let entries = entries.map(|(name, jar)| (name, jar.as_bytes()));
    files.write(&root("/cache"), "a.aar", &aar(&entries));
    let opened = opened::Opened::new(std::sync::Arc::clone(&files));
    let mut reader = LibraryReader::new(opened, TextIndexer, vec![root("/cache")]);
    let mut run = || {
        let wanted = Wanted {
            types: wanted(&["lib/A"]),
            packages: wanted(&["lib", "none", "own"]),
            ..Wanted::default()
        };
        block_on(reader.read(&InlinePool, wanted)).unwrap()
    };
    // when
    let sound = run();
    files.write(&root("/cache"), "b.aar", &aar(&[("classes.jar", b"none")]));
    let broken = run();
    // then: the classes of both, and the names of all versions
    let of = |names: &LibraryNames| {
        let tops = [
            ("lib", "A"),
            ("lib", "C"),
            ("own", "T"),
            ("lib", "D"),
            ("none", "A"),
        ];
        tops.map(|(package, top)| names.copy_of(package, top))
    };
    assert_eq!(
        of(&sound),
        [
            Copy::There,
            Copy::There,
            Copy::There,
            Copy::None,
            Copy::None
        ]
    );
    let all = ["old", "new", "up"];
    assert_eq!(methods(&sound, "lib/A", &all), [all.to_vec(), vec![]]);
    let counts = [sound, broken.clone()].map(|names| names.counts());
    let counts = counts.map(|c| (c.jars, c.unread_jars, c.unread_aars));
    assert_eq!(counts, [(1, 0, 0), (2, 1, 1)]);
    // and one that cannot be opened may have any class
    assert_eq!(
        of(&broken),
        [
            Copy::There,
            Copy::There,
            Copy::There,
            Copy::Unknown,
            Copy::Unknown
        ]
    );
}
