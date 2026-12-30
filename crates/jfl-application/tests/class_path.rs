//! The table of the class paths' JARs, over the fakes of its two ports (PROJ-03).

use std::collections::BTreeSet;
use std::sync::Arc;

use given::{Files, NEW, OLD, UP, While, jar, now, read, root, run_of, settled};
use jfl_application::MTime;
use jfl_application::class_path::{ClassPathNames, ClassPathReader, InJar, PathJar};
use jfl_application::library_indexer::{JarCaps, JarDigest};
use jfl_application::library_names::RunCaps;
use jfl_domain::RelPath;
use jfl_testkit::contracts::library_indexer::ClassFile;
use jfl_testkit::exec::{InlinePool, block_on};
use jfl_testkit::fakes::library_indexer::{TextIndexer, digests, text};

/// The methods of `name` in `jar`; what else is known of it as it is.
fn methods(table: &ClassPathNames, jar: &PathJar, name: &str) -> Result<Vec<String>, &'static str> {
    match table.of(jar, name) {
        InJar::Has(of) => Ok(of.methods.iter().map(ToString::to_string).collect()),
        InJar::Lacks => Err("lacks"),
        InJar::Unknown => Err("unknown"),
    }
}

#[cfg(test)]
mod given {
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::{Arc, Mutex};

    use jfl_application::class_path::{ClassPathNames, ClassPathReader, PathJar};
    use jfl_application::library_files::{LibraryCaps, LibraryFiles, LibraryListing, ReadAt};
    use jfl_application::library_names::RunCaps;
    use jfl_application::{FileStat, MTime, SourceTreeError};
    use jfl_domain::{FileUri, RelPath};
    use jfl_testkit::contracts::library_indexer::{ClassFile, Member};
    use jfl_testkit::exec::{InlinePool, block_on};
    use jfl_testkit::fakes::clock::FakeWallClock;
    use jfl_testkit::fakes::library_files::{MemoryFile, MemoryLibraryFiles};
    use jfl_testkit::fakes::library_indexer::{TextIndexer, digests, text};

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

    pub(crate) const OLD: ClassFile = of("lib/A.class", "lib/A", &["up/B"], &[method("old")]);
    pub(crate) const NEW: ClassFile = of("lib/A.class", "lib/A", &["up/B"], &[method("new")]);
    pub(crate) const UP: ClassFile =
        of("up/B.class", "up/B", &["java/lang/Object"], &[method("up")]);

    pub(crate) fn root(name: &str) -> FileUri {
        FileUri::from_path(name).unwrap()
    }

    /// A JAR of these class files at `path` below `/<root>`, as the model of a build that had it names it.
    pub(crate) fn jar(files: &MemoryLibraryFiles, at: (&str, &str), of: &[ClassFile]) -> PathJar {
        let bytes = text(of).into_bytes();
        files.write(&root(at.0), at.1, &bytes);
        PathJar {
            root: root(at.0),
            path: RelPath::new(at.1).unwrap(),
            digest: digests(&bytes)[0],
        }
    }

    pub(crate) fn read(
        files: &Arc<MemoryLibraryFiles>,
        caps: RunCaps,
        jars: &[PathJar],
    ) -> ClassPathNames {
        let files = Files::new(files);
        let mut reader = ClassPathReader::new(files, TextIndexer, settled()).with_caps(caps);
        let jars = jars.iter().cloned().collect();
        block_on(reader.read(&InlinePool, jars, ["lib/A".into()].into())).unwrap()
    }

    /// One run over `jar`, asking for `lib/A`.
    pub(crate) fn run_of(
        reader: &mut ClassPathReader<Files, TextIndexer, FakeWallClock>,
        jar: &PathJar,
    ) -> ClassPathNames {
        let jars = [jar.clone()].into();
        block_on(reader.read(&InlinePool, jars, ["lib/A".into()].into())).unwrap()
    }

    /// When the runs are, in seconds; the files of the fake are as old as time.
    const NOW: i64 = 1000;

    pub(crate) const fn now() -> MTime {
        MTime {
            secs: NOW,
            nanos: 0,
        }
    }

    pub(crate) fn settled() -> FakeWallClock {
        FakeWallClock::at(NOW)
    }

    /// What is done once to the JAR that is read.
    type Once = Arc<Mutex<Option<Box<dyn FnOnce() + Send>>>>;

