//! One run: a seed's plan of changes and questions, made against a daemon and judged by the oracle.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use jfl_testkit::poll::wait_until;

use crate::changes::{
    ASK_PATHS_USED_AGAIN, Change, Disk, GitEntry, IgnoreHow, OtherHow, Spot, TreeEnd,
};
use crate::client::{Answer, HUB, HUB_TEXT, Question, World};
use crate::oracle::{Site, lies_in, naming, other_roots, owned, sites};

/// Whether the disk is still while the daemon is asked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    /// Every question is asked of a disk at rest.
    Quiet,
    /// While it is asked, another thread makes, moves and deletes directories of sources that no
    /// true answer names ([`churn_in`]).
    Churn,
}

/// One step of a plan.
#[derive(Debug, Clone)]
pub(crate) enum Step {
    Change(Change),
    /// Asked of the main worktree, or of the linked one `tree` picks, with `churn` rounds of the
    /// other thread's meanwhile.
    Ask {
        tree: Option<usize>,
        question: Question,
        churn: u32,
    },
}

/// How a run failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    /// An answer said `complete=true` and was not the truth, or named a file of another worktree.
    Wrong,
    /// No answer was complete and right within the bound, or the daemon refused to answer.
    NeverRight,
}

/// A failed run, with what a reader needs to follow it.
#[derive(Debug)]
pub(crate) struct Failure {
    pub(crate) kind: Kind,
    /// The step that failed, an [`Step::Ask`].
    pub(crate) step: usize,
    /// The burst it ends, from 1.
    pub(crate) burst: usize,
    pub(crate) report: String,
}

/// What a run did.
#[derive(Debug, Default)]
pub(crate) struct Tally {
    pub(crate) answers: u64,
    pub(crate) complete: u64,
    pub(crate) sites: usize,
    /// The answers that were right and incomplete for Kotlin files alone, and counted them.
    pub(crate) counted: u64,
    /// Those of them that counted a file for the type it names.
    pub(crate) lent: u64,
    /// The changes that changed something, by name.
    pub(crate) made: BTreeMap<String, u64>,
}

impl Tally {
    pub(crate) fn add(&mut self, other: Self) {
        self.answers = self.answers.saturating_add(other.answers);
        self.complete = self.complete.saturating_add(other.complete);
        self.sites = self.sites.saturating_add(other.sites);
        self.counted = self.counted.saturating_add(other.counted);
        self.lent = self.lent.saturating_add(other.lent);
        for (name, n) in other.made {
            self.count(name, n);
        }
    }

    fn count(&mut self, name: String, times: u64) {
        let made = self.made.entry(name).or_default();
        *made = made.saturating_add(times);
    }
}

/// SplitMix64, written out rather than taken from `proptest`: a seed has to mean the same plan after
/// a dependency moves, or the fixed seeds stop catching what they were chosen for.
struct Rng(u64);

impl Rng {
    fn below(&mut self, n: usize) -> usize {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        let z = usize::try_from((z ^ (z >> 31)) >> 1).unwrap();
        z.checked_rem(n).unwrap()
    }

    fn one<T: Copy>(&mut self, of: &[T]) -> T {
        of[self.below(of.len())]
    }

    /// Few names, so that changes meet; `build` is an output beside a `pom.xml`.
    fn dir(&mut self, least: usize) -> String {
        let depth = least.saturating_add(self.below(4_usize.saturating_sub(least)));
        let names: Vec<&str> = (0..depth)
            .map(|_| self.one(&["a", "b", "build", "c", "d"]))
            .collect();
        names.join("/")
    }

    fn file(&mut self) -> String {
        format!("F{}.java", self.below(3))
    }

    fn spot(&mut self) -> Spot {
        Spot {
            tree: (self.below(6) == 0).then(|| self.below(8)),
            dir: self.dir(0),
        }
    }

    fn text(&mut self) -> String {
        let shift = "\n".repeat(self.below(5));
        let body = match self.below(3) {
            0 => "",
            _ => "void knob() {} void u(Hub h) { h.tick(); }",
        };
        format!("{shift}class X{} {{ {body} }}\n", self.below(1000))
    }

