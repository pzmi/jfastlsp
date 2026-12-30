//! The Gradle models beside the views (PROJ-01, ADR 0048): the script that the user runs, when what it
//! wrote is looked at, and what `jfl/status` says of it. `jfl` itself starts no Gradle.
//!
//! One job at a time looks at them, a task of the daemon's runtime whose work runs on the blocking pool, so no
//! request, tick or shutdown waits for it. A view is looked at after a request to it, and all of them after a
//! `jfl/status`: a build file may change with no generation of the view, which indexes none of them.
//!
//! **How often:** never before [`REST`] times as long as the last look took has passed since, nor before
//! [`LEAST_REST`]: however many worktrees change at once, the looks take at most a twentieth of one core. What is
//! known is then older, and `looked_at_ms` says how old. Nor within [`LEAST_REST`] of the first request to a view:
//! worktrees are often opened one after another, and a look would run beside the reading of the next.
//!
//! **What an answer may rest on:** a look starts with the view's mark and ends with it (PROJ-02): `crate::daemon::views` hands
//! both to the view service, which knows what changed since.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use jfl_adapter_fs::LATE_EVENTS;
use jfl_adapter_git::{GitConfig, GitRepoProbe};
use jfl_adapter_gradle::{DiskModels, script};
use jfl_application::project_model::current::{
    JARS_LIMIT, LookedAt, Looker, MAX_REASONS, Stale, Standing,
};
use jfl_application::project_model::reader::{BuildModelState, ModelReader, Models, ViewModels};
use jfl_application::{Mark, ModelRefused, NoClaim, Place, Reason, ServiceConfig, WallClock as _};
use jfl_domain::{FileUri, RelPath};
use jfl_protocol::DocumentUri;
use jfl_protocol::messages::{BuildModelStatus, ModelState, ModelsStatus, WorktreeModels};
use tokio::task::JoinSet;

use super::ports::{SystemClock, TokioPool};

/// A look is followed by a rest of so many times as long.
const REST: u32 = 20;
/// The shortest rest.
const LEAST_REST: Duration = Duration::from_secs(5);

type Reader = ModelReader<DiskModels<TokioPool>, SystemClock, TokioPool, GitRepoProbe<TokioPool>>;

/// What a look gives back.
struct Done {
    reader: Reader,
    due: Vec<FileUri>,
    found: Models,
    /// The mark of each view when it started, where one was given.
    marks: Vec<(FileUri, Mark)>,
    took: Duration,
}

/// The models, and what looks at them.
pub(super) struct GradleModels {
    pool: TokioPool,
    state: std::path::PathBuf,
    /// `None` while a look has it.
    reader: Option<Reader>,
    /// What a look gives back; `None` when it was interrupted.
    running: JoinSet<Option<Done>>,
    open: BTreeSet<FileUri>,
    /// Those asked about since they were last looked at.
    asked: BTreeSet<FileUri>,
    /// Whether one was closed since the last look.
    closed: bool,
    /// Whether those without a model are listed again too.
    whole: bool,
    /// No look before.
    rest_until: Option<Instant>,
    found: Models,
    looked_at_ms: BTreeMap<FileUri, u64>,
    command: Option<String>,
    failed_runs: u32,
}

impl GradleModels {
    /// The models in the state directory `state`, where the script is put for the user's Gradle; or why it
    /// could not be.
    pub(super) fn new(pool: TokioPool, state: &Path) -> (Self, Option<std::io::Error>) {
        // The command is run elsewhere: its path must be a whole one.
        let installed = std::fs::canonicalize(state).and_then(|state| script::install(&state));
        let (command, error) = match installed {
            Ok(path) => (script::command(&path), None),
            Err(error) => (None, Some(error)),
        };
        let models = Self {
            reader: Some(reader(&pool, state)),
            pool,
            state: state.to_path_buf(),
            running: JoinSet::new(),
            open: BTreeSet::new(),
            asked: BTreeSet::new(),
            closed: false,
            whole: false,
            rest_until: None,
            found: Models::new(),
            looked_at_ms: BTreeMap::new(),
            command,
            failed_runs: 0,
        };
        (models, error)
    }