    /// When a JAR is written over, with what, and which times it then has.
    #[derive(Clone, Copy)]
    pub(crate) struct While<'b> {
        /// In which opening of it, from 0.
        pub(crate) opened: usize,
        /// Before its stat is first asked for, or else before its bytes are.
        pub(crate) before_its_stat: bool,
        pub(crate) bytes: &'b [u8],
        pub(crate) at: MTime,
    }

    /// An open file that is written over while it is read.
    pub(crate) struct Open {
        file: MemoryFile,
        before_its_stat: Once,
        before_its_bytes: Once,
    }

    fn once(what: &Once) {
        if let Some(what) = what.lock().unwrap().take() {
            what();
        }
    }

    impl ReadAt for Open {
        fn size(&self) -> u64 {
            self.file.size()
        }

        fn stat(&self) -> Result<FileStat, SourceTreeError> {
            once(&self.before_its_stat);
            self.file.stat()
        }

        fn read_at(&self, to: &mut [u8], at: u64) -> Result<usize, SourceTreeError> {
            once(&self.before_its_bytes);
            self.file.read_at(to, at)
        }
    }

    /// Counts how often a JAR is opened, and writes it anew before one of those times, or over it in one.
    #[derive(Clone)]
    pub(crate) struct Files {
        files: Arc<MemoryLibraryFiles>,
        times: Arc<AtomicUsize>,
        written_before: usize,
        bytes: Arc<[u8]>,
        over: Option<(usize, bool, Arc<[u8]>, MTime)>,
    }

    impl Files {
        pub(crate) fn new(files: &Arc<MemoryLibraryFiles>) -> Self {
            Self::written(files, usize::MAX, &[])
        }

        pub(crate) fn written(files: &Arc<MemoryLibraryFiles>, at: usize, bytes: &[u8]) -> Self {
            Self {
                files: Arc::clone(files),
                times: Arc::default(),
                written_before: at,
                bytes: bytes.into(),
                over: None,
            }
        }

        pub(crate) fn written_over(files: &Arc<MemoryLibraryFiles>, when: While<'_>) -> Self {
            Self {
                over: Some((
                    when.opened,
                    when.before_its_stat,
                    when.bytes.into(),
                    when.at,
                )),
                ..Self::new(files)
            }
        }

        /// How often since the last call.
        pub(crate) fn take(&self) -> usize {
            self.times.swap(0, Ordering::Relaxed)
        }
    }

    impl LibraryFiles for Files {
        type File = Open;

        async fn list(
            &self,
            root: &FileUri,
            caps: LibraryCaps,
        ) -> Result<LibraryListing, SourceTreeError> {
            self.files.list(root, caps).await
        }

        async fn open(&self, root: &FileUri, path: &RelPath) -> Result<Open, SourceTreeError> {
            let opened = self.times.fetch_add(1, Ordering::Relaxed);
            if opened == self.written_before {
                self.files.write(root, path.as_str(), &self.bytes);
            }
            let mut out = Open {
                file: self.files.open(root, path).await?,
                before_its_stat: Once::default(),
                before_its_bytes: Once::default(),
            };
            if let Some((when, before_its_stat, bytes, at)) = &self.over
                && *when == opened
            {
                let (files, root, path) = (Arc::clone(&self.files), root.clone(), path.clone());
                let (bytes, at) = (Arc::clone(bytes), *at);
                let write = move || files.write_over(&root, path.as_str(), &bytes, at);
                let write: Once = Arc::new(Mutex::new(Some(Box::new(write))));
                if *before_its_stat {
                    out.before_its_stat = write;
                } else {
                    out.before_its_bytes = write;
                }
            }
            Ok(out)
        }
    }
}

