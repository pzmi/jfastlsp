//! The cached JARs beside the views (PROJ-11, plan §5.8): when they are read, and the table that the likely definitions
//! ask.
//!
//! One job at a time reads them, a task of the daemon's runtime whose work runs on the blocking pool, but for
//! counting between two JARs, so no request, tick or shutdown waits for a disk or a long list. It is started once every file of a view is read, and again when the
//! view's `HEAD` or one of its build scripts changed. What it found is taken before the next request and on each tick.
//! Until then a likely definition is as it is with no JAR, and an import that leaves its source root is likely: a JAR may
//! have the class (PREC-26).
//!
//! **A build that fetches a new version** changes neither, so its JARs are read with the next such change. Nothing
//! watches the caches and no timer reads them.
//!
//! **What a current model of the build names** is read too, wherever it is (PROJ-02): when the model is new, and when an answer that would
//! rest on it found another file in a JAR's place. One that was just written is read again on the next tick.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::PathBuf;
use std::sync::Arc;

use jfl_adapter_classfile::JarIndexer;
use jfl_adapter_fs::{FsConfig, FsLibraryFiles};
use jfl_application::languages::BUILD_SCRIPT_SUFFIXES;
use jfl_application::library_names::{LibraryNames, LibraryReader, Wanted};
use jfl_application::library_report::{LibraryReport, NamedFew};
use jfl_application::{
    BlockingPool as _, FileSeen, GitObserved, JarStat, NameResolvers, Published, QueryCache,
    Summary, WallClock as _,
};
use jfl_domain::{FileUri, Generation, ObjectId, RelPath, SyntaxKey};
use jfl_protocol::messages::{LibrariesStatus, NamedLibraries, NamedPath, NamedPaths};
use tokio::task::JoinSet;

use super::ports::{SystemClock, TokioPool};
use super::views::Engine;

type Reader = LibraryReader<FsLibraryFiles<TokioPool>, JarIndexer>;
type Index = Arc<Published<FileSeen, GitObserved, Summary>>;

/// The caches' directories by the variables that `var` reads; none that is not absolute.
pub(super) fn roots(var: impl Fn(&str) -> Option<OsString>) -> Vec<PathBuf> {
    let absolute = |name: &str| var(name).map(PathBuf::from).filter(|p| p.is_absolute());
    let home = absolute("HOME");
    let gradle = absolute("GRADLE_USER_HOME").or_else(|| Some(home.as_ref()?.join(".gradle")));
    let gradle = gradle.map(|home| home.join("caches/modules-2/files-2.1"));
    let maven = home.map(|home| home.join(".m2/repository"));
    gradle.into_iter().chain(maven).collect()
}

/// What of a view decides whether the JARs are read again: the keys of its build scripts, and its `HEAD`.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Basis {
    head: Option<ObjectId>,
    scripts: BTreeMap<RelPath, Option<SyntaxKey>>,
}

/// A view that was asked about.
#[derive(Debug, Default)]
struct Seen {
    /// The commit it was at when last asked about.
    head: Option<ObjectId>,
    /// That commit and the generation when it was last looked at.
    looked: Option<(Option<ObjectId>, Generation)>,
    /// What the last run it was due for was made on.
    basis: Option<Basis>,
    /// `None` before a run that ended well read it: the next run does.
    wanted: Option<Arc<Wanted>>,
    /// The JARs that the models of its builds name.
    jars: Arc<Jars>,
}

/// JARs, with what the models say of each.
pub(super) type Jars = BTreeMap<FileUri, Option<JarStat>>;

/// What a run gives back.
struct Done {
    reader: Reader,
    wanted: Vec<(FileUri, Arc<Wanted>)>,
    names: LibraryNames,
    report: LibraryReport,
    /// A JAR was written as it began, and the next run may know it.
    again: bool,
}

/// The JARs' table, and what fills it.
pub(super) struct Libraries {
    pool: TokioPool,
    roots: Vec<FileUri>,
    /// `None` while a run has it.
    reader: Option<Reader>,
    /// What a run gives back; `None` when it failed inside.
    running: JoinSet<Option<Done>>,
    views: BTreeMap<FileUri, Seen>,
    /// Whether a view was asked about since the views were last looked at.
    look: bool,
    status: Option<LibrariesStatus>,
}

impl Libraries {
    /// The JARs below `roots`.
    pub(super) fn new(pool: TokioPool, roots: &[PathBuf]) -> Self {
        let roots: Vec<FileUri> = roots
            .iter()
            .filter_map(|root| FileUri::from_path(root.to_str()?).ok())
            .collect();
        let reader = Some(reader(&pool, &roots));
        Self {
            pool,
            roots,
            reader,
            running: JoinSet::new(),
            views: BTreeMap::new(),
            look: false,
            status: None,
        }
    }