    /// A change of a Kotlin file. Its texts name the method asked about, only seem to, or are no text.
    fn other(&mut self) -> OtherHow {
        const TEXTS: [&[u8]; 6] = [
            b"",
            b"fun u(h: Hub) = h.tick()\n",
            b"// `tick` `turn`\nfun k() {}\n",
            b"class K(h: Hub) : Rim(), Runnable { val t = h.tock() }\n",
            b"val ticks = un_tick(\"tickle\")\n",
            b"// caf\xE9\n",
        ];
        let nth = self.below(1 << 16);
        let file = format!("G{}.kt", self.below(3));
        match self.below(10) {
            0..=2 => OtherHow::Write {
                at: self.spot(),
                file,
                text: self.one(&TEXTS),
            },
            3 => OtherHow::Rewrite {
                nth,
                text: self.one(&TEXTS),
                by_rename: self.below(3) == 0,
            },
            4 => OtherHow::SameStat { nth },
            5 => OtherHow::Rename {
                nth,
                to: self.spot(),
                file,
            },
            6 | 7 => OtherHow::Remove { nth },
            8 => OtherHow::ToDir {
                nth,
                file,
                text: self.one(&TEXTS),
            },
            _ => OtherHow::Link {
                dir: self.dir(0),
                file,
            },
        }
    }

    fn change(&mut self) -> Change {
        let nth = self.below(1 << 16);
        match self.below(44) {
            0..=6 => Change::Write {
                at: self.spot(),
                file: self.file(),
                text: self.text(),
            },
            7..=9 => Change::Rewrite {
                nth,
                text: self.text(),
                by_rename: self.below(3) == 0,
            },
            10 | 11 => Change::SameStat { nth },
            12 => Change::RemoveFile { nth },
            13 => Change::MoveFile {
                nth,
                to: self.spot(),
                file: self.file(),
            },
            14 => Change::RemoveDir { dir: self.dir(1) },
            15 | 16 => Change::MoveDir {
                from: self.dir(1),
                to: self.dir(1),
            },
            17 => Change::MoveOut { dir: self.dir(1) },
            18 => Change::MoveIn { dir: self.dir(1) },
            19 | 20 => Change::MakeRoot {
                dir: self.dir(1),
                entry: self.one(&[GitEntry::Dir, GitEntry::File, GitEntry::DanglingLink]),
            },
            21 | 22 => Change::UnmakeRoot { nth },
            23 | 24 => Change::BuildFile { dir: self.dir(0) },
            25..=28 => {
                let how = [
                    IgnoreHow::Exclude,
                    IgnoreHow::Plain,
                    IgnoreHow::Linked,
                    IgnoreHow::HardLinked,
                    IgnoreHow::Shared,
                    IgnoreHow::Removed,
                ];
                let lines = ["", "build/\n", "a/\n", "b/\nbuild/\n", "F1.java\n", "d\n"];
                let mut at = self.spot();
                if self.below(3) != 0 {
                    at.dir = String::new();
                }
                Change::Ignore {
                    at,
                    how: self.one(&how),
                    lines: self.one(&lines),
                }
            }
            29 => Change::LinkDir { dir: self.dir(1) },
            30 => Change::LinkFile {
                dir: self.dir(0),
                file: self.file(),
            },
            31 | 32 => Change::HardLink {
                dir: self.dir(0),
                file: self.file(),
                text: self.text(),
            },
            33 | 34 => Change::WriteOutside { text: self.text() },
            35 | 36 => Change::Index {
                tree: (self.below(4) == 0).then_some(nth),
                args: self.one(&[
                    &["add", "--all"] as &[&str],
                    &["add", "--all", "--force"],
                    &["reset", "--quiet"],
                    &["commit", "--quiet", "--message", "more"],
                ]),
            },
            37 | 38 => Change::SwapFile { nth },
            39 => Change::SwapDir { dir: self.dir(1) },
            40 => Change::WriteBehind {
                file: self.file(),
                text: self.text(),
            },
            41 => Change::AddTree {
                for_agents: self.below(2) == 0,
            },
            42 => Change::AddTreeAgain { nth },
            _ => Change::EndTree {
                nth,
                how: self.one(&[
                    TreeEnd::Git,
                    TreeEnd::Deleted,
                    TreeEnd::Unlinked,
                    TreeEnd::Moved,
                ]),
            },
        }
    }
}