    /// Says that a request was bound to `view`.
    ///
    /// Pinned by: `daemon::models::tests::should_wait_with_the_look_when_a_view_was_just_opened`.
    pub(super) fn asked(&mut self, view: &FileUri) {
        if !self.asked.contains(view) {
            self.asked.insert(view.clone());
            if self.open.insert(view.clone()) {
                self.rest_until = self.rest_until.max(Instant::now().checked_add(LEAST_REST));
            }
        }
    }

    /// Says that every view was asked about.
    pub(super) fn all_asked(&mut self) {
        self.asked.clone_from(&self.open);
        self.whole = true;
    }

    /// Lets go of the view of `root`, which is closed: a look with nothing to look at drops what is kept of it.
    pub(super) fn forget(&mut self, root: &FileUri) {
        self.closed |= self.open.remove(root);
        self.asked.remove(root);
        self.found.remove(root);
        self.looked_at_ms.remove(root);
    }

    /// Takes what a look found, if one ended. It waits for nothing.
    ///
    /// **A look that broke** took the reader along: a new one, which has read nothing, is there for the next, and
    /// what was found before stays.
    ///
    /// Pinned by: `daemon::models::tests::should_count_the_failure_and_look_again_when_a_look_breaks`.
    /// `ended` is told of each view that was looked at, with the mark that [`Self::start`] was given for it.
    pub(super) fn take(&mut self, mut ended: impl FnMut(&FileUri, Mark, Arc<LookedAt>)) {
        let Some(done) = self.running.try_join_next() else {
            return;
        };
        let Ok(Some(done)) = done else {
            self.reader = Some(reader(&self.pool, &self.state));
            self.failed_runs = self.failed_runs.saturating_add(1);
            self.rest_until = Instant::now().checked_add(LEAST_REST);
            return;
        };
        let now = SystemClock.now();
        let ms = u64::try_from(now.secs)
            .unwrap_or(0)
            .saturating_mul(1000)
            .saturating_add(u64::from(now.nanos / 1_000_000));
        self.reader = Some(done.reader);
        self.found = done.found;
        // Closed meanwhile.
        self.found.retain(|root, _| self.open.contains(root));
        for (root, mark) in done.marks {
            if let Some(view) = self.found.get(&root) {
                ended(&root, mark, Arc::clone(&view.looked_at));
            }
        }
        for root in done.due.into_iter().filter(|root| self.open.contains(root)) {
            self.looked_at_ms.insert(root, ms);
        }
        self.rest_until = Instant::now().checked_add(rest_after(done.took));
    }

    /// Starts a look at the views asked about, unless one is under way or the last was just now. `mark` gives the view's, before
    /// anything is read.
    pub(super) fn start(&mut self, mut mark: impl FnMut(&FileUri) -> Option<Mark>) {
        let resting = self.rest_until.is_some_and(|until| Instant::now() < until);
        if (self.asked.is_empty() && !self.closed) || resting {
            return;
        }
        let Some(mut reader) = self.reader.take() else {
            return;
        };
        let due: Vec<FileUri> = core::mem::take(&mut self.asked).into_iter().collect();
        let marks = due
            .iter()
            .filter_map(|root| Some((root.clone(), mark(root)?)));
        let marks: Vec<(FileUri, Mark)> = marks.collect();
        let open = self.open.clone();
        let whole = core::mem::take(&mut self.whole);
        self.closed = false;
        self.running.spawn_on(
            async move {
                let began = Instant::now();
                let found = reader.run(&open, &due, whole).await.ok()?;
                Some(Done {
                    reader,
                    due,
                    found,
                    marks,
                    took: began.elapsed(),
                })
            },
            self.pool.handle(),
        );
    }