    /// Says that a request was bound to `view`, at the commit `head`.
    pub(super) fn asked(&mut self, view: &FileUri, head: Option<ObjectId>) {
        match self.views.get_mut(view) {
            Some(seen) => seen.head = head,
            None => {
                let seen = Seen {
                    head,
                    ..Seen::default()
                };
                self.views.insert(view.clone(), seen);
            }
        }
        self.look = true;
    }

    /// Says which JARs the current models of `view` name.
    ///
    /// Pinned by: `daemon::views::tests::should_prove_a_test_s_use_by_the_model_until_something_changed_when_a_model_is_current`.
    pub(super) fn named(&mut self, view: &FileUri, jars: Jars) {
        if let Some(seen) = self.views.get_mut(view)
            && *seen.jars != jars
        {
            seen.jars = Arc::new(jars);
            self.again(view);
        }
    }

    /// Says that one of the JARs of `view` is another file than was read, or was not read: all are looked at again.
    pub(super) fn again(&mut self, view: &FileUri) {
        if let Some(seen) = self.views.get_mut(view) {
            (seen.looked, seen.basis) = (None, None);
            self.look = true;
        }
    }

    /// Whether what a run will say is not known yet.
    pub(super) fn is_reading(&self) -> bool {
        !self.running.is_empty() || self.views.values().any(|seen| seen.basis.is_none())
    }

    /// Lets go of the view of `root`, which is closed.
    pub(super) fn forget(&mut self, root: &FileUri) {
        self.views.remove(root);
    }

    /// Tells the queries of `cache` that JARs are there to be read, if there are caches.
    pub(super) fn await_in(&self, cache: &QueryCache) {
        if !self.roots.is_empty() {
            cache.set_libraries(Arc::new(LibraryNames::awaited()));
        }
    }

    /// How much is known; `None` before the first run ended.
    pub(super) fn status(&self) -> Option<LibrariesStatus> {
        self.status.clone()
    }

    /// Takes what a run found, if one ended, for the definitions of `cache`. It waits for nothing.
    ///
    /// **A run that panicked** is counted in `status`, and the table stays as it was. It took the reader along: a new one,
    /// which has read nothing, is there for the next run, which the next change starts and not the failure.
    ///
    /// Pinned by: `daemon::libraries::tests::should_count_the_failure_and_run_again_when_a_run_panics`.
    pub(super) fn take(&mut self, cache: &QueryCache) {
        let Some(ended) = self.running.try_join_next() else {
            return;
        };
        let failed_runs = self.status.as_ref().map_or(0, |status| status.failed_runs);
        let Ok(Some(done)) = ended else {
            self.reader = Some(reader(&self.pool, &self.roots));
            self.status = Some(LibrariesStatus {
                failed_runs: failed_runs.saturating_add(1),
                ..self.status.take().unwrap_or_default()
            });
            return;
        };
        for (view, wanted) in done.wanted {
            if let Some(seen) = self.views.get_mut(&view) {
                seen.wanted = Some(wanted);
            }
        }
        if done.again {
            let with_jars = self.views.iter().filter(|(_, seen)| !seen.jars.is_empty());
            let with_jars: Vec<FileUri> = with_jars.map(|(view, _)| view.clone()).collect();
            for view in with_jars {
                self.again(&view);
            }
        }
        let counts = done.names.counts();
        let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        self.status = Some(LibrariesStatus {
            jars: count(counts.jars),
            unread_jars: count(counts.unread_jars),
            types: count(counts.types),
            whole_types: count(counts.whole_types),
            unread_types: count(counts.unread_types),
            passed_over: u32::try_from(counts.passed_over).unwrap_or(u32::MAX),
            cut: counts.cut,
            failed_runs,
            unread_aars: u32::try_from(counts.unread_aars).unwrap_or(u32::MAX),
            named: Some(named(done.report)),
        });
        // The last table may take a while to let go of.
        let last = cache.set_libraries(Arc::new(done.names));
        drop(self.pool.run(move || drop(last)));
        self.reader = Some(done.reader);
    }

