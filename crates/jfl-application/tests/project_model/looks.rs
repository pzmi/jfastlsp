//! What a look at a worktree's files reads, and what it finds, over files in memory whose times a test
//! sets.

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;
    use std::sync::Arc;
    use std::time::Duration;

    use jfl_application::project_model::current::{
        JARS_LIMIT, Listed, Looker, Parts, Seen, Stale, Standing, standing,
    };
    use jfl_application::{Content, Input, Place, ProjectModel, RunInputs, Sha256};
    use jfl_domain::{FileUri, RelPath};
    use jfl_testkit::exec::{InlinePool, block_on};
    use jfl_testkit::fakes::clock::FakeWallClock;
    use jfl_testkit::fakes::project_model::FakeModels;

    fn path(text: &str) -> RelPath {
        RelPath::new(text).unwrap()
    }

    /// A build in one worktree, whose files hold what `text` says.
    struct Build {
        looker: Looker<FakeModels, FakeWallClock, InlinePool>,
        files: BTreeSet<RelPath>,
    }

    fn holding(text: &str) -> (Content, Box<str>) {
        let mut digest = [0; 32];
        for (to, from) in digest.iter_mut().zip(text.bytes()) {
            *to = from;
        }
        (Content::Digest(Sha256(digest)), text.into())
    }

    fn at(file: &str) -> FileUri {
        FileUri::from_path(&format!("/w/{file}")).unwrap()
    }

    impl Build {
        /// At a time long after every write.
        fn new(files: &[(&str, &str)]) -> Self {
            let looker = Looker {
                source: FakeModels::default(),
                clock: FakeWallClock::at(1000),
                pool: InlinePool,
                granularity: Duration::from_millis(10),
                late_events: false,
            };
            let mut build = Self {
                looker,
                files: BTreeSet::new(),
            };
            for (file, text) in files {
                build.write(file, text);
            }
            build
        }

        fn write(&mut self, file: &str, text: &str) {
            self.looker.source.set_file(at(file), Some(holding(text)));
            self.files.insert(path(file));
        }

        fn listed(&self) -> Arc<Listed> {
            Arc::new(Listed::new(self.files.iter().cloned(), 0))
        }

        /// What a look sees, and how many files it read.
        fn look(&self, last: Option<&Arc<Seen>>) -> (Arc<Seen>, usize) {
            let _before = self.looker.source.asked();
            let (root, parts) = (FileUri::from_path("/w").unwrap(), Arc::default());
            let seen = block_on(self.looker.look(&root, &self.listed(), parts, last)).unwrap();
            (seen, self.looker.source.asked().files)
        }

        /// The files that are not as they were when `inputs` were taken.
        fn stale(&self, inputs: &RunInputs, seen: &Seen) -> Vec<Stale> {
            match standing(&no_model(), inputs, &self.listed(), seen) {
                Standing::Current => Vec::new(),
                Standing::NotCurrent { reasons, .. } => reasons.into_vec(),
            }
        }

        fn inputs(&self, files: &[(&str, &str)]) -> RunInputs {
            let input = |(file, text): &(&str, &str)| Input {
                path: path(file),
                content: holding(text).0,
            };
            RunInputs {
                inputs: files.iter().map(input).collect(),
                changed: Box::default(),
            }
        }
    }

    fn no_model() -> ProjectModel {
        ProjectModel {
            root: at("main"),
            gradle: "9.9.1".into(),
            made_ms: 0,
            home: at("home"),
            builds: Box::default(),
            projects: Box::default(),
            no_claim: Box::default(),
            unlisted: Box::default(),
            user: Box::default(),
            entries: Box::default(),
            compiles: Box::default(),
        }
    }

    /// Two files of the build's own code, of which one names a third; and one that nothing names.
    const FILES: [(&str, &str); 5] = [
        ("app/build.gradle", "x"),
        ("build.gradle", "file('versions.txt')"),
        ("gradle.properties", "a=1"),
        ("notes.txt", "n"),
        ("versions.txt", "1"),
    ];

    #[test]
    fn should_compare_the_file_that_plugins_read_when_git_does_not_list_it() {
        // given: `local.properties` of the build and of an included one, ignored
        let model = ProjectModel {
            builds: Box::new([Place::Inside(path("inc"))]),
            ..no_model()
        };
        let (own, of_inc) = ("local.properties", "inc/local.properties");
        let files = [("settings.gradle", "s"), ("inc/settings.gradle", "i")];
        let stale = |then: &[(&str, &str)], now: &[(&str, &str)]| {
            let mut build = Build::new(&files);
            for (file, text) in now {
                build.write(file, text);
                build.files.remove(&path(file));
            }
            let inputs = build.inputs(&[&files[..], then].concat());
            let root = FileUri::from_path("/w").unwrap();
            let (listed, parts) = (build.listed(), Parts::of([&model]));
            let seen = block_on(build.looker.look(&root, &listed, parts, None)).unwrap();
            match standing(&model, &inputs, &listed, &seen) {
                Standing::Current => Vec::new(),
                Standing::NotCurrent { reasons, .. } => reasons.into_vec(),
            }
        };

        // when
        let none = stale(&[], &[]);
        let same = stale(&[(own, "a"), (of_inc, "b")], &[(own, "a"), (of_inc, "b")]);
        let changed = stale(&[(own, "a"), (of_inc, "b")], &[(own, "a"), (of_inc, "c")]);
        let (added, removed) = (stale(&[], &[(own, "a")]), stale(&[(own, "a")], &[]));

        // then
        assert_eq!((none, same), (Vec::new(), Vec::new()));
        assert_eq!(changed, [Stale::Changed(path(of_inc))]);
        assert_eq!(added, [Stale::Added(path(own))]);
        assert_eq!(removed, [Stale::Removed(path(own))]);
    }

    #[test]
    fn should_read_only_the_file_that_changed_when_it_looks_again() {
        // given
        let mut build = Build::new(&FILES);
        let inputs = build.inputs(&FILES);
        let (first, read_first) = build.look(None);
        let (second, read_second) = build.look(Some(&first));
        build.write("gradle.properties", "a=2");
        build.write("notes.txt", "m");

        // when
        let (third, read_third) = build.look(Some(&second));

        // then
        assert_eq!((read_first, read_second, read_third), (4, 0, 1));
        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(build.stale(&inputs, &first), []);
        let changed = Stale::Changed(path("gradle.properties"));
        assert_eq!(build.stale(&inputs, &third), [changed]);
    }

    /// `b.jar` does not fit beside `a.jar`, and `c.jar` does.
    #[test]
    fn should_leave_out_the_same_jars_at_every_look_when_together_they_are_too_many_bytes() {
        // given
        let files = [("a.jar", "a"), ("b.jar", "b"), ("c.jar", "c")];
        let mut build = Build::new(&files);
        let inputs = build.inputs(&files);
        let size = |build: &Build, jar, size| build.looker.source.set_size(&at(jar), size);
        size(&build, "a.jar", JARS_LIMIT - 1);
        size(&build, "b.jar", 2);

        // when
        let (first, read_first) = build.look(None);
        let (second, read_second) = build.look(Some(&first));
        size(&build, "a.jar", JARS_LIMIT - 3);
        let (third, read_third) = build.look(Some(&second));
        size(&build, "a.jar", JARS_LIMIT + 1);
        build.write("c.jar", "d");
        let (fourth, read_fourth) = build.look(Some(&third));

        // then: one that fits again is read, though it did not change
        assert_eq!(
            [read_first, read_second, read_third, read_fourth],
            [2, 0, 2, 1]
        );
        assert!(Arc::ptr_eq(&first, &second));
        assert_eq!(build.stale(&inputs, &first), [Stale::JarsLeftOut(1)]);
        assert_eq!(build.stale(&inputs, &third), []);
        assert_eq!(
            build.stale(&inputs, &fourth),
            [Stale::Changed(path("c.jar")), Stale::JarsLeftOut(1)]
        );
    }

    #[test]
    fn should_see_a_file_come_and_go_when_no_other_changed() {
        // given
        let mut build = Build::new(&FILES);
        let inputs = build.inputs(&FILES);
        let (first, _) = build.look(None);

        // when
        build.write("lib/versions.txt", "2");
        let (added, _) = build.look(Some(&first));
        let with_added = build.stale(&inputs, &added);
        for file in ["lib/versions.txt", "versions.txt"] {
            build.files.remove(&path(file));
            build.looker.source.set_file(at(file), None);
        }
        let (gone, _) = build.look(Some(&added));

        // then
        assert_eq!(with_added, [Stale::Added(path("lib/versions.txt"))]);
        let removed = Stale::Removed(path("versions.txt"));
        assert_eq!(build.stale(&inputs, &gone), [removed]);
    }

    #[test]
    fn should_look_for_other_names_when_the_build_s_code_changed() {
        // given
        let mut build = Build::new(&FILES);
        let inputs = build.inputs(&FILES);
        let (first, _) = build.look(None);
        build.write("notes.txt", "m");
        build.write("app/build.gradle", "file('notes.txt')");

        // when
        let (second, _) = build.look(Some(&first));

        // then
        let changed = ["app/build.gradle", "notes.txt"].map(|file| Stale::Changed(path(file)));
        assert_eq!(build.stale(&inputs, &second), changed);
    }

    #[test]
    fn should_read_a_file_again_when_it_was_written_as_the_last_look_was_made() {
        // given: a write that the next one of the same tick hides
        let mut build = Build::new(&FILES);
        let inputs = build.inputs(&FILES);
        build.looker.clock = FakeWallClock::at(5);
        let (racy, _) = build.look(None);
        build
            .looker
            .source
            .set_file_unseen(at("versions.txt"), holding("2"));
        build.looker.clock = FakeWallClock::at(1000);

        // when
        let (seen, read) = build.look(Some(&racy));
        let (_, read_after) = build.look(Some(&seen));

        // then
        assert_eq!(
            build.stale(&inputs, &seen),
            [Stale::Changed(path("versions.txt"))]
        );
        assert_eq!((read, read_after), (1, 0));
    }

    #[test]
    fn should_not_be_current_when_a_file_has_a_name_that_is_no_text() {
        // given
        let build = Build::new(&FILES);
        let (seen, _) = build.look(None);
        let listed = Listed::new(build.files.iter().cloned(), 2);

        // when
        let standing = standing(&no_model(), &build.inputs(&FILES), &listed, &seen);

        // then
        let reasons = Box::new([Stale::Unnamed(2)]);
        assert_eq!(standing, Standing::NotCurrent { reasons, more: 0 });
    }
}