#[test]
fn should_say_what_each_jar_has_when_two_have_the_same_type() {
    // given: two versions of a library, and what both extend in a third JAR
    let files = Arc::default();
    let old = jar(&files, ("/cache", "a/1/a.jar"), &[OLD]);
    let new = jar(&files, ("/cache", "a/2/a.jar"), &[NEW]);
    let up = jar(&files, ("/build", "libs/up.jar"), &[UP]);
    // when
    let table = read(
        &files,
        RunCaps::default(),
        &[old.clone(), new.clone(), up.clone()],
    );
    // then: each its own, the type above too; and nothing of a type that was not asked for in a package that the JAR has
    let said = |jar: &PathJar| ["lib/A", "up/B", "lib/C", "C"].map(|of| methods(&table, jar, of));
    let (lacks, unknown) = (Err("lacks"), Err("unknown"));
    let has = |name: &str| Ok(vec![name.to_owned()]);
    assert_eq!(
        said(&old),
        [has("old"), lacks.clone(), unknown.clone(), unknown.clone()]
    );
    assert_eq!(
        said(&new),
        [has("new"), lacks.clone(), unknown.clone(), unknown.clone()]
    );
    assert_eq!(said(&up), [lacks.clone(), has("up"), lacks, unknown]);
}

#[test]
fn should_say_only_what_was_read_when_a_name_is_not_to_be_found_in_a_jar() {
    // given: a JAR whose `lib.A` cannot be read, and names in a package that it lacks: as long as one may be, and longer
    let files = Arc::default();
    let broken = ClassFile {
        name: "lib/Other",
        ..OLD
    };
    let jar = jar(&files, ("/cache", "a.jar"), &[broken, UP]);
    let longest = JarCaps::default().name;
    let long = |len: usize| format!("no/{}", "n".repeat(len - "no/".len()));
    let mut reader = ClassPathReader::new(Files::new(&files), TextIndexer, settled());
    // when
    let wanted = ["lib/A", "lib/Z"].map(Into::into).into();
    let jars = BTreeSet::from([jar.clone()]);
    let table = block_on(reader.read(&InlinePool, jars, wanted)).unwrap();
    // then: only what is known not to be there is said to be missing
    let said = |name: &str| table.of(&jar, name);
    assert_eq!(said("lib/A"), InJar::Unknown);
    assert_eq!(said("lib/Z"), InJar::Lacks);
    assert_eq!(said(&long(longest)), InJar::Lacks);
    assert_eq!(said(&long(longest + 1)), InJar::Unknown);
}

#[test]
fn should_read_the_jar_with_the_digest_when_another_is_to_have_the_same() {
    // given: one digest for two places, and at one of them, first or last, another JAR
    for (path, wrong) in [("a.jar", "b.jar"), ("b.jar", "a.jar")] {
        let files = Arc::default();
        let right = jar(&files, ("/cache", path), &[OLD]);
        let wrong = PathJar {
            digest: right.digest,
            ..jar(&files, ("/cache", wrong), &[NEW])
        };
        // when
        let table = read(&files, RunCaps::default(), &[right.clone(), wrong.clone()]);
        // then
        let said = [&right, &wrong].map(|jar| methods(&table, jar, "lib/A"));
        assert_eq!(said, [Ok(vec!["old".to_owned()]), Err("unknown")], "{path}");
    }
}

#[test]
fn should_read_a_jar_once_when_two_views_have_it() {
    // given: two views with a JAR of the cache on their class paths, and each with its own copy of another
    let files = Arc::default();
    let cached = jar(&files, ("/cache", "a.jar"), &[NEW]);
    let mine = jar(&files, ("/one", "libs/up.jar"), &[UP]);
    let theirs = jar(&files, ("/two", "libs/up.jar"), &[UP]);
    let views = [[&cached, &mine], [&cached, &theirs]];
    let all: BTreeSet<PathJar> = views.into_iter().flatten().cloned().collect();
    let counted = Files::new(&files);
    let mut reader = ClassPathReader::new(counted.clone(), TextIndexer, settled());
    let mut run = || {
        let names = block_on(reader.read(&InlinePool, all.clone(), ["lib/A".into()].into()));
        (names.unwrap(), counted.take())
    };
    // when
    let (table, first) = run();
    let (again, second) = run();
    // then: each file is opened to be hashed, and each content once for its packages and once for its types
    assert_eq!((first, second), (3 + 2 + 2, 3));
    for table in [table, again] {
        for [a, up] in views {
            assert_eq!(methods(&table, a, "lib/A"), Ok(vec!["new".to_owned()]));
            assert_eq!(methods(&table, up, "up/B"), Ok(vec!["up".to_owned()]));
        }
        let shared = [&mine, &theirs].map(|jar| match table.of(jar, "up/B") {
            InJar::Has(of) => std::ptr::from_ref(of),
            _ => std::ptr::null(),
        });
        assert_eq!(shared[0], shared[1]);
    }
}