    /// Starts a run where a view that is wholly read needs one, unless one is under way: the views are then looked at
    /// again after it.
    pub(super) fn start(&mut self, engine: &Engine, resolvers: &Arc<dyn NameResolvers>) {
        if !self.look || self.reader.is_none() {
            return;
        }
        if self.roots.is_empty() && self.views.values().all(|seen| seen.jars.is_empty()) {
            self.look = false;
            return;
        }
        self.look = false;
        let mut due: Vec<(FileUri, Index, Arc<Jars>)> = Vec::new();
        for (root, seen) in &mut self.views {
            let Some(view) = engine.registry().view(root) else {
                continue;
            };
            let published = &view.published;
            if engine.unread(root) > 0 {
                // Its last slice comes with no request.
                self.look = true;
                continue;
            }
            let now = Some((seen.head, published.generation));
            if seen.looked == now {
                continue;
            }
            seen.looked = now;
            let basis = Some(Basis {
                head: seen.head,
                scripts: scripts(published),
            });
            if seen.basis != basis {
                seen.basis = basis;
                due.push((root.clone(), Arc::clone(published), Arc::clone(&seen.jars)));
            }
        }
        if due.is_empty() {
            return;
        }
        // Those of a run that failed.
        for (root, seen) in &self.views {
            let is_due = due.iter().any(|(due, ..)| due == root);
            if !is_due && seen.basis.is_some() && seen.wanted.is_none() {
                let view = engine.registry().view(root);
                due.extend(view.map(|view| {
                    (
                        root.clone(),
                        Arc::clone(&view.published),
                        Arc::clone(&seen.jars),
                    )
                }));
            }
        }
        let Some(mut reader) = self.reader.take() else {
            return;
        };
        let views = self.views.keys();
        let views = views.filter_map(|root| engine.registry().view(root));
        let views: Vec<Index> = views.map(|view| Arc::clone(&view.published)).collect();
        let is_due = |root: &FileUri| due.iter().any(|(due, ..)| due == root);
        let others = self.views.iter().filter(|(root, _)| !is_due(root));
        let mut others: Vec<Arc<Wanted>> =
            others.filter_map(|(_, seen)| seen.wanted.clone()).collect();
        // Each once: many views have the same.
        others.sort_by_key(Arc::as_ptr);
        others.dedup_by(|a, b| Arc::ptr_eq(a, b));
        let (pool, resolvers) = (self.pool.clone(), Arc::clone(resolvers));
        self.running.spawn_on(
            async move {
                let asked = pool.run(move || {
                    let mut kept = others;
                    let of = |(root, index, jars): (FileUri, Index, Arc<Jars>)| {
                        let mut wanted = wanted(&index, &*resolvers);
                        wanted.jars = jars.keys().cloned().collect();
                        (root, shared(&mut kept, wanted))
                    };
                    let wanted: Vec<_> = due.into_iter().map(of).collect();
                    let mut all = Wanted::default();
                    for of in &kept {
                        all.types.extend(of.types.iter().cloned());
                        all.packages.extend(of.packages.iter().cloned());
                        all.jars.extend(of.jars.iter().cloned());
                    }
                    (wanted, all)
                });
                let (wanted, all) = asked.await.ok()?;
                let began = SystemClock.now();
                let names = reader.read(&pool, all).await.ok()?;
                let (names, again) = names.settled(began);
                let made = pool.run(move || {
                    let copied = reader.copied(views.iter().flat_map(top_types));
                    let report = reader.report(&copied);
                    (reader, report)
                });
                let (reader, report) = made.await.ok()?;
                Some(Done {
                    reader,
                    wanted,
                    names,
                    report,
                    again,
                })
            },
            self.pool.handle(),
        );
    }
}

/// A reader of the JARs below `roots` that has read none yet.
fn reader(pool: &TokioPool, roots: &[FileUri]) -> Reader {
    let files = FsLibraryFiles::new(pool.clone(), FsConfig::default());
    LibraryReader::new(files, JarIndexer, roots.to_vec())
}

/// `report` as the protocol has it.
fn named(report: LibraryReport) -> NamedLibraries {
    let paths = |few: NamedFew| {
        let first = few.first.into_iter().map(|named| NamedPath {
            path: named.path,
            because: named.because,
        });
        NamedPaths {
            first: first.collect(),
            more: u32::try_from(few.more).unwrap_or(u32::MAX),
        }
    };
    NamedLibraries {
        imports: report.imports.map(str::to_owned),
        unread: paths(report.unread),
        copies: paths(report.copies),
        not_followed: paths(report.not_followed),
    }
}

/// The types at the top of the files of `index` that are in a package, named as class files name them.
fn top_types(index: &Index) -> impl Iterator<Item = String> {
    let summaries = index
        .index
        .values()
        .filter_map(|entry| match &entry.summary {
            Some(Summary::Indexed { summary, .. }) => Some(summary),
            _ => None,
        });
    summaries.flat_map(|summary| {
        let package = summary.package().map(|package| package.replace('.', "/"));
        let types = summary.declarations();
        let types = types.filter(|(_, d)| d.parent.is_none() && d.kind.is_type());
        types.filter_map(move |(_, d)| {
            Some(format!("{}/{}", package.as_ref()?, summary.str(d.name)))
        })
    })
}

