//! The models of the views: which one serves each build of a worktree, and whether it is current.
//!
//! One run at a time, off every request's path; what it found is a [`Models`], which a request asks.
//!
//! **What is kept** between runs: of a model what a request asks ([`CompileTasks`]), once for all the
//! worktrees that it serves; of a worktree what its files that count held ([`Seen`]). What a model
//! rests on ([`RunInputs`]) is read again when a comparison needs it, once in a run.
//!
//! **Which model:** the one made in that very build; else one of the same repository's main worktree,
//! or of another view of it, the newest first, at most [`MAX_CANDIDATES`]. The first that is current
//! serves; where none is, the first that could be read is told of, with why it is not current.

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use jfl_domain::{FileUri, RelPath};

use super::current::{
    Listed, LookedAt, Looker, Parts, Seen, Standing, Unwatched, WithIncluded, standing,
};
use super::sources::UnlistedSources;
use super::tasks::{BuildRoots, CompileTasks, innermost};
use super::{ModelRefused, ModelRun, OutsideChanges, ProjectModel, ProjectModelSource, RunInputs};
use crate::blocking::BlockingPool;
use crate::clock::WallClock;
use crate::repo_probe::{RepoProbe, RepoProbeError, Worktree, WorktreeKind};
use crate::source_tree::FileStat;
use crate::views::{FileSeen, Observed as _};

/// The most models that one build is compared with.
pub const MAX_CANDIDATES: usize = 4;

/// What is known of one build of a view.
#[derive(Debug, Clone)]
pub struct BuildModel {
    /// Its directory from the view's root, `""` for the root itself.
    pub dir: Box<str>,
    /// Its model.
    pub model: BuildModelState,
}

/// The model of a build.
#[derive(Debug, Clone)]
pub enum BuildModelState {
    /// None was made, here or in another worktree.
    Missing,
    /// One was made in the build at `of`, and cannot be used.
    Refused {
        /// Where it was made.
        of: FileUri,
        /// Why.
        why: ModelRefused,
    },
    /// This one.
    Read {
        /// What it says of a file; its [`model`](CompileTasks::model) says where and when it was made.
        tasks: Arc<CompileTasks>,
        /// Whether it still holds.
        standing: Standing,
        /// How many JARs outside the build changed since: the tasks on them claim nothing.
        changed_jars: usize,
        /// What an answer that rests on it asks of the disk itself.
        unwatched: Unwatched,
    },
}

/// What is known of the builds of one view.
#[derive(Debug, Clone, Default)]
pub struct ViewModels {
    /// Its builds, by directory.
    pub builds: Box<[BuildModel]>,
    /// How many more builds there are than [`MAX_BUILDS`](super::tasks::MAX_BUILDS).
    pub left_out: usize,
    /// Its files could not be listed, and nothing is known.
    pub failed: Option<RepoProbeError>,
    /// What tells the changes that the look at them does not read.
    pub looked_at: Arc<LookedAt>,
}

impl ViewModels {
    /// The innermost build that `file` is in.
    #[must_use]
    pub fn build_of(&self, file: &RelPath) -> Option<&BuildModel> {
        let known = |dir: &str| self.builds.iter().find(|build| &*build.dir == dir);
        let (dir, _) = innermost(file, |dir| known(dir).map(|build| &*build.dir))?;
        known(dir)
    }
}

/// What is known of every view that was looked at.
pub type Models = BTreeMap<FileUri, Arc<ViewModels>>;

/// A model that was read.
#[derive(Debug)]
struct Kept {
    stamp: FileStat,
    is: Result<Usable, ModelRefused>,
}

#[derive(Debug, Clone)]
struct Usable {
    tasks: Arc<CompileTasks>,
    outside: Arc<OutsideChanges>,
}

impl Usable {
    fn model(&self) -> &Arc<ProjectModel> {
        self.tasks.model()
    }
}

/// A build in one worktree, as the last run saw it.
#[derive(Debug)]
struct SeenBuild {
    files: Arc<Seen>,
    /// Of the model that is current; as they were last known while none is.
    sources: Arc<UnlistedSources>,
    unrepresentable: u64,
    /// The models it was compared with, and what came of it.
    against: Vec<(FileUri, FileStat, Standing)>,
}

/// A view, as the last run left it.
#[derive(Debug, Default)]
struct SeenView {
    builds: BTreeMap<Box<str>, SeenBuild>,
    /// Where its models may have been made.
    candidates: BTreeSet<FileUri>,
    /// It had no model when the last one had been written then.
    without_since: Option<FileSeen>,
    found: Arc<ViewModels>,
}

/// What one run read already.
#[derive(Default)]
struct ThisRun {
    checked: BTreeSet<FileUri>,
    whole: BTreeMap<FileUri, ModelRun>,
}