#[test]
fn should_know_nothing_of_a_jar_when_it_is_not_the_one_of_the_model() {
    // given: a sound JAR without the type, and one that cannot be used
    let many: Vec<ClassFile> = [OLD; 40].into();
    let digest_of = |bytes: &[u8]| digests(bytes)[1];
    let small = RunCaps {
        bytes_of_jar: 500,
        ..RunCaps::default()
    };
    let cases: [(&str, Option<Vec<u8>>, JarDigest, RunCaps); 4] = [
        ("missing", None, digest_of(b""), RunCaps::default()),
        (
            "of another digest",
            Some(text(&[UP]).into_bytes()),
            digest_of(text(&[OLD]).as_bytes()),
            RunCaps::default(),
        ),
        (
            "no JAR",
            Some(b"none".to_vec()),
            digest_of(b"none"),
            RunCaps::default(),
        ),
        (
            "over a cap",
            Some(text(&many).into_bytes()),
            digest_of(text(&many).as_bytes()),
            small,
        ),
    ];
    for (what, bytes, digest, caps) in cases {
        let files = Arc::default();
        let sound = jar(&files, ("/cache", "sound.jar"), &[UP]);
        if let Some(bytes) = bytes {
            files.write(&root("/cache"), "x.jar", &bytes);
        }
        let other = PathJar {
            path: RelPath::new("x.jar").unwrap(),
            digest,
            ..sound.clone()
        };
        // when
        let table = read(&files, caps, &[other.clone(), sound.clone()]);
        // then: it is not one without the type
        for name in ["lib/A", "up/B", "none/C"] {
            assert_eq!(table.of(&other, name), InJar::Unknown, "{what}: {name}");
        }
        assert_eq!(table.of(&sound, "lib/A"), InJar::Lacks, "{what}");
    }
}

#[test]
fn should_know_nothing_of_a_jar_when_it_was_written_since() {
    // given: a JAR that was read
    let files = Arc::default();
    let old = jar(&files, ("/cache", "a.jar"), &[OLD]);
    let mut reader = ClassPathReader::new(Files::new(&files), TextIndexer, settled());
    let mut run = |jar: &PathJar| {
        let jars = BTreeSet::from([jar.clone()]);
        block_on(reader.read(&InlinePool, jars, ["lib/A".into()].into())).unwrap()
    };
    let before = run(&old);
    // when: another version of the same length is written over it, and then a model names that one
    let new = jar(&files, ("/cache", "a.jar"), &[NEW]);
    let since = run(&old);
    let named = run(&new);
    // then
    assert_eq!(methods(&before, &old, "lib/A"), Ok(vec!["old".to_owned()]));
    assert_eq!(since.of(&old, "lib/A"), InJar::Unknown);
    assert_eq!(methods(&named, &new, "lib/A"), Ok(vec!["new".to_owned()]));
}

#[test]
fn should_know_nothing_of_a_jar_when_it_is_written_during_the_run() {
    // given: a JAR that is opened to be hashed, for its packages and for its types, and is written before one of the last two
    for opened in [1, 2] {
        let files = Arc::default();
        let old = jar(&files, ("/cache", "a.jar"), &[OLD]);
        let written = Files::written(&files, opened, text(&[NEW]).as_bytes());
        let mut reader = ClassPathReader::new(written, TextIndexer, settled());
        // when
        let jars = BTreeSet::from([old.clone()]);
        let table = block_on(reader.read(&InlinePool, jars, ["lib/A".into()].into())).unwrap();
        // then
        assert_eq!(table.of(&old, "lib/A"), InJar::Unknown, "{opened}");
    }
}