    /// Ends the rest after a look.
    #[cfg(test)]
    pub(super) const fn wake(&mut self) {
        self.rest_until = None;
    }

    /// What is known, of `worktree` alone when it is given. One that no look has ended for yet is said to wait.
    ///
    /// Pinned by: `daemon::models::tests::should_say_that_a_worktree_waits_when_it_was_not_looked_at`.
    pub(super) fn status(&self, worktree: Option<&DocumentUri>) -> ModelsStatus {
        let asked = |root: &FileUri| worktree.is_none_or(|one| *one == DocumentUri::from(root));
        let worktrees = self.open.iter().filter(|root| asked(root));
        let worktrees = worktrees.map(|root| {
            let looked_at_ms = self.looked_at_ms.get(root).copied().unwrap_or(0);
            match self.found.get(root) {
                Some(view) => told_of(root, view, looked_at_ms),
                None => waiting(root),
            }
        });
        ModelsStatus {
            command: self.command.clone(),
            worktrees: worktrees.collect(),
            failed_runs: self.failed_runs,
        }
    }
}

/// How long nothing is looked at after a look that took `took`.
fn rest_after(took: Duration) -> Duration {
    took.saturating_mul(REST).max(LEAST_REST)
}

/// A reader of the models below `state` that has read nothing yet.
fn reader(pool: &TokioPool, state: &Path) -> Reader {
    let looker = Looker {
        source: DiskModels::new(state, pool.clone()),
        clock: SystemClock,
        pool: pool.clone(),
        granularity: ServiceConfig::new("").granularity,
        late_events: LATE_EVENTS,
    };
    ModelReader::new(
        looker,
        GitRepoProbe::new(pool.clone(), GitConfig::default()),
    )
}

fn waiting(root: &FileUri) -> WorktreeModels {
    WorktreeModels {
        worktree: root.into(),
        looked_at_ms: 0,
        builds: Vec::new(),
        builds_left_out: 0,
        unread: Some("not looked at yet".to_owned()),
    }
}

fn told_of(root: &FileUri, view: &ViewModels, looked_at_ms: u64) -> WorktreeModels {
    let builds = view.builds.iter().filter_map(|build| {
        let at = match &*build.dir {
            "" => root.clone(),
            dir => root.join(&RelPath::new(dir).ok()?).ok()?,
        };
        Some(told_of_build(&at, &build.model))
    });
    WorktreeModels {
        worktree: root.into(),
        looked_at_ms,
        builds: builds.collect(),
        builds_left_out: count(view.left_out),
        unread: view.failed.map(|error| error.to_string()),
    }
}

fn count(n: usize) -> u32 {
    u32::try_from(n).unwrap_or(u32::MAX)
}

fn told_of_build(at: &FileUri, model: &BuildModelState) -> BuildModelStatus {
    let missing = BuildModelStatus {
        root: at.into(),
        state: ModelState::Missing,
        made_in: None,
        made_at_ms: None,
        gradle: None,
        compile_tasks: 0,
        without_a_claim: 0,
        changed_jars: 0,
        because: Vec::new(),
        more_reasons: 0,
    };
    match model {
        BuildModelState::Missing => missing,
        BuildModelState::Refused { of, why } => {
            let (because, more) = refusal(why);
            BuildModelStatus {
                state: ModelState::Refused,
                made_in: Some(of.into()),
                because,
                more_reasons: count(more),
                ..missing
            }
        }
        BuildModelState::Read {
            tasks,
            standing,
            changed_jars,
            unwatched: _,
        } => {
            let model = tasks.model();
            let (state, mut because, more) = match standing {
                Standing::Current => (ModelState::Current, Vec::new(), 0),
                Standing::NotCurrent { reasons, more } => (
                    ModelState::NotCurrent,
                    reasons.iter().map(reason).collect(),
                    *more,
                ),
            };
            let (of_all, more_of_all) = no_claims(&model.no_claim);
            because.extend(of_all);
            BuildModelStatus {
                state,
                made_in: Some((&model.root).into()),
                made_at_ms: Some(model.made_ms),
                gradle: Some(model.gradle.to_string()),
                compile_tasks: count(model.compiles.len()),
                without_a_claim: count(tasks.without_a_claim()),
                changed_jars: count(*changed_jars),
                because,
                more_reasons: count(more.saturating_add(more_of_all)),
                ..missing
            }
        }
    }
}