/// Reads models and compares them.
#[derive(Debug)]
pub struct ModelReader<S, C, P, R> {
    looker: Looker<S, C, P>,
    probe: R,
    models: BTreeMap<FileUri, Kept>,
    views: BTreeMap<FileUri, SeenView>,
}

impl<S, C, P, R> ModelReader<S, C, P, R>
where
    S: ProjectModelSource,
    C: WallClock,
    P: BlockingPool,
    R: RepoProbe,
{
    /// One that has read nothing.
    pub const fn new(looker: Looker<S, C, P>, probe: R) -> Self {
        Self {
            looker,
            probe,
            models: BTreeMap::new(),
            views: BTreeMap::new(),
        }
    }

    /// How many bytes it keeps of the worktrees' files.
    #[must_use]
    pub fn held_bytes(&self) -> usize {
        let builds = self.views.values().flat_map(|view| view.builds.values());
        let of = |build: &SeenBuild| {
            let sources = build.sources.held_bytes();
            build.files.held_bytes().saturating_add(sources)
        };
        builds.map(of).sum()
    }

    /// Looks at the views `due`, of those that are `open`, and lets go of what belongs to none that is.
    /// A view that had no model is not listed again unless one was written since, anywhere, or `whole`:
    /// most repositories have none, and a listing is nearly all that a look costs.
    ///
    /// Pinned by: `crates/jfl-application/tests/project_model/reads.rs`.
    pub async fn run(
        &mut self,
        open: &BTreeSet<FileUri>,
        due: &[FileUri],
        whole: bool,
    ) -> Result<Models, ModelRefused> {
        let at = self.looker.clock.now();
        let written = self.looker.source.stamp_of_all().await?;
        let written = FileSeen::new(written, at, self.looker.granularity);
        self.views.retain(|root, _| open.contains(root));
        let mut this = ThisRun::default();
        let mut worktrees: BTreeMap<&FileUri, Worktree> = BTreeMap::new();
        for root in open {
            if let Ok(Some(worktree)) = self.probe.resolve(root).await {
                worktrees.insert(root, worktree);
            }
        }
        for root in due.iter().filter(|root| open.contains(root)) {
            let mut view = self.views.remove(root).unwrap_or_default();
            let none_since = |last: FileSeen| last.proves_unchanged(&written);
            if !whole && view.without_since.is_some_and(none_since) {
                self.views.insert(root.clone(), view);
                continue;
            }
            let found = match worktrees
                .get(root)
                .filter(|worktree| worktree.root == *root)
            {
                Some(worktree) => {
                    let others = worktrees.values().filter(|other| {
                        other.root != *root && other.common_dir == worktree.common_dir
                    });
                    let others: Vec<FileUri> = main_of(worktree)
                        .into_iter()
                        .chain(others.map(|other| other.root.clone()))
                        .collect();
                    self.view(worktree, &others, &mut view, &mut this).await?
                }
                None => failed(RepoProbeError::NotAWorktree),
            };
            let without = view.candidates.is_empty() && found.failed.is_none();
            view.without_since = without.then_some(written);
            view.found = Arc::new(found);
            self.views.insert(root.clone(), view);
        }
        let views = &self.views;
        let wanted = |of: &FileUri| views.values().any(|view| view.candidates.contains(of));
        self.models.retain(|of, _| wanted(of));
        let found = views
            .iter()
            .map(|(root, view)| (root.clone(), Arc::clone(&view.found)));
        Ok(found.collect())
    }

    async fn view(
        &mut self,
        worktree: &Worktree,
        others: &[FileUri],
        view: &mut SeenView,
        this: &mut ThisRun,
    ) -> Result<ViewModels, ModelRefused> {
        let all = match self.probe.all_files(worktree).await {
            Ok(all) => Arc::new(all),
            Err(error) => return Ok(failed(error)),
        };
        let listed = Arc::clone(&all);
        let of = move || BuildRoots::of(&listed.files);
        let mut roots = self.looker.pool.run(of).await?;
        view.candidates.clear();
        let mut candidates: BTreeMap<Box<str>, Vec<FileUri>> = BTreeMap::new();
        let mut models: BTreeMap<Box<str>, Arc<ProjectModel>> = BTreeMap::new();
        for dir in roots.roots() {
            let found = self.candidates(&worktree.root, others, dir, this).await?;
            view.candidates.extend(found.iter().cloned());
            if let Some(model) = found.iter().find_map(|of| self.usable(of)) {
                models.insert(dir.into(), Arc::clone(model.model()));
            }
            candidates.insert(dir.into(), found);
        }
        // An included build is in the model of the one that includes it.
        roots.join_included(&models);
        let mut last = core::mem::take(&mut view.builds);
        let mut builds = Vec::new();
        let mut looked_at: Vec<WithIncluded> = Vec::new();
        for dir in roots.roots() {
            let of = candidates.remove(dir).unwrap_or_default();
            let root = below(&worktree.root, dir);
            let models = of.iter().filter_map(|of| self.usable(of));
            let parts = Parts::of(models.map(|usable| &**usable.model()));
            let included = parts.builds().into();
            let mut saw = Arc::default();
            let state = match root {
                Some(root) if of.iter().any(|of| self.usable(of).is_some()) => {
                    let listed = {
                        let (all, dir) = (Arc::clone(&all), Box::<str>::from(dir));
                        move || Arc::new(Listed::below(&all, &dir))
                    };
                    let listed = self.looker.pool.run(listed).await?;
                    let last = last.remove(dir);
                    let (seen, state) = self.build(&root, &listed, &of, parts, last, this).await?;
                    saw = Arc::clone(&seen.files);
                    view.builds.insert(dir.into(), seen);
                    state
                }
                _ => self.refused(&of),
            };
            looked_at.push((dir.into(), included, saw));
            builds.push(BuildModel {
                dir: dir.into(),
                model: state,
            });
        }
        Ok(ViewModels {
            builds: builds.into_boxed_slice(),
            left_out: roots.left_out(),
            failed: None,
            looked_at: Arc::new(LookedAt::new(looked_at)),
        })
    }

    /// The builds whose model may serve the one in `dir`: those that have one.
    async fn candidates(
        &mut self,
        own: &FileUri,
        others: &[FileUri],
        dir: &str,
        this: &mut ThisRun,
    ) -> Result<Vec<FileUri>, ModelRefused> {
        let own = below(own, dir);
        let mut found: Vec<FileUri> = Vec::new();
        for of in own
            .iter()
            .cloned()
            .chain(others.iter().filter_map(|root| below(root, dir)))
        {
            if !found.contains(&of) && self.check(&of, this).await? {
                found.push(of);
            }
        }
        let made = |of: &FileUri| self.usable(of).map(|usable| usable.model().made_ms);
        // Its own first, then the newest; the refused ones last.
        found.sort_by_key(|of| (Some(of) != own.as_ref(), core::cmp::Reverse(made(of))));
        found.truncate(MAX_CANDIDATES);
        Ok(found)
    }

    fn usable(&self, of: &FileUri) -> Option<&Usable> {
        self.models.get(of)?.is.as_ref().ok()
    }

    fn refused(&self, of: &[FileUri]) -> BuildModelState {
        let refused = of.iter().find_map(|of| {
            let why = self.models.get(of)?.is.as_ref().err()?.clone();
            Some(BuildModelState::Refused {
                of: of.clone(),
                why,
            })
        });
        refused.unwrap_or(BuildModelState::Missing)
    }

    /// Whether the build at `of` has a model, usable or not; reads it where its file is another than
    /// last time.
    async fn check(&mut self, of: &FileUri, this: &mut ThisRun) -> Result<bool, ModelRefused> {
        if !this.checked.insert(of.clone()) {
            return Ok(self.models.contains_key(of));
        }
        let Some(stamp) = self.looker.source.stamp(of).await? else {
            self.models.remove(of);
            return Ok(false);
        };
        if self.models.get(of).is_none_or(|kept| kept.stamp != stamp) {
            self.models.remove(of);
            let kept = match self.looker.source.read(of).await {
                Ok(None) => return Ok(false),
                Err(ModelRefused::Interrupted) => return Err(ModelRefused::Interrupted),
                Err(why) => Kept {
                    stamp,
                    is: Err(why),
                },
                Ok(Some(run)) => {
                    let usable = self.usable_with(Arc::clone(&run.model)).await?;
                    let stamp = run.stamp;
                    this.whole.insert(of.clone(), run);
                    Kept {
                        stamp,
                        is: Ok(usable),
                    }
                }
            };
            self.models.insert(of.clone(), kept);
        } else if let Some(usable) = self.usable(of) {
            // The model is as it was; the JARs and the user's settings may not be.
            let model = Arc::clone(usable.model());
            let outside = self.looker.source.outside(Arc::clone(&model)).await?;
            if self
                .usable(of)
                .is_some_and(|usable| *usable.outside != outside)
            {
                let usable = self.table(model, outside).await?;
                if let Some(kept) = self.models.get_mut(of) {
                    kept.is = Ok(usable);
                }
            }
        }
        Ok(true)
    }

    async fn usable_with(&self, model: Arc<ProjectModel>) -> Result<Usable, ModelRefused> {
        let outside = self.looker.source.outside(Arc::clone(&model)).await?;
        self.table(model, outside).await
    }

    async fn table(
        &self,
        model: Arc<ProjectModel>,
        outside: OutsideChanges,
    ) -> Result<Usable, ModelRefused> {
        let table = move || Usable {
            tasks: Arc::new(CompileTasks::of(model, &outside.entries)),
            outside: Arc::new(outside),
        };
        Ok(self.looker.pool.run(table).await?)
    }

    /// What the model of `of` rests on: read again, unless this run did.
    async fn inputs(
        &mut self,
        of: &FileUri,
        this: &mut ThisRun,
    ) -> Result<Option<Arc<RunInputs>>, ModelRefused> {
        if !this.whole.contains_key(of) {
            let stamp = self.models.get(of).map(|kept| kept.stamp);
            match self.looker.source.read(of).await {
                Err(ModelRefused::Interrupted) => return Err(ModelRefused::Interrupted),
                Ok(Some(run)) if Some(run.stamp) == stamp => {
                    this.whole.insert(of.clone(), run);
                }
                // Another run of the script ended since it was checked.
                _ => {
                    this.checked.remove(of);
                    self.check(of, this).await?;
                }
            }
        }
        Ok(this.whole.get(of).map(|run| Arc::clone(&run.inputs)))
    }

    /// Looks at the build at `root` and compares it with the models of the builds `of`, until one is
    /// current.
    async fn build(
        &mut self,
        root: &FileUri,
        listed: &Arc<Listed>,
        of: &[FileUri],
        parts: Arc<Parts>,
        last: Option<SeenBuild>,
        this: &mut ThisRun,
    ) -> Result<(SeenBuild, BuildModelState), ModelRefused> {
        let was = last.as_ref().map(|last| &last.files);
        let mut sources = last
            .as_ref()
            .map_or_else(Arc::default, |last| Arc::clone(&last.sources));
        let files = self.looker.look(root, listed, parts, was).await?;
        let known = last
            .filter(|last| {
                Arc::ptr_eq(&last.files, &files) && last.unrepresentable == listed.unrepresentable()
            })
            .map_or_else(Vec::new, |last| last.against);

        let mut against = Vec::new();
        let mut told: Option<BuildModelState> = None;
        for of in of {
            let known = self.models.get(of).and_then(|kept| {
                let same = |(at, stamp, _): &&_| at == of && *stamp == kept.stamp;
                known
                    .iter()
                    .find(same)
                    .map(|(_, _, standing)| standing.clone())
            });
            let inputs = match known {
                Some(_) => None,
                None => self.inputs(of, this).await?,
            };
            let Some(Kept {
                stamp,
                is: Ok(usable),
            }) = self.models.get(of)
            else {
                continue;
            };
            let (stamp, usable) = (*stamp, usable.clone());
            let of_files = match (known, inputs) {
                (Some(standing), _) => standing,
                (None, None) => continue,
                (None, Some(inputs)) => {
                    let (model, listed, files) = (
                        Arc::clone(usable.model()),
                        Arc::clone(listed),
                        Arc::clone(&files),
                    );
                    let compare = move || standing(&model, &inputs, &listed, &files);
                    self.looker.pool.run(compare).await?
                }
            };
            against.push((of.clone(), stamp, of_files.clone()));
            let standing = of_files.with_settings(&usable.outside.user);
            let is_current = standing == Standing::Current;
            if is_current && usable.tasks.open_version().is_none() {
                let model = Arc::clone(usable.model());
                let found = self.looker.sources(root, listed, &model, &sources).await?;
                sources = Arc::new(found);
            }
            if is_current || told.is_none() {
                told = Some(BuildModelState::Read {
                    changed_jars: usable.outside.entries.len(),
                    unwatched: Unwatched::new(
                        root.clone(),
                        Arc::clone(&files),
                        Arc::clone(usable.model()),
                        stamp,
                    )
                    .with_sources(Arc::clone(&sources)),
                    tasks: usable.tasks,
                    standing,
                });
            }
            if is_current {
                break;
            }
        }
        let seen = SeenBuild {
            files,
            sources,
            unrepresentable: listed.unrepresentable(),
            against,
        };
        Ok((seen, told.unwrap_or(BuildModelState::Missing)))
    }
}

/// Nothing is known.
fn failed(error: RepoProbeError) -> ViewModels {
    ViewModels {
        failed: Some(error),
        ..ViewModels::default()
    }
}

/// The main worktree of the repository of `worktree`, where it is a linked one.
fn main_of(worktree: &Worktree) -> Option<FileUri> {
    let root = worktree.common_dir.path().strip_suffix("/.git")?;
    let root = FileUri::from_path(root).ok()?;
    (worktree.kind == WorktreeKind::Linked).then_some(root)
}

fn below(root: &FileUri, dir: &str) -> Option<FileUri> {
    if dir.is_empty() {
        return Some(root.clone());
    }
    root.join(&RelPath::new(dir).ok()?).ok()
}
