//! The change fuzzer: random bursts of changes to a small tree, each asked about at once
//! through a real daemon, every answer held to the rules read off the disk (ver §7.4, plan §4, ADR
//! 0014, ADR 0041).
//!
//! **Two failures, told apart** ([`fuzzer::Kind`]): `Wrong`, an answer that says `complete=true` and
//! is not the truth, or names a file of another worktree; and `NeverRight`, no complete and right
//! answer within the bound.
//!
//! **A failure prints** its seed, its burst, the last changes, the disk, and the `just fuzz-changes`
//! command that makes the same changes again. The changes are the seed's; what they race with in the
//! daemon is not, so a replay may need several runs.
//!
//! Fixed seeds run in `check`; `just fuzz-changes` runs more, longer, and shrinks what fails.

#[cfg(test)]
mod changes;
#[cfg(test)]
mod client;
#[cfg(test)]
mod fuzzer;
#[cfg(test)]
mod oracle;

#[cfg(test)]
mod hand_made {
    //! The oracle against trees whose answer is written by hand.

    use std::collections::BTreeSet;
    use std::path::{Path, PathBuf};

    use jfl_testkit::fixtures::ScratchDir;

    use crate::oracle::{lies_in, naming, other_roots, owned, sites};

    /// `files` (path and text) in a scratch directory; a path that ends in `/` is a directory, a text
    /// that starts with `->` a symbolic link.
    fn tree(files: &[(&str, &str)]) -> (ScratchDir, PathBuf) {
        let scratch = ScratchDir::new(&std::env::temp_dir(), "jfl-cf-oracle").unwrap();
        let root = scratch.path().to_owned();
        for (path, text) in files {
            let at = root.join(path);
            if path.ends_with('/') {
                std::fs::create_dir_all(at).unwrap();
                continue;
            }
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            match text.strip_prefix("->") {
                Some(target) => std::os::unix::fs::symlink(root.join(target), at).unwrap(),
                None => std::fs::write(at, text).unwrap(),
            }
        }
        (scratch, root)
    }

    fn owns(root: &Path, tracked: &[&str], exclude: &str) -> Vec<String> {
        let tracked: Vec<String> = tracked.iter().map(|&p| p.to_owned()).collect();
        owned(root, ".java", &tracked, exclude)
            .into_iter()
            .collect()
    }

    #[test]
    fn should_leave_out_what_an_ignore_file_names_when_it_is_not_tracked() {
        // given
        let (_scratch, root) = tree(&[
            ("A.java", ""),
            ("A.txt", ""),
            (".hidden/H.java", ""),
            ("gen/G.java", ""),
            ("gen/Kept.java", ""),
            ("p/gen/G.java", ""),
            ("p/.gitignore", "Skip.java\nq/\n"),
            ("s/.gitignore", "->p/.gitignore"),
            ("s/Skip.java", ""),
            ("p/Skip.java", ""),
            ("p/r/Skip.java", ""),
            ("p/q/Q.java", ""),
            ("Skip.java", ""),
            ("out/O.java", ""),
            (".gitignore", "gen/\n"),
        ]);
        // when
        let files = owns(&root, &["gen/Kept.java", "gen/Gone.java"], "out/\n");
        // then
        let kept = [
            ".hidden/H.java",
            "A.java",
            "Skip.java",
            "gen/Kept.java",
            "s/Skip.java",
        ];
        assert_eq!(files, kept);
    }

    #[test]
    fn should_leave_out_another_worktree_with_its_tracked_files_when_it_has_any_git_entry() {
        // given
        let (_scratch, root) = tree(&[
            (".git/X.java", ""),
            ("A.java", ""),
            ("dir/.git/", ""),
            ("dir/D.java", ""),
            ("dir/sub/D.java", ""),
            ("file/.git", "gitdir: /nowhere"),
            ("file/F.java", ""),
            ("link/.git", "->nowhere"),
            ("link/L.java", ""),
            (".claude/worktrees/w/W.java", ""),
            (".claude/C.java", ""),
            ("plain/worktrees/P.java", ""),
        ]);
        // when
        let agents = ".claude/worktrees/w/W.java";
        let files = owns(&root, &["dir/sub/D.java", "file/F.java", agents], "");
        let others = other_roots(&root);
        // then
        let kept = [".claude/C.java", "A.java", "plain/worktrees/P.java"];
        assert_eq!(files, kept);
        let roots = ["dir", "file", "link"].map(str::to_owned);
        assert_eq!(others, BTreeSet::from(roots));
        assert!(lies_in("dir/sub/D.java", &others));
        assert!(!lies_in("dirs/D.java", &others) && !lies_in("A.java", &others));
    }