/// Why in words, and how many reasons more there are.
fn refusal(why: &ModelRefused) -> (Vec<String>, usize) {
    match why {
        ModelRefused::Bare(reasons) => no_claims(reasons),
        ModelRefused::OtherVersion => (vec![format!("{why}: make it again")], 0),
        _ => (vec![why.to_string()], 0),
    }
}

/// The first of `reasons` in words, and how many more there are.
fn no_claims(reasons: &[Reason]) -> (Vec<String>, usize) {
    let told = reasons.iter().take(MAX_REASONS).map(no_claim).collect();
    (told, reasons.len().saturating_sub(MAX_REASONS))
}

fn shown(place: &Place) -> &str {
    match place {
        Place::Root => ".",
        Place::Inside(path) => path.as_str(),
        Place::Outside(uri) => uri.path(),
    }
}

/// Why no task of the model says anything, in words: of what it is about the first few, and how many more there are.
fn no_claim(why: &Reason) -> String {
    let what = match why.why {
        NoClaim::Changing => {
            "nothing rests on it: the build's plugins have versions that may change"
        }
        NoClaim::Rule => "nothing rests on it: a rule chose the version of the build's plugins",
        NoClaim::Command => "nothing rests on it: it was made with more on the command line",
        NoClaim::Properties => {
            "nothing rests on it: Gradle had properties from elsewhere than its files"
        }
        NoClaim::Settings => {
            "nothing rests on it: your own Gradle settings changed while it was made, or are too many"
        }
        NoClaim::Wrapper => "nothing rests on it: another Gradle made it than the wrapper asks for",
        NoClaim::Metadata => {
            "nothing rests on it: rules may say of the build's plugins that their versions change"
        }
        NoClaim::Resolved => {
            "nothing rests on it: the build looked up, while it was configured, what has a version that may change"
        }
        _ => "nothing rests on it",
    };
    let of: Vec<&str> = why.of.iter().take(MAX_REASONS).map(|of| &**of).collect();
    let more = match why.of.len().saturating_sub(MAX_REASONS) {
        0 => String::new(),
        more => format!(", and {more} more"),
    };
    format!("{what} ({}{more})", of.join(", "))
}

/// `why` in words, its paths from the build's root.
fn reason(why: &Stale) -> String {
    match why {
        Stale::Changed(path) => format!("{path} changed"),
        Stale::Added(path) => format!("{path} was added"),
        Stale::Removed(path) => format!("{path} was removed"),
        Stale::ChangedDuringTheRun(path) => format!("{path} changed while the model was made"),
        Stale::TooLarge(path) => format!("{path} is too large to be compared"),
        Stale::BuildElsewhere(place) => {
            let place = shown(place);
            format!("the included build {place} is not among the files that Git lists here")
        }
        Stale::ProjectElsewhere(place) => {
            format!(
                "the project {} is not among the files that Git lists here",
                shown(place)
            )
        }
        Stale::Link(path) => format!("{path} is a link, and what it leads to is not compared"),
        Stale::JarsLeftOut(jars) => format!(
            "{jars} of the JARs here are not compared: together they are more than {} GiB",
            JARS_LIMIT >> 30
        ),
        Stale::Unnamed(files) => format!("{files} files have a name that is not UTF-8"),
        Stale::Settings(uri) => format!("your own Gradle settings changed: {}", uri.path()),
    }
}

#[cfg(test)]
mod tests {
    use jfl_adapter_gradle::parse::parse;
    use jfl_application::project_model::current::Unwatched;
    use jfl_application::project_model::tasks::CompileTasks;
    use jfl_application::{FileStat, MTime, ProjectModel};
    use jfl_testkit::fixtures::ScratchDir;