/// `seed`'s plan: `bursts` times one to four changes and a question. A shorter plan of a seed is the
/// start of its longer ones.
///
/// Pinned by: `main.rs::should_begin_a_longer_plan_with_the_shorter_when_the_seed_is_the_same`.
pub(crate) fn plan(seed: u64, bursts: usize, mode: Mode) -> Vec<Step> {
    let mut rng = Rng(seed);
    // Drawn apart, so that a seed's other changes stay what it was chosen for.
    let mut apart = Rng(!seed);
    let mut lent = Rng(seed.rotate_left(32) ^ 0x6c65_6e74);
    let mut steps = Vec::new();
    for _ in 0..bursts {
        for _ in 0..=rng.below(4) {
            steps.push(Step::Change(rng.change()));
        }
        if apart.below(6) == 0 {
            steps.push(Step::Change(Change::FileToDir {
                nth: apart.below(1 << 16),
                file: apart.file(),
                text: apart.text(),
            }));
        }
        if apart.below(3) != 0 {
            steps.push(Step::Change(Change::Other(apart.other())));
        }
        let rounds = rng.below(40).saturating_add(20);
        steps.push(Step::Ask {
            tree: (rng.below(5) == 0).then(|| rng.below(8)),
            question: match rng.one(&[Question::Symbols, Question::References]) {
                Question::References if lent.below(2) == 0 => Question::Lent,
                question => question,
            },
            churn: match mode {
                Mode::Quiet => 0,
                Mode::Churn => u32::try_from(rounds).unwrap(),
            },
        });
    }
    steps
}

/// Runs `steps` against a daemon of their own. An answer has `bound` to become complete and right.
pub(crate) fn run(steps: &[Step], bound: Duration) -> Result<Tally, Failure> {
    let mut world = World::new();
    let (root, outside) = (world.path("repo"), world.path("outside"));
    let mut disk = Disk::new(&root, &outside, &[(HUB, HUB_TEXT.as_bytes())]);
    let mut tally = Tally::default();
    let mut log: Vec<String> = Vec::new();
    // Every set of other worktrees there was since the main view was last seen right: an incomplete
    // answer may be as old as that.
    let mut others = vec![other_roots(&root)];
    let mut burst = 1;
    for (n, step) in steps.iter().enumerate() {
        let (tree, question, churn) = match step {
            Step::Change(change) => {
                let made = disk.make(change);
                if made {
                    tally.count(change.name(), 1);
                }
                let not = if made { "" } else { " (nothing done)" };
                log.push(format!("{burst}: {change:?}{not}"));
                let now = other_roots(&root);
                if change.deletes_piecemeal() {
                    let left = others.last().unwrap().intersection(&now).cloned();
                    others.push(left.collect());
                }
                others.push(now);
                others.dedup();
                continue;
            }
            Step::Ask {
                tree,
                question,
                churn,
            } => (*tree, *question, *churn),
        };
        let tree = tree
            .and_then(|nth| disk.tree(nth))
            .filter(|tree| tree.first_there || ASK_PATHS_USED_AGAIN);
        let (name, asked) = match tree {
            Some(tree) => (tree.path.clone(), root.join(&tree.path)),
            None => ("the main worktree".to_owned(), root.clone()),
        };
        log.push(format!("{burst}: ask {name} for {question:?}"));
        let (tracked, exclude) = (disk.tracked(&asked), disk.exclude());
        let mut sought = owned(&asked, ".java", &tracked, &exclude);
        let kotlin = owned(&asked, ".kt", &tracked, &exclude);
        sought.remove(HUB);
        let mut truth = sites(&asked, &sought, question.word());
        let (kotlin, lent) = match question {
            Question::Symbols => (kotlin.len(), 0),
            Question::References | Question::Lent => {
                let (named, unread) = naming(&asked, &kotlin, question.word());
                truth.extend(named);
                let lent = question.lender().map_or(0, |lender| {
                    let (named, _) = naming(&asked, &kotlin, lender);
                    named
                        .iter()
                        .map(|site| &site.0)
                        .collect::<BTreeSet<_>>()
                        .len()
                });
                (unread.saturating_add(lent), lent)
            }
        };
        let mut judge = Judge {
            truth,
            kotlin,
            lent,
            others: if tree.is_some() { &[] } else { &others },
            tally: &mut tally,
            last: String::new(),
        };
        judge.tally.sites = judge.tally.sites.saturating_add(judge.truth.len());
        let verdict = judge.ask(&mut world, &asked, question, churn, bound);
        if let Err((kind, what)) = verdict {
            let mut report = format!("{name}, {question:?}: {what}\n");
            let _infallible = write!(
                report,
                "the last changes and questions, by burst:\n  {}\nthe disk:\n  {}",
                log[log.len().saturating_sub(LOGGED)..].join("\n  "),
                disk.describe().replace('\n', "\n  "),
            );
            return Err(Failure {
                kind,
                step: n,
                burst,
                report,
            });
        }
        if tree.is_none() {
            others.drain(..others.len().saturating_sub(1));
        }
        burst = burst.saturating_add(1);
    }
    Ok(tally)
}