    #[test]
    fn should_leave_out_a_build_s_output_and_every_link_when_a_tree_is_read() {
        // given
        let (_scratch, root) = tree(&[
            ("m/pom.xml", ""),
            ("m/build/B.java", ""),
            ("m/build/Tracked.java", ""),
            ("m/src/build/S.java", ""),
            ("n/build/N.java", ""),
            ("real/R.java", ""),
            ("linked", "->real"),
            ("L.java", "->real/R.java"),
        ]);
        let tracked = ["m/build/Tracked.java", "linked/R.java", "L.java"];
        // when
        let files = owns(&root, &tracked, "");
        // then
        let kept = [
            "m/build/Tracked.java",
            "m/src/build/S.java",
            "n/build/N.java",
            "real/R.java",
        ];
        assert_eq!(files, kept);
    }

    #[test]
    fn should_place_every_spelling_of_the_word_when_files_are_read() {
        // given
        let (_scratch, root) = tree(&[("p/A.java", "\nx.tick(); y.tick();\n"), ("B.java", "tick")]);
        // when
        let found = sites(&root, &BTreeSet::from(["p/A.java".to_owned()]), "tick");
        // then
        let site = |start, end| ("p/A.java".to_owned(), 1, start, end);
        assert_eq!(found, BTreeSet::from([site(2, 6), site(12, 16)]));
    }

    #[test]
    fn should_find_each_whole_word_and_count_what_is_no_text_when_kotlin_files_are_read() {
        // given
        let (_scratch, root) = tree(&[
            ("A.kt", "h.tick()"),
            ("B.kt", "val ticks = un_tick()"),
            ("p/C.kt", "// `tick`"),
            ("p/D.java", "h.tick();"),
        ]);
        std::fs::write(root.join("E.kt"), b"\xE9").unwrap();
        // when
        let kotlin = owned(&root, ".kt", &[], "");
        let found = naming(&root, &kotlin, "tick");
        // then
        let site = |file: &str, start, end| (file.to_owned(), 0, start, end);
        let sites = BTreeSet::from([site("A.kt", 2, 6), site("p/C.kt", 4, 8)]);
        assert_eq!((kotlin.len(), found), (4, (sites, 1)));
    }
}

#[cfg(test)]
mod plans {
    use crate::fuzzer::{Mode, plan, shrink};

    #[test]
    fn should_begin_a_longer_plan_with_the_shorter_when_the_seed_is_the_same() {
        // given
        let shorter = format!("{:?}", plan(7, 20, Mode::Churn));
        // when
        let longer = format!("{:?}", plan(7, 40, Mode::Churn));
        // then
        assert!(longer.starts_with(shorter.trim_end_matches(']')));
        assert_ne!(shorter, format!("{:?}", plan(8, 20, Mode::Churn)));
    }

    #[test]
    fn should_keep_only_what_it_takes_to_fail_when_a_plan_is_shrunk() {
        // given
        let items: Vec<u32> = (0..100).collect();
        let fails = |items: &[u32]| [3, 58, 59].iter().all(|n| items.contains(n));
        // when
        let (fewest, untried) = (
            shrink(items.clone(), 500, fails),
            shrink(items.clone(), 0, fails),
        );
        // then
        assert_eq!(fewest, [3, 58, 59]);
        assert_eq!(untried, items);
    }
}

/// In the group nextest bounds to two at once: each starts a daemon per seed.
#[cfg(test)]
mod daemon_or_jvm {
    use std::time::Duration;

    use crate::fuzzer::{Failure, Mode, Tally, plan, run};

    /// How long an answer may take to become complete and right; only a stuck view reaches it.
    const BOUND: Duration = Duration::from_secs(30);

    /// The bursts of a fixed seed.
    const BURSTS: usize = 60;