    use super::*;

    fn path(text: &str) -> RelPath {
        RelPath::new(text).unwrap()
    }

    #[test]
    fn should_count_the_failure_and_look_again_when_a_look_breaks() {
        // given: a look that took the reader, as each does, and panics or is interrupted
        let scratch = ScratchDir::new(&std::env::temp_dir(), "jfl-models").unwrap();
        let runtime = super::super::ports::runtime().unwrap();
        let entered = runtime.enter();
        let pool = TokioPool::current().unwrap();
        drop(entered);
        let (mut models, error) = GradleModels::new(pool, scratch.path());
        assert!(error.is_none());
        let mut after = Vec::new();
        for panics in [true, false] {
            models.reader = None;
            let look = async move {
                assert!(!panics, "a look that breaks");
                None
            };
            models.running.spawn_on(look, runtime.handle());

            // when
            runtime.block_on(async { tokio::task::yield_now().await });
            models.take(|_, _, _| ());
            after.push((models.status(None).failed_runs, models.reader.is_some()));
        }

        // then
        assert_eq!(after, [(1, true), (2, true)]);
    }

    #[test]
    fn should_wait_with_the_look_when_a_view_was_just_opened() {
        // given
        let scratch = ScratchDir::new(&std::env::temp_dir(), "jfl-models").unwrap();
        let runtime = super::super::ports::runtime().unwrap();
        let entered = runtime.enter();
        let pool = TokioPool::current().unwrap();
        drop(entered);
        let (mut models, _) = GradleModels::new(pool, scratch.path());
        let view = FileUri::from_path("/none").unwrap();
        let looks = |models: &mut GradleModels| {
            models.start(|_| None);
            models.reader.is_none()
        };

        // when
        models.asked(&view);
        let just_opened = looks(&mut models);
        models.wake();
        models.asked(&view);
        let asked_again = looks(&mut models);

        // then: a request to a view that is open puts nothing off
        assert_eq!((just_opened, asked_again), (false, true));
    }

    #[test]
    fn should_say_that_a_worktree_waits_when_it_was_not_looked_at() {
        // given
        let scratch = ScratchDir::new(&std::env::temp_dir(), "jfl-models").unwrap();
        let runtime = super::super::ports::runtime().unwrap();
        let entered = runtime.enter();
        let pool = TokioPool::current().unwrap();
        drop(entered);
        let (mut models, _) = GradleModels::new(pool, scratch.path());
        let view = FileUri::from_path("/none").unwrap();
        models.asked(&view);

        // when
        let told = models.status(None).worktrees;
        let of_another = models.status(Some(&FileUri::from_path("/other").unwrap().into()));
        models.forget(&view);
        let closed = models.status(None).worktrees;

        // then
        assert_eq!(told.len(), 1);
        assert_eq!(
            (&told[0].worktree, told[0].looked_at_ms),
            (&(&view).into(), 0)
        );
        assert_eq!(told[0].unread.as_deref(), Some("not looked at yet"));
        assert_eq!((of_another.worktrees, closed), (vec![], vec![]));
    }

    #[test]
    fn should_say_how_many_more_there_are_when_not_all_are_named() {
        // given
        let reason = || Reason {
            why: NoClaim::Rule,
            of: (0..MAX_REASONS + 2).map(|n| n.to_string().into()).collect(),
        };
        let reasons: Box<[Reason]> = (0..MAX_REASONS + 3).map(|_| reason()).collect();
        let refused = BuildModelState::Refused {
            of: FileUri::from_path("/r").unwrap(),
            why: ModelRefused::Bare(reasons),
        };

        // when
        let told = told_of_build(&FileUri::from_path("/r").unwrap(), &refused);

        // then
        assert_eq!((told.because.len(), told.more_reasons), (MAX_REASONS, 3));
        assert!(
            told.because[0].ends_with("(0, 1, 2, 3, 4, 5, 6, 7, and 2 more)"),
            "{:?}",
            told.because
        );
    }