/// How many of the last changes and questions a failure prints.
const LOGGED: usize = 24;

/// One question's truth, and what its answers were.
struct Judge<'a> {
    truth: BTreeSet<Site>,
    /// How many Kotlin files the answer has to count, and so not to be complete.
    kotlin: usize,
    /// How many of them only for a type they name.
    lent: usize,
    others: &'a [BTreeSet<String>],
    tally: &'a mut Tally,
    /// The last answer that was not right.
    last: String,
}

impl Judge<'_> {
    /// Asks while the other thread works, then until an answer is complete and right.
    fn ask(
        &mut self,
        world: &mut World,
        root: &Path,
        question: Question,
        churn: u32,
        bound: Duration,
    ) -> Result<(), (Kind, String)> {
        if churn > 0 {
            // Where the plan's changes go too, so what they left there moves with it.
            let dir = world.path("repo").join("c");
            std::thread::scope(|scope| {
                let other = scope.spawn(move || churn_in(&dir, churn));
                loop {
                    let last = other.is_finished();
                    let judged = self.once(world.ask(root, question));
                    if judged.is_err() || last {
                        return judged.map(drop);
                    }
                }
            })?;
        }
        let mut failed = None;
        // The first few follow one another at once: a race is lost by waiting.
        let mut at_once = 3_u32;
        let waited = wait_until(bound, "a complete and right answer", || {
            loop {
                match self.once(world.ask(root, question)) {
                    Ok(right) if right || at_once == 0 => return right,
                    Ok(_) => at_once = at_once.saturating_sub(1),
                    Err(wrong) => {
                        failed = Some(wrong);
                        return true;
                    }
                }
            }
        });
        match (failed, waited) {
            (Some(failed), _) => Err(failed),
            (None, Ok(())) => Ok(()),
            (None, Err(timeout)) => Err((Kind::NeverRight, format!("{timeout}: {}", self.last))),
        }
    }

    /// Whether `answer` is right and as complete as it can be: complete, or incomplete for the
    /// Kotlin files alone and saying how many; an error when it is wrong or none.
    fn once(&mut self, answer: Result<Answer, String>) -> Result<bool, (Kind, String)> {
        let answer = answer.map_err(|refusal| (Kind::NeverRight, refusal))?;
        self.tally.answers = self.tally.answers.saturating_add(1);
        let elsewhere = |path: &String| {
            !self.others.is_empty() && self.others.iter().all(|roots| lies_in(path, roots))
        };
        let mut foreign = answer.outside.clone();
        foreign.extend(answer.sites.iter().map(|s| s.0.clone()).filter(elsewhere));
        if !foreign.is_empty() {
            let what = format!("named files of another worktree: {foreign:?}");
            return Err((Kind::Wrong, what));
        }
        let found: BTreeSet<Site> = answer.sites.iter().cloned().collect();
        let missing: Vec<&Site> = self.truth.difference(&found).collect();
        let extra: Vec<&Site> = found.difference(&self.truth).collect();
        let repeated = answer.sites.len().saturating_sub(found.len());
        let differs = format!("missing {missing:?}, extra {extra:?}, {repeated} named twice");
        let right = missing.is_empty() && extra.is_empty() && repeated == 0;
        if !answer.complete {
            let files = if self.kotlin == 1 { "file" } else { "files" };
            let counted = format!("{} {files} in other languages not indexed", self.kotlin);
            if self.kotlin > 0 && right && answer.because == [counted] {
                self.tally.counted = self.tally.counted.saturating_add(1);
                let lent = u64::from(self.lent > 0);
                self.tally.lent = self.tally.lent.saturating_add(lent);
                return Ok(true);
            }
            self.last = format!(
                "incomplete because {:?}, with {} Kotlin files to count; {differs}",
                answer.because, self.kotlin
            );
            return Ok(false);
        }
        self.tally.complete = self.tally.complete.saturating_add(1);
        if right && self.kotlin == 0 {
            return Ok(true);
        }
        let what = format!(
            "complete=true, but {differs}, and {} Kotlin files may use it",
            self.kotlin
        );
        Err((Kind::Wrong, what))
    }
}

/// The one source the other thread writes; no change of a plan picks it.
pub(crate) const CHURNED: &str = "T.java";