#[test]
fn should_know_nothing_of_a_jar_until_its_times_are_old_when_its_bytes_come_after_them() {
    // given: a write in place has moved the times and brought no byte yet, and brings them once the file was hashed
    let files = Arc::default();
    let old = jar(&files, ("/cache", "a.jar"), &[OLD]);
    let new = text(&[NEW]);
    files.write_over(&root("/cache"), "a.jar", text(&[OLD]).as_bytes(), now());
    let clock = settled();
    let mut reader = ClassPathReader::new(
        Files::written_over(
            &files,
            While {
                opened: 1,
                before_its_stat: true,
                bytes: new.as_bytes(),
                at: now(),
            },
        ),
        TextIndexer,
        clock.clone(),
    );
    // when: a run at that moment, the bytes, and a run once the times are old
    let first = run_of(&mut reader, &old);
    files.write_over(&root("/cache"), "a.jar", new.as_bytes(), now());
    clock.advance(1);
    let soon = run_of(&mut reader, &old);
    clock.advance(1);
    let later = run_of(&mut reader, &old);
    let named = PathJar {
        digest: digests(new.as_bytes())[0],
        ..old.clone()
    };
    let of_new = run_of(&mut reader, &named);
    // then: the first two say that another run may know it
    let said = [&first, &soon, &later].map(|table| (table.of(&old, "lib/A"), table.again()));
    assert_eq!(
        said,
        [
            (InJar::Unknown, 1),
            (InJar::Unknown, 1),
            (InJar::Unknown, 0)
        ]
    );
    assert_eq!(
        methods(&of_new, &named, "lib/A"),
        Ok(vec!["new".to_owned()])
    );
}

#[test]
fn should_know_nothing_of_a_jar_when_it_is_written_over_while_it_is_open() {
    // given: a JAR that is opened to be hashed, for its packages and for its types, and is written over in one of these
    let (old_text, new_text) = (text(&[OLD]), text(&[NEW]));
    let more = format!("{old_text}\n");
    let long_ago = MTime { secs: 1, nanos: 0 };
    let over = |opened, before_its_stat, bytes, at| While {
        opened,
        before_its_stat,
        bytes,
        at,
    };
    let (old, new) = (old_text.as_bytes(), new_text.as_bytes());
    let cases = [
        // As it was hashed: with other bytes, and with the same.
        (over(0, false, new, now()), 1),
        (over(0, false, old, now()), 1),
        // Appended to between the opening and its stat, with times that are old all the same.
        (over(0, true, more.as_bytes(), long_ago), 1),
        // As it was read, after the stat before that.
        (over(1, false, new, now()), 0),
        (over(2, false, new, now()), 0),
    ];
    for (when, again) in cases {
        let files = Arc::default();
        let named = jar(&files, ("/cache", "a.jar"), &[OLD]);
        let written = Files::written_over(&files, when);
        let mut reader = ClassPathReader::new(written, TextIndexer, settled());
        // when
        let table = run_of(&mut reader, &named);
        // then
        let what = (when.opened, when.before_its_stat);
        assert_eq!(table.of(&named, "lib/A"), InJar::Unknown, "{what:?}");
        assert_eq!(table.again(), again, "{what:?}");
    }
}

#[test]
fn should_say_that_a_cap_cut_the_run_when_a_jar_within_its_share_is_left_out() {
    // given: two JARs that are over their share before a small one, and bytes for one share in all
    let many: Vec<ClassFile> = [OLD; 40].into();
    let files = Arc::default();
    let jars = [
        jar(&files, ("/cache", "a.jar"), &many),
        jar(&files, ("/cache", "b.jar"), &many),
        jar(&files, ("/cache", "c.jar"), &[OLD]),
    ];
    let enough = RunCaps {
        bytes: 500,
        bytes_of_jar: 500,
        ..RunCaps::default()
    };
    let few = RunCaps {
        bytes: 10,
        ..enough
    };
    // when
    let tables = [enough, few].map(|caps| read(&files, caps, &jars));
    // then: those two take nothing from the third, and only the third is one for which the run had too little
    let said = tables.map(|table| (methods(&table, &jars[2], "lib/A"), table.cut()));
    assert_eq!(
        said,
        [(Ok(vec!["old".to_owned()]), false), (Err("unknown"), true)]
    );
}

#[test]
fn should_say_that_a_cap_cut_the_run_when_what_is_above_a_type_is_not_asked_for() {
    // given: enough for the JAR's bytes, and no round for what `lib.A` extends
    let files = Arc::default();
    let jar = jar(&files, ("/cache", "a.jar"), &[OLD, UP]);
    let shallow = RunCaps {
        depth: 0,
        ..RunCaps::default()
    };
    // when
    let tables =
        [RunCaps::default(), shallow].map(|caps| read(&files, caps, std::slice::from_ref(&jar)));
    // then
    let said = tables.map(|table| (table.of(&jar, "up/B") == InJar::Unknown, table.cut()));
    assert_eq!(said, [(false, false), (true, true)]);
}