    #[test]
    fn should_rest_the_longer_when_a_look_took_long() {
        // given
        let took = [0, 100, 1_000].map(Duration::from_millis);

        // when
        let rests = took.map(rest_after);

        // then
        assert_eq!(rests, [5, 5, 20].map(Duration::from_secs));
    }

    #[test]
    fn should_say_why_in_words_when_a_model_is_not_current() {
        // given
        let uri = |path| FileUri::from_path(path).unwrap();
        let file = || path("a/build.gradle");
        let elsewhere = |place| Stale::BuildElsewhere(place);
        let reasons = [
            (Stale::Changed(file()), "a/build.gradle changed"),
            (Stale::Added(file()), "a/build.gradle was added"),
            (Stale::Removed(file()), "a/build.gradle was removed"),
            (
                Stale::ChangedDuringTheRun(file()),
                "a/build.gradle changed while the model was made",
            ),
            (
                Stale::TooLarge(file()),
                "a/build.gradle is too large to be compared",
            ),
            (
                elsewhere(Place::Inside(path("inc"))),
                "the included build inc is not among the files that Git lists here",
            ),
            (
                elsewhere(Place::Outside(uri("/x"))),
                "the included build /x is not among the files that Git lists here",
            ),
            (
                Stale::ProjectElsewhere(Place::Inside(path("sub"))),
                "the project sub is not among the files that Git lists here",
            ),
            (
                Stale::Link(file()),
                "a/build.gradle is a link, and what it leads to is not compared",
            ),
            (
                Stale::JarsLeftOut(3),
                "3 of the JARs here are not compared: together they are more than 2 GiB",
            ),
            (Stale::Unnamed(2), "2 files have a name that is not UTF-8"),
            (
                Stale::Settings(uri("/h/.gradle/init.gradle")),
                "your own Gradle settings changed: /h/.gradle/init.gradle",
            ),
        ];

        for (why, expected) in reasons {
            // when
            let said = reason(&why);

            // then
            assert_eq!(said, expected);
        }
    }

    #[test]
    fn should_say_why_nothing_rests_on_a_model_when_its_run_was_no_plain_one() {
        // given
        let changed = CompileTasks::of(
            Arc::new(ProjectModel {
                root: FileUri::from_path("/r").unwrap(),
                gradle: "9.9.1".into(),
                made_ms: 1,
                home: FileUri::from_path("/h").unwrap(),
                builds: Box::default(),
                projects: Box::default(),
                no_claim: Box::new([
                    Reason {
                        why: NoClaim::Command,
                        of: Box::new(["-Pa".into(), "-Db".into()]),
                    },
                    Reason {
                        why: NoClaim::Wrapper,
                        of: Box::new(["gradle-1.0-bin".into(), "gradle-9.9.1".into()]),
                    },
                ]),
                user: Box::default(),
                entries: Box::default(),
                compiles: Box::default(),
            }),
            &[],
        );
        let read = current(changed);

        // when
        let told = told_of_build(&FileUri::from_path("/r").unwrap(), &read);

        // then: it is what a run gave, and current; only nothing rests on it
        assert_eq!(told.state, ModelState::Current);
        assert_eq!(
            told.because,
            [
                "nothing rests on it: it was made with more on the command line (-Pa, -Db)",
                "nothing rests on it: another Gradle made it than the wrapper asks for (gradle-1.0-bin, gradle-9.9.1)",
            ]
        );
    }

    fn current(tasks: CompileTasks) -> BuildModelState {
        let (model, at) = (Arc::clone(tasks.model()), MTime { secs: 0, nanos: 0 });
        let stamp = FileStat {
            size: 0,
            mtime: at,
            inode: 0,
            ctime: at,
            links: 1,
        };
        BuildModelState::Read {
            unwatched: Unwatched::new(model.root.clone(), Arc::default(), model, stamp),
            tasks: Arc::new(tasks),
            standing: Standing::Current,
            changed_jars: 0,
        }
    }