/// `rounds` of directories made, filled, moved and deleted below `dir`. No file of them has a word
/// asked about, so the truth is the same throughout.
fn churn_in(dir: &Path, rounds: u32) {
    for n in 0..rounds {
        let sub = |k: u32| -> PathBuf { dir.join(format!("t{}", k % 3)) };
        let made = sub(n).join("u");
        let _raced = std::fs::create_dir_all(&made);
        let _raced = std::fs::write(made.join(CHURNED), "class T { }\n");
        if n % 2 == 0 {
            let _absent = std::fs::remove_dir_all(sub(n));
        }
        if n % 5 == 0 {
            let _absent = std::fs::rename(sub(1), sub(2).join("moved"));
        }
    }
}

/// The fewest of `items` found that still make `fails` true, dropping runs of them, each half as long
/// as the last, within `tries` calls. `items` as a whole are taken to fail.
///
/// Pinned by: `main.rs::should_keep_only_what_it_takes_to_fail_when_a_plan_is_shrunk`.
pub(crate) fn shrink<T: Clone>(
    mut items: Vec<T>,
    mut tries: usize,
    mut fails: impl FnMut(&[T]) -> bool,
) -> Vec<T> {
    let mut size = items.len().div_ceil(2);
    loop {
        let mut end = items.len();
        while end > 0 {
            if tries == 0 {
                return items;
            }
            tries = tries.saturating_sub(1);
            let start = end.saturating_sub(size);
            let mut fewer = items.clone();
            fewer.drain(start..end);
            if fails(&fewer) {
                items = fewer;
            }
            end = start;
        }
        if size <= 1 {
            return items;
        }
        size = size.div_ceil(2);
    }
}

mod verdicts {
    use super::*;

    /// The verdict on an answer that names `named`, where `a/A.java` holds the one true site and `b` is
    /// another worktree.
    fn judged(named: &[&str], complete: bool) -> Result<bool, Kind> {
        judged_beside(0, named, complete, "")
    }

    /// The same where `kotlin` Kotlin files may use it too and the answer says `because`.
    fn judged_beside(
        kotlin: usize,
        named: &[&str],
        complete: bool,
        because: &str,
    ) -> Result<bool, Kind> {
        let site = |path: &str| (path.to_owned(), 1, 2, 6);
        let answer = Answer {
            sites: named.iter().map(|path| site(path)).collect(),
            outside: Vec::new(),
            complete,
            because: if because.is_empty() {
                Vec::new()
            } else {
                vec![because.to_owned()]
            },
        };
        once(kotlin, Ok(answer))
    }

    fn once(kotlin: usize, answer: Result<Answer, String>) -> Result<bool, Kind> {
        let mut judge = Judge {
            truth: BTreeSet::from([("a/A.java".to_owned(), 1, 2, 6)]),
            kotlin,
            lent: 0,
            others: &[BTreeSet::from(["b".to_owned()])],
            tally: &mut Tally::default(),
            last: String::new(),
        };
        judge.once(answer).map_err(|(kind, _)| kind)
    }

    #[test]
    fn should_call_an_answer_wrong_only_when_it_is_complete_or_names_another_worktree() {
        // given
        let (right, short, more) = (["a/A.java"], [], ["a/A.java", "c/C.java"]);
        // when
        let complete = [
            judged(&right, true),
            judged(&short, true),
            judged(&more, true),
        ];
        let incomplete = [judged(&right, false), judged(&more, false)];
        let twice = judged(&["a/A.java", "a/A.java"], true);
        let elsewhere = judged(&["b/B.java"], false);
        // then
        assert_eq!(complete, [Ok(true), Err(Kind::Wrong), Err(Kind::Wrong)]);
        assert_eq!(incomplete, [Ok(false), Ok(false)]);
        assert_eq!([twice, elsewhere], [Err(Kind::Wrong); 2]);
    }

    #[test]
    fn should_say_never_right_when_the_daemon_refuses_to_answer() {
        // given
        let refusal = Err("refused".to_owned());
        // when
        let verdict = once(0, refusal);
        // then
        assert_eq!(verdict, Err(Kind::NeverRight));
    }

    #[test]
    fn should_call_an_answer_right_beside_kotlin_only_when_it_counts_the_files() {
        // given
        let (right, short) = (["a/A.java"], []);
        let two = "2 files in other languages not indexed";
        // when
        let verdicts = [
            judged_beside(2, &right, false, two),
            judged_beside(1, &right, false, two),
            judged_beside(0, &right, false, two),
            judged_beside(2, &short, false, two),
            judged_beside(2, &right, true, ""),
        ];
        // then
        assert_eq!(
            verdicts,
            [Ok(true), Ok(false), Ok(false), Ok(false), Err(Kind::Wrong)]
        );
    }
}