    /// What a failure of `seed` says first, with the command that makes its changes again.
    fn headline(seed: u64, mode: Mode, failure: &Failure) -> String {
        let burst = failure.burst;
        let mode = format!("{mode:?}").to_lowercase();
        format!(
            "{:?}: seed {seed}, burst {burst} (step {}), {mode}\nthe same changes again, shrunk if they fail \
             (a race may need several runs): just fuzz-changes {seed} 1 {burst} {mode}\n{}",
            failure.kind, failure.step, failure.report
        )
    }

    fn fixed(seeds: &[u64], mode: Mode) -> Tally {
        let mut tally = Tally::default();
        for &seed in seeds {
            match run(&plan(seed, BURSTS, mode), BOUND) {
                Ok(ran) => tally.add(ran),
                Err(failure) => panic!("{}", headline(seed, mode, &failure)),
            }
        }
        tally
    }

    /// The seeds are chosen: 3 completes the kinds of change, and each other fails on one defect planted in `ViewService` (IDX-32), 1 with the
    /// stats before a pin skipped, 2 with links kept among the nested roots, 45 with an uncovered
    /// directory not asked about.
    #[test]
    fn should_answer_as_the_disk_has_it_or_say_incomplete_when_bursts_of_changes_are_asked_about() {
        // given
        let seeds = [1, 2, 3, 45];
        // when
        let tally = fixed(&seeds, Mode::Quiet);
        // then: every kind of change was made, and the answers had something to hold
        assert_eq!(tally.made.len(), CHANGES, "{tally:?}");
        assert!(tally.sites > 0 && tally.complete > 0, "{tally:?}");
        assert!(tally.counted > tally.lent && tally.lent > 0, "{tally:?}");
    }

    /// How many kinds of change there are.
    const CHANGES: usize = 26;

    #[test]
    fn should_answer_as_the_disk_has_it_or_say_incomplete_when_directories_move_meanwhile() {
        // given
        let seeds = [1, 2];
        // when
        let tally = fixed(&seeds, Mode::Churn);
        // then
        assert!(tally.sites > 0 && tally.complete > 0, "{tally:?}");
        assert!(tally.counted > tally.lent && tally.lent > 0, "{tally:?}");
    }

    /// `just fuzz-changes`: the seeds, bursts and mode it names, each failing seed shrunk.
    #[cfg(feature = "long-fuzz")]
    #[test]
    fn should_answer_as_the_disk_has_it_or_say_incomplete_when_a_recipe_names_the_seeds() {
        use crate::fuzzer::{Step, shrink};

        // given
        let given = |name: &str| std::env::var(name).unwrap_or_else(|_| panic!("no {name}"));
        let number = |name: &str| -> u64 { given(name).parse().unwrap() };
        let (from, count) = (number("JFL_FUZZ_FROM"), number("JFL_FUZZ_SEEDS"));
        let bursts = usize::try_from(number("JFL_FUZZ_BURSTS")).unwrap();
        let mode = match given("JFL_FUZZ_MODE").as_str() {
            "quiet" => Mode::Quiet,
            "churn" => Mode::Churn,
            other => panic!("no mode {other}: quiet or churn"),
        };
        assert!(count > 0 && bursts > 0, "nothing to run");
        let (mut all, mut failed) = (Tally::default(), Vec::new());
        for seed in from..from + count {
            // when
            let steps = plan(seed, bursts, mode);
            match run(&steps, BOUND) {
                Ok(tally) => {
                    let (answers, complete) = (tally.answers, tally.complete);
                    println!("seed {seed}: right; {answers} answers, {complete} complete");
                    all.add(tally);
                }
                Err(failure) => {
                    println!("{}", headline(seed, mode, &failure));
                    failed.push((seed, failure.kind));
                    let again = |steps: &[Step]| {
                        run(steps, Duration::from_secs(3)).is_err_and(|f| f.kind == failure.kind)
                    };
                    let fewest = shrink(steps[..=failure.step].to_vec(), 200, again);
                    println!("seed {seed}, shrunk to {} steps:", fewest.len());
                    for step in fewest {
                        println!("  {step:?}");
                    }
                }
            }
        }
        // then
        println!("{all:?}");
        assert!(failed.is_empty(), "failed: {failed:?}");
    }
}