    fn told_of_golden(name: &str) -> BuildModelStatus {
        let golden = format!("../../fixtures/gradle/golden/{name}.json");
        let golden = Path::new(env!("CARGO_MANIFEST_DIR")).join(golden);
        let root = FileUri::from_path("/work/whole").unwrap();
        let read = match parse(&std::fs::read(golden).unwrap()) {
            Ok((model, _)) => current(CompileTasks::of(Arc::new(model), &[])),
            Err(why) => BuildModelState::Refused {
                of: root.clone(),
                why,
            },
        };
        told_of_build(&root, &read)
    }

    /// The runs behind the goldens had a planted `secret` in every place of the command line or of the environment.
    #[test]
    fn should_show_the_names_of_properties_alone_when_a_real_run_was_no_plain_one() {
        for gradle in ["8.14", "9.9"] {
            // given
            let runs = ["command", "environment"].map(|how| format!("{how}-{gradle}"));

            // when
            let told = runs.map(|name| told_of_golden(&name));

            // then
            assert!(!format!("{told:?}").contains("secret"), "{told:?}");
            assert!(told.iter().all(|told| told.state == ModelState::Refused));
            assert_eq!(
                told.map(|told| told.because.concat()),
                [
                    "nothing rests on it: it was made with more on the command line (-Pbelow, -Pinc, -Pname, -Pwhere, -Dz, another init script, an included build, tasks left out, and 1 more)",
                    "nothing rests on it: Gradle had properties from elsewhere than its files (below, inc, name, where)",
                ]
            );
        }
    }

    /// The wrapper's address had a planted `secret` too.
    #[test]
    fn should_say_what_may_change_when_the_whole_run_of_a_real_one_had_it() {
        for (gradle, ran, asked, tool) in [
            ("8.14", "8.14.3", "gradle-1.0-bin", ", com.made:testkit:1.+"),
            ("9.9", "9.9.1", "another distribution", ""),
        ] {
            // given
            let golden = format!("whole-{gradle}");

            // when
            let told = told_of_golden(&golden);

            // then
            assert!(!format!("{told:?}").contains("secret"), "{told:?}");
            assert_eq!(
                told.because,
                [
                    "nothing rests on it: your own Gradle settings changed while it was made, or are too many (/gradle-home/init.gradle)".to_owned(),
                    format!("nothing rests on it: the build's plugins have versions that may change (com.made:auto:1.+, com.made:late:[1.0,2.0), com.made:lib:[1.0,2.0), com.made:proc:1.+{tool})"),
                    "nothing rests on it: a rule chose the version of the build's plugins (com.made:pinned:1.0)".to_owned(),
                    "nothing rests on it: the build looked up, while it was configured, what has a version that may change (:lazily:detachedConfiguration1: com.made:lib:1.+, :lazily:detachedConfiguration2: com.made:lib:1.+, :lazily:detachedConfiguration3: com.made:lib:1.+, :lazily:detachedConfiguration4: com.made:lib:1.+, :lazily:detachedConfiguration5: com.made:lib:1.+, :sub:detachedConfiguration1: com.made:lib:1.+)".to_owned(),
                    "nothing rests on it: rules may say of the build's plugins that their versions change (the settings)".to_owned(),
                    format!("nothing rests on it: another Gradle made it than the wrapper asks for ({asked}, gradle-{ran})"),
                ]
            );
        }
    }

    #[test]
    fn should_say_to_make_a_model_again_when_another_script_wrote_it() {
        // given
        let whys = [
            ModelRefused::OtherVersion,
            ModelRefused::BadValue("a name with a control character"),
        ];

        // when
        let said = whys.map(|why| refusal(&why).0.concat());

        // then
        assert!(said[0].ends_with(": make it again"), "{said:?}");
        assert!(
            said[1].contains("a name with a control character"),
            "{said:?}"
        );
    }
}