/// The build scripts of `index`, by the keys of what they say.
fn scripts(index: &Index) -> BTreeMap<RelPath, Option<SyntaxKey>> {
    let is_script = |path: &RelPath| {
        let name = path.as_str();
        BUILD_SCRIPT_SUFFIXES.iter().any(|end| name.ends_with(end))
    };
    let scripts = index.index.iter().filter_map(|(path, entry)| {
        let Some(Summary::Other { key, .. }) = &entry.summary else {
            return None;
        };
        is_script(path).then(|| (path.clone(), *key))
    });
    scripts.collect()
}

/// `names`, or those of `kept` that are the same: the worktrees of a repository ask for much the same types.
///
/// Pinned by: `daemon::libraries::tests::should_keep_the_names_once_when_two_views_ask_for_the_same`.
fn shared(kept: &mut Vec<Arc<Wanted>>, names: Wanted) -> Arc<Wanted> {
    if let Some(same) = kept.iter().find(|kept| ***kept == names) {
        return Arc::clone(same);
    }
    let names = Arc::new(names);
    kept.push(Arc::clone(&names));
    names
}

/// The library types that the files of `index` ask for, and their packages.
fn wanted(index: &Index, resolvers: &dyn NameResolvers) -> Wanted {
    let summaries = index
        .index
        .values()
        .filter_map(|entry| match &entry.summary {
            Some(Summary::Indexed { summary, .. }) => Some(summary),
            _ => None,
        });
    let mut wanted = Wanted::default();
    let mut last = None;
    for summary in summaries {
        let types = resolvers.library_types(summary).into_iter();
        wanted.types.extend(types.map(String::into_boxed_str));
        // The files of a directory follow each other, and mostly name one package.
        let package = summary.package();
        if last != package {
            let new = package.map(|package| package.replace('.', "/").into());
            wanted.packages.extend(new);
            last = package;
        }
    }
    wanted
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    #[test]
    fn should_count_the_failure_and_run_again_when_a_run_panics() {
        // given: a run that took the reader, as each does, and one that failed inside
        let runtime = super::super::ports::runtime().unwrap();
        let entered = runtime.enter();
        let pool = TokioPool::current().unwrap();
        drop(entered);
        let cache = QueryCache::new(crate::languages::resolvers());
        let mut libraries = Libraries::new(pool, &[PathBuf::from("/none")]);
        let mut after = Vec::new();
        for panics in [true, false] {
            libraries.reader = None;
            let run = async move {
                assert!(!panics, "a run that breaks");
                None
            };
            libraries.running.spawn_on(run, runtime.handle());
            // when
            runtime.block_on(async { tokio::task::yield_now().await });
            libraries.take(&cache);
            let failed = libraries.status().map(|status| status.failed_runs);
            after.push((failed, libraries.reader.is_some()));
        }
        // then: a reader for the next run each time
        assert_eq!(after, [(Some(1), true), (Some(2), true)]);
    }

    #[test]
    fn should_keep_the_names_once_when_two_views_ask_for_the_same() {
        // given
        let asked = [["lib/A", "lib/B"], ["lib/A", "lib/B"], ["lib/A", "lib/C"]];
        let mut kept = Vec::new();
        // when
        let views = asked.map(|types| {
            let packages = ["p"].map(Box::from).into();
            let types = types.map(Box::from).into();
            let jars = BTreeSet::new();
            shared(
                &mut kept,
                Wanted {
                    types,
                    packages,
                    jars,
                },
            )
        });
        // then
        let [one, same, other] = &views;
        assert!(Arc::ptr_eq(one, same) && !Arc::ptr_eq(one, other));
        assert_eq!(kept.len(), 2);
    }

    #[test]
    fn should_look_in_the_user_s_caches_when_the_environment_names_them() {
        // given: Gradle's own variable, and none that is not absolute
        let cases = [
            (Some("/h"), Some("/g")),
            (Some("/h"), None),
            (Some("/h"), Some("g")),
            (None, Some("/g")),
            (Some("h"), None),
        ];
        // when
        let found = cases.map(|(home, gradle)| {
            let var = |name: &str| match name {
                "HOME" => home.map(OsString::from),
                "GRADLE_USER_HOME" => gradle.map(OsString::from),
                _ => None,
            };
            roots(var)
        });
        // then
        let gradle = |home: &str| PathBuf::from(home).join("caches/modules-2/files-2.1");
        let maven = PathBuf::from("/h/.m2/repository");
        let own = vec![gradle("/h/.gradle"), maven.clone()];
        let want = [
            vec![gradle("/g"), maven],
            own.clone(),
            own,
            vec![gradle("/g")],
            Vec::new(),
        ];
        assert_eq!(found, want);
    }
}
