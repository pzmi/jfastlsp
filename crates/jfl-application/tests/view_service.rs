//! Component tests of the view service (IDX-09): the shell over the registry, driven over the
//! testkit's fakes (a fake tree, a scripted repository, an in-memory store, a fake wall clock).

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::Poll;
use std::time::Duration;

use jfl_application::project_model::current::LookedAt;
use jfl_application::source_tree::{
    FileStat, FsKind, Hint, Hints, Links, ListMode, Listing, LookAbove, MTime, ReadBytes,
    RootsSeen, SourceTree, SourceTreeError, WatchErrorKind,
};
use jfl_application::syntax_indexer::{GrammarId, Indexed, SyntaxIndexError, SyntaxIndexer};
use jfl_application::view_service::UNHEARD_CAP;
use jfl_application::{
    Answer, CountingClock, GitFile, Look, NameRules, RepoProbe, RepoProbeError, RootSeen,
    ServiceConfig, ServiceError, Standing, Summary, SummaryStore, ViewError, ViewService,
    WallClock,
};
use jfl_domain::Language;
use jfl_domain::{
    FileSummary, FileUri, IncompleteReason, ModuleName, RelPath, SummaryBuilder, UnheardKind,
};
use jfl_testkit::exec::block_on;
use jfl_testkit::fakes::clock::FakeWallClock;
use jfl_testkit::fakes::hasher::FnvHasher;
use jfl_testkit::fakes::repo_probe::FakeRepoProbe;
use jfl_testkit::fakes::source_tree::{FakeSourceTree, FakeWatch};
use jfl_testkit::fakes::summary_store::{Backing, MemorySummaryStore};

#[cfg(test)]
mod given {
    use super::*;

    /// Summarises any file to an empty summary, refuses one that starts with `BAD`, and counts calls. One that starts with
    /// `TOLD` has a syntax error with a diagnostic, one with `LOST` one on its third line that the parser does not see, and one
    /// with `BOTH` both.
    #[derive(Debug, Clone, Default)]
    pub(crate) struct Indexer(pub(crate) Arc<AtomicUsize>);

    impl SyntaxIndexer for Indexer {
        fn language(&self) -> Language {
            Language::Java
        }

        fn grammar(&self) -> GrammarId {
            GrammarId {
                name: "test-grammar",
                version: "1.0.0",
            }
        }

        fn summariser_version(&self) -> jfl_domain::RaisedBy {
            jfl_domain::RaisedBy::card("T-1")
        }

        fn index(
            &self,
            bytes: Vec<u8>,
        ) -> impl Future<Output = Result<Indexed, SyntaxIndexError>> + Send {
            self.0.fetch_add(1, Ordering::Relaxed);
            let starts = |with: &[&[u8]]| with.iter().any(|start| bytes.starts_with(start));
            core::future::ready(if starts(&[b"BAD"]) {
                Err(SyntaxIndexError::TooMuchWork)
            } else {
                let unreported = starts(&[b"LOST", b"BOTH"]).then_some(2);
                Ok(Indexed {
                    summary: SummaryBuilder::new(Language::Java)
                        .finish()
                        .with_unreported_error(unreported),
                    diagnostics: Vec::new(),
                    diagnostics_dropped: u32::from(starts(&[b"TOLD", b"BOTH"])),
                })
            })
        }
    }

    pub(crate) type Service<T = FakeSourceTree> =
        ViewService<T, FakeRepoProbe, Indexer, MemorySummaryStore, FakeWallClock, FnvHasher>;

    /// One repository at `/w/m`, its files written to the tree and committed; the tree's root is `/w`.
    #[derive(Clone)]
    pub(crate) struct World {
        pub(crate) tree: FakeSourceTree,
        pub(crate) probe: FakeRepoProbe,
        pub(crate) indexer: Indexer,
        pub(crate) backing: Backing,
    }

    pub(crate) const MAIN: &str = "/w/m";
    pub(crate) const NESTED: &str = "/w/m/.claude/worktrees/n";

    pub(crate) fn uri(path: &str) -> FileUri {
        FileUri::from_path(path).unwrap()
    }

    pub(crate) fn rel(path: &str) -> RelPath {
        RelPath::new(path).unwrap()
    }

    impl World {
        pub(crate) fn new(files: &[(&str, &[u8])]) -> Self {
            Self::with_capacity(files, 1024)
        }

        pub(crate) fn with_capacity(files: &[(&str, &[u8])], hint_capacity: usize) -> Self {
            let tree = FakeSourceTree::new(uri("/w"), hint_capacity);
            let probe = FakeRepoProbe::new();
            for (path, bytes) in files {
                tree.write(&format!("m/{path}"), bytes).unwrap();
            }
            tree.write("m/.git/HEAD", b"ref: refs/heads/main").unwrap();
            probe.init(&uri(MAIN), files).unwrap();
            Self {
                tree,
                probe,
                indexer: Indexer::default(),
                backing: Backing::new(),
            }
        }

        pub(crate) fn nested(&self, files: &[(&str, &[u8])]) {
            self.probe
                .add_worktree(&uri(MAIN), &uri(NESTED), "agent")
                .unwrap();
            self.tree
                .write("m/.claude/worktrees/n/.git", b"gitdir: x")
                .unwrap();
            for (path, bytes) in files {
                self.tree
                    .write(&format!("m/.claude/worktrees/n/{path}"), bytes)
                    .unwrap();
                self.probe
                    .write(&uri(&format!("{NESTED}/{path}")), bytes)
                    .unwrap();
            }
        }

        /// The nested worktree is deleted.
        pub(crate) fn delete_nested(&self) {
            self.tree.remove("m/.claude/worktrees/n").unwrap();
            self.probe.remove_worktree(&uri(NESTED)).unwrap();
        }

        /// The nested worktree is deleted and one holding `files` made at its path.
        pub(crate) fn make_again(&self, files: &[(&str, &[u8])]) {
            self.delete_nested();
            self.nested(files);
        }

        pub(crate) fn service(&self) -> Service {
            self.service_over(self.tree.clone())
        }

        /// A service that opens whole only views of at most `open_whole` files.
        pub(crate) fn deferring(&self, open_whole: usize) -> Service {
            let mut config = ServiceConfig::new("t1");
            config.open_whole = open_whole;
            self.service_with(self.tree.clone(), config)
        }

        /// A service over `tree` in place of the world's tree (a wrapper around it).
        pub(crate) fn service_over<T: SourceTree>(
            &self,
            tree: T,
        ) -> ViewService<T, FakeRepoProbe, Indexer, MemorySummaryStore, FakeWallClock, FnvHasher>
        {
            self.service_with(tree, ServiceConfig::new("t1"))
        }

        /// A service over `tree` whose clock is `clock`.
        pub(crate) fn service_clocked<T: SourceTree, C: WallClock + Clone>(
            &self,
            tree: T,
            clock: C,
        ) -> ViewService<T, FakeRepoProbe, Indexer, MemorySummaryStore, C, FnvHasher> {
            let store = MemorySummaryStore::open(
                self.backing.clone(),
                1 << 30,
                Arc::new(CountingClock::starting_at(1)),
            );
            ViewService::new(
                (tree, self.probe.clone(), self.indexer.clone(), store),
                clock,
                FnvHasher::default(),
                ServiceConfig::new("t1"),
            )
        }

        pub(crate) fn service_with<T: SourceTree>(
            &self,
            tree: T,
            config: ServiceConfig,
        ) -> ViewService<T, FakeRepoProbe, Indexer, MemorySummaryStore, FakeWallClock, FnvHasher>
        {
            let store = MemorySummaryStore::open(
                self.backing.clone(),
                1 << 30,
                Arc::new(CountingClock::starting_at(1)),
            );
            ViewService::new(
                (tree, self.probe.clone(), self.indexer.clone(), store),
                FakeWallClock::at(1_800_000_000),
                FnvHasher::default(),
                config,
            )
        }
    }

    pub(crate) fn ask(service: &mut Service, file: &str) -> Answer {
        block_on(service.request(&uri(file))).unwrap()
    }

    /// A request on the view of `/w/m` that names no file, finished; its paths come with it.
    pub(crate) fn ask_view<T: SourceTree>(service: &mut Service<T>) -> Answer {
        let answer = block_on(service.request_on_view(&uri("/w/m/.no-file"))).unwrap();
        service.finish(answer.id).unwrap();
        answer
    }

    /// The summary the answer's generation holds for `path`.
    pub(crate) fn summary_of(answer: &Answer, path: &str) -> Option<Summary> {
        answer
            .generation
            .index
            .get(&rel(path))
            .and_then(|e| e.summary.clone())
    }

    /// The summary the answer's generation holds for `path`, itself.
    pub(crate) fn held(answer: &Answer, path: &str) -> Arc<FileSummary> {
        match summary_of(answer, path) {
            Some(Summary::Indexed { summary, .. }) => summary,
            other => panic!("{path}: {other:?}"),
        }
    }

    pub(crate) fn indexed(world: &World) -> usize {
        world.indexer.0.load(Ordering::Relaxed)
    }

    pub(crate) fn reasons(answer: &Answer) -> Vec<IncompleteReason> {
        answer.completeness.reasons().to_vec()
    }

    /// The size of each file of the answer's generation that exists: the tests below give every
    /// version of a file its own.
    pub(crate) fn sizes(answer: &Answer) -> Vec<(String, u64)> {
        let files = answer.generation.index.iter();
        files
            .filter_map(|(path, e)| Some((path.as_str().to_owned(), e.seen.stat?.size)))
            .collect()
    }

    /// `m` with a nested repository at `sub`, both open and asked.
    pub(crate) fn nested_repository() -> (World, Service) {
        let world = World::new(&[("A.java", b"class A {}")]);
        world.tree.write("m/sub/.git", b"gitdir: x").unwrap();
        world.tree.write("m/sub/X.java", b"class X {}").unwrap();
        world
            .probe
            .add_worktree(&uri(MAIN), &uri("/w/m/sub"), "sub")
            .unwrap();
        let mut service = world.service();
        for file in ["/w/m/A.java", "/w/m/sub/X.java", "/w/m/A.java"] {
            let answer = ask(&mut service, file);
            service.finish(answer.id).unwrap();
        }
        (world, service)
    }

    /// `m` and its nested worktree, and `views` more worktrees below `m/hung`.
    pub(crate) fn with_views_on_a_mount(views: usize) -> (World, Vec<String>) {
        let world = super::main_and_nested();
        let mut files = Vec::new();
        for n in 0..views {
            let root = format!("m/hung/r{n}");
            for (path, bytes) in [(".git", "gitdir: x"), ("A.java", "class A {}")] {
                let path = format!("{root}/{path}");
                world.tree.write(&path, bytes.as_bytes()).unwrap();
            }
            let (at, name) = (uri(&format!("/w/{root}")), format!("r{n}"));
            world.probe.add_worktree(&uri(MAIN), &at, &name).unwrap();
            files.push(format!("/w/{root}/A.java"));
        }
        (world, files)
    }

    /// What an answer of a whole version of the nested worktree holds.
    pub(crate) fn version(files: &[(&str, &[u8])]) -> Vec<(String, u64)> {
        let size = |bytes: &[u8]| u64::try_from(bytes.len()).unwrap();
        files
            .iter()
            .map(|(p, b)| ((*p).to_owned(), size(b)))
            .collect()
    }

    /// The paths of the answer's generation, a build's `pom.xml` left out: it is no source, and stands in these trees for what
    /// it makes of the directories beside it.
    pub(crate) fn paths(answer: &Answer) -> Vec<String> {
        answer
            .generation
            .index
            .iter()
            .filter(|(p, e)| e.seen.stat.is_some() && p.file_name() != "pom.xml")
            .map(|(p, _)| p.as_str().to_owned())
            .collect()
    }

    /// The fake tree, whose watch refuses the blocking take: `try_next` panics, `next_ready` and
    /// `next` take from the fake's queue. The view service runs on the daemon's runtime thread, so
    /// it must take every hint through the async path, where the fs watch's `settle` and
    /// mount-table read run on the blocking pool (fnd §4.4 rule 3).
    pub(crate) struct AsyncTakesOnly(pub(crate) FakeSourceTree);

    /// [`AsyncTakesOnly`]'s watch.
    pub(crate) struct NoBlockingTake(FakeWatch);

    impl Hints for NoBlockingTake {
        fn uncovered(&self, dirs: &[RelPath]) -> Vec<RelPath> {
            self.0.uncovered(dirs)
        }
        fn try_next(&mut self) -> Option<Hint> {
            panic!("a blocking take of a hint on the runtime thread")
        }
        fn next_ready(&mut self) -> impl Future<Output = Option<Hint>> + Send {
            core::future::ready(self.0.try_next())
        }
        fn next(&mut self) -> impl Future<Output = Option<Hint>> + Send {
            self.0.next()
        }
    }

    impl SourceTree for AsyncTakesOnly {
        type Watch = NoBlockingTake;

        async fn stat_batch(
            &self,
            root: &FileUri,
            paths: Vec<RelPath>,
            links: Links,
        ) -> Vec<Result<Option<FileStat>, SourceTreeError>> {
            self.0.stat_batch(root, paths, links).await
        }

        async fn list(&self, root: &FileUri, mode: ListMode) -> Result<Listing, SourceTreeError> {
            self.0.list(root, mode).await
        }
        async fn read(
            &self,
            root: &FileUri,
            path: &RelPath,
            limit: usize,
        ) -> Result<ReadBytes, SourceTreeError> {
            self.0.read(root, path, limit).await
        }
        async fn stat(&self, root: &FileUri, path: &RelPath) -> Result<FileStat, SourceTreeError> {
            self.0.stat(root, path).await
        }
        async fn watch(&self, root: &FileUri) -> Result<NoBlockingTake, SourceTreeError> {
            self.0.watch(root).await.map(NoBlockingTake)
        }
        async fn filesystem(&self, root: &FileUri) -> Result<FsKind, SourceTreeError> {
            self.0.filesystem(root).await
        }
        async fn write_cookie(
            &self,
            root: &FileUri,
            name: &RelPath,
        ) -> Result<(), SourceTreeError> {
            self.0.write_cookie(root, name).await
        }
    }

    /// Where [`Stalls`] holds a request, so a test can drop it there.
    #[derive(Debug, Default)]
    pub(crate) struct Gates {
        /// Stall the take after the first hint taken.
        pub(crate) take: AtomicBool,
        /// Stall a stat of this path (under the view's root).
        pub(crate) stat: Mutex<Option<String>>,
        /// The hints taken while `take` is set.
        taken: AtomicUsize,
        /// Whether a request is stalled at a gate now.
        pub(crate) stalled: AtomicBool,
    }

    /// The fake tree, whose take and stat stall at [`Gates`]: a request future polled there stays
    /// pending until the test drops it.
    pub(crate) struct Stalls(pub(crate) FakeSourceTree, pub(crate) Arc<Gates>);

    /// [`Stalls`]'s watch.
    pub(crate) struct StallingWatch(FakeWatch, Arc<Gates>);

    impl Hints for StallingWatch {
        fn uncovered(&self, dirs: &[RelPath]) -> Vec<RelPath> {
            self.0.uncovered(dirs)
        }
        fn try_next(&mut self) -> Option<Hint> {
            self.0.try_next()
        }
        fn next_ready(&mut self) -> impl Future<Output = Option<Hint>> + Send {
            let gates = Arc::clone(&self.1);
            let stall = gates.take.load(Ordering::SeqCst) && gates.taken.load(Ordering::SeqCst) > 0;
            let mut hint = if stall { None } else { self.0.try_next() };
            if hint.is_some() && gates.take.load(Ordering::SeqCst) {
                gates.taken.fetch_add(1, Ordering::SeqCst);
            }
            core::future::poll_fn(move |_| {
                if stall {
                    gates.stalled.store(true, Ordering::SeqCst);
                    Poll::Pending
                } else {
                    Poll::Ready(hint.take())
                }
            })
        }
        fn next(&mut self) -> impl Future<Output = Option<Hint>> + Send {
            self.0.next()
        }
    }

    impl SourceTree for Stalls {
        type Watch = StallingWatch;

        async fn root_seen(&self, root: &FileUri) -> Result<RootSeen, SourceTreeError> {
            self.0.root_seen(root).await
        }
        fn roots_seen(&self, roots: Vec<FileUri>) -> RootsSeen {
            self.0.roots_seen(roots)
        }

        async fn stat_batch(
            &self,
            root: &FileUri,
            paths: Vec<RelPath>,
            links: Links,
        ) -> Vec<Result<Option<FileStat>, SourceTreeError>> {
            self.0.stat_batch(root, paths, links).await
        }

        async fn list(&self, root: &FileUri, mode: ListMode) -> Result<Listing, SourceTreeError> {
            self.0.list(root, mode).await
        }
        async fn read(
            &self,
            root: &FileUri,
            path: &RelPath,
            limit: usize,
        ) -> Result<ReadBytes, SourceTreeError> {
            self.0.read(root, path, limit).await
        }
        async fn stat(&self, root: &FileUri, path: &RelPath) -> Result<FileStat, SourceTreeError> {
            let stall = self.1.stat.lock().unwrap().as_deref() == Some(path.as_str());
            if stall {
                self.1.stalled.store(true, Ordering::SeqCst);
                core::future::pending::<()>().await;
            }
            self.0.stat(root, path).await
        }
        async fn watch(&self, root: &FileUri) -> Result<StallingWatch, SourceTreeError> {
            Ok(StallingWatch(
                self.0.watch(root).await?,
                Arc::clone(&self.1),
            ))
        }
        async fn filesystem(&self, root: &FileUri) -> Result<FsKind, SourceTreeError> {
            self.0.filesystem(root).await
        }
        async fn write_cookie(
            &self,
            root: &FileUri,
            name: &RelPath,
        ) -> Result<(), SourceTreeError> {
            self.0.write_cookie(root, name).await
        }
    }

    /// Polls a request on `file` until it stalls at a gate, then drops it; opens the gates.
    pub(crate) fn drop_at_a_gate<T: SourceTree>(
        service: &mut ViewService<
            T,
            FakeRepoProbe,
            Indexer,
            MemorySummaryStore,
            FakeWallClock,
            FnvHasher,
        >,
        gates: &Gates,
        file: &str,
    ) {
        let file = uri(file);
        let mut request = core::pin::pin!(service.request(&file));
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        assert!(
            request.as_mut().poll(&mut cx).is_pending(),
            "the request answered before its gate"
        );
        assert!(
            gates.stalled.load(Ordering::SeqCst),
            "pending, not at a gate"
        );
        gates.take.store(false, Ordering::SeqCst);
        *gates.stat.lock().unwrap() = None;
    }

    /// A call of the tree a test can act before or after ([`Interrupted`]).
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub(crate) enum Call {
        RootSeen,
        Filesystem,
        Watch,
        List,
        Read,
        Stat,
        WriteCookie,
    }

    impl Call {
        pub(crate) const ALL: [Self; 7] = [
            Self::RootSeen,
            Self::Filesystem,
            Self::Watch,
            Self::List,
            Self::Read,
            Self::Stat,
            Self::WriteCookie,
        ];
    }

    /// What happens at a call, once, and whether after it rather than before.
    pub(crate) type Moment = Arc<Mutex<Option<(Call, bool, Box<dyn FnOnce() + Send>)>>>;

    /// The fake tree, with something happening on the disk at one of its calls: what another
    /// process does while a request or an open runs, at a place a test names.
    pub(crate) struct Interrupted(pub(crate) FakeSourceTree, pub(crate) Moment);

    impl Interrupted {
        fn at(&self, call: Call, after: bool) {
            let due = self
                .1
                .lock()
                .unwrap()
                .take_if(|(at, then, _)| (*at, *then) == (call, after));
            if let Some((_, _, act)) = due {
                act();
            }
        }

        async fn around<T>(&self, call: Call, answer: impl Future<Output = T>) -> T {
            self.at(call, false);
            let answer = answer.await;
            self.at(call, true);
            answer
        }
    }

    impl SourceTree for Interrupted {
        type Watch = FakeWatch;

        fn look_above(&self, root: &FileUri, name: &'static str, limit: usize) -> LookAbove {
            self.0.look_above(root, name, limit)
        }

        async fn root_seen(&self, root: &FileUri) -> Result<RootSeen, SourceTreeError> {
            self.around(Call::RootSeen, self.0.root_seen(root)).await
        }
        fn roots_seen(&self, roots: Vec<FileUri>) -> RootsSeen {
            self.0.roots_seen(roots)
        }
        async fn stat_batch(
            &self,
            root: &FileUri,
            paths: Vec<RelPath>,
            links: Links,
        ) -> Vec<Result<Option<FileStat>, SourceTreeError>> {
            self.0.stat_batch(root, paths, links).await
        }
        async fn list(&self, root: &FileUri, mode: ListMode) -> Result<Listing, SourceTreeError> {
            self.around(Call::List, self.0.list(root, mode)).await
        }
        async fn read(
            &self,
            root: &FileUri,
            path: &RelPath,
            limit: usize,
        ) -> Result<ReadBytes, SourceTreeError> {
            self.around(Call::Read, self.0.read(root, path, limit))
                .await
        }
        async fn stat(&self, root: &FileUri, path: &RelPath) -> Result<FileStat, SourceTreeError> {
            self.around(Call::Stat, self.0.stat(root, path)).await
        }
        async fn watch(&self, root: &FileUri) -> Result<FakeWatch, SourceTreeError> {
            self.around(Call::Watch, self.0.watch(root)).await
        }
        async fn filesystem(&self, root: &FileUri) -> Result<FsKind, SourceTreeError> {
            self.around(Call::Filesystem, self.0.filesystem(root)).await
        }
        async fn write_cookie(
            &self,
            root: &FileUri,
            name: &RelPath,
        ) -> Result<(), SourceTreeError> {
            self.around(Call::WriteCookie, self.0.write_cookie(root, name))
                .await
        }
    }

    /// The daemon's blocking pool as far as a tree sees it ([`SmallPool`]).
    #[derive(Debug)]
    pub(crate) struct Threads {
        /// The threads no job holds. A job on a root that hangs holds its own for good, whoever
        /// dropped its future.
        pub(crate) free: AtomicUsize,
        /// The directory whose filesystem hangs.
        pub(crate) hangs: Mutex<Option<String>>,
    }

    impl Threads {
        pub(crate) fn four() -> Arc<Self> {
            Arc::new(Self {
                free: AtomicUsize::new(4),
                hangs: Mutex::new(None),
            })
        }

        /// A job on `roots`: waits for ever for a thread when none is free, or on one when one of the
        /// roots hangs.
        async fn job(self: Arc<Self>, roots: Vec<FileUri>) {
            let hung = self.hangs.lock().unwrap().clone();
            let hangs = hung.is_some_and(|dir| roots.iter().any(|r| r.path().starts_with(&dir)));
            if self.free.load(Ordering::SeqCst) == 0 {
                core::future::pending::<()>().await;
            }
            if hangs {
                self.free.fetch_sub(1, Ordering::SeqCst);
                core::future::pending::<()>().await;
            }
        }
    }

    /// The fake tree, each call a job of a pool of four threads, as the fs adapter's are.
    pub(crate) struct SmallPool(pub(crate) FakeSourceTree, pub(crate) Arc<Threads>);

    impl SmallPool {
        async fn on<T>(&self, root: &FileUri, answer: impl Future<Output = T>) -> T {
            Arc::clone(&self.1).job(vec![root.clone()]).await;
            answer.await
        }
    }

    impl SourceTree for SmallPool {
        type Watch = FakeWatch;

        async fn root_seen(&self, root: &FileUri) -> Result<RootSeen, SourceTreeError> {
            self.on(root, self.0.root_seen(root)).await
        }
        fn roots_seen(&self, roots: Vec<FileUri>) -> RootsSeen {
            let job = Arc::clone(&self.1).job(roots.clone());
            let seen = self.0.roots_seen(roots);
            Box::pin(async move {
                job.await;
                seen.await
            })
        }
        async fn stat_batch(
            &self,
            root: &FileUri,
            paths: Vec<RelPath>,
            links: Links,
        ) -> Vec<Result<Option<FileStat>, SourceTreeError>> {
            self.on(root, self.0.stat_batch(root, paths, links)).await
        }
        async fn list(&self, root: &FileUri, mode: ListMode) -> Result<Listing, SourceTreeError> {
            self.on(root, self.0.list(root, mode)).await
        }
        async fn read(
            &self,
            root: &FileUri,
            path: &RelPath,
            limit: usize,
        ) -> Result<ReadBytes, SourceTreeError> {
            self.on(root, self.0.read(root, path, limit)).await
        }
        async fn stat(&self, root: &FileUri, path: &RelPath) -> Result<FileStat, SourceTreeError> {
            self.on(root, self.0.stat(root, path)).await
        }
        async fn watch(&self, root: &FileUri) -> Result<FakeWatch, SourceTreeError> {
            self.on(root, self.0.watch(root)).await
        }
        async fn filesystem(&self, root: &FileUri) -> Result<FsKind, SourceTreeError> {
            self.on(root, self.0.filesystem(root)).await
        }
        async fn write_cookie(
            &self,
            root: &FileUri,
            name: &RelPath,
        ) -> Result<(), SourceTreeError> {
            self.on(root, self.0.write_cookie(root, name)).await
        }
    }

    /// Whether the looks of [`LateLooks`] answer yet.
    #[derive(Debug, Clone, Default)]
    pub(crate) struct Late(Arc<AtomicBool>);

    impl Late {
        pub(crate) fn hold(&self, held: bool) {
            self.0.store(held, Ordering::SeqCst);
        }
    }

    /// The fake tree, whose looks at every root see it when they start and answer once let.
    pub(crate) struct LateLooks(pub(crate) FakeSourceTree, pub(crate) Late);

    impl SourceTree for LateLooks {
        type Watch = FakeWatch;

        async fn root_seen(&self, root: &FileUri) -> Result<RootSeen, SourceTreeError> {
            self.0.root_seen(root).await
        }
        fn roots_seen(&self, roots: Vec<FileUri>) -> RootsSeen {
            let (seen, late) = (self.0.roots_seen(roots), self.1.clone());
            Box::pin(async move {
                let seen = seen.await;
                core::future::poll_fn(|_| {
                    if late.0.load(Ordering::SeqCst) {
                        Poll::Pending
                    } else {
                        Poll::Ready(())
                    }
                })
                .await;
                seen
            })
        }
        async fn stat_batch(
            &self,
            root: &FileUri,
            paths: Vec<RelPath>,
            links: Links,
        ) -> Vec<Result<Option<FileStat>, SourceTreeError>> {
            self.0.stat_batch(root, paths, links).await
        }
        async fn list(&self, root: &FileUri, mode: ListMode) -> Result<Listing, SourceTreeError> {
            self.0.list(root, mode).await
        }
        async fn read(
            &self,
            root: &FileUri,
            path: &RelPath,
            limit: usize,
        ) -> Result<ReadBytes, SourceTreeError> {
            self.0.read(root, path, limit).await
        }
        async fn stat(&self, root: &FileUri, path: &RelPath) -> Result<FileStat, SourceTreeError> {
            self.0.stat(root, path).await
        }
        async fn watch(&self, root: &FileUri) -> Result<FakeWatch, SourceTreeError> {
            self.0.watch(root).await
        }
        async fn filesystem(&self, root: &FileUri) -> Result<FsKind, SourceTreeError> {
            self.0.filesystem(root).await
        }
        async fn write_cookie(
            &self,
            root: &FileUri,
            name: &RelPath,
        ) -> Result<(), SourceTreeError> {
            self.0.write_cookie(root, name).await
        }
    }

    /// `future`'s answer when it has one without waiting.
    pub(crate) fn at_once<T>(future: impl Future<Output = T>) -> Option<T> {
        let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
        match core::pin::pin!(future).poll(&mut cx) {
            Poll::Ready(answer) => Some(answer),
            Poll::Pending => None,
        }
    }

    /// The fake tree, whose listing moves the clock an hour on before it answers.
    pub(crate) struct SlowListing(pub(crate) FakeSourceTree, pub(crate) FakeWallClock);

    impl SourceTree for SlowListing {
        type Watch = FakeWatch;

        async fn stat_batch(
            &self,
            root: &FileUri,
            paths: Vec<RelPath>,
            links: Links,
        ) -> Vec<Result<Option<FileStat>, SourceTreeError>> {
            self.0.stat_batch(root, paths, links).await
        }
        async fn list(&self, root: &FileUri, mode: ListMode) -> Result<Listing, SourceTreeError> {
            let listing = self.0.list(root, mode).await;
            self.1.advance(3600);
            listing
        }
        async fn read(
            &self,
            root: &FileUri,
            path: &RelPath,
            limit: usize,
        ) -> Result<ReadBytes, SourceTreeError> {
            self.0.read(root, path, limit).await
        }
        async fn stat(&self, root: &FileUri, path: &RelPath) -> Result<FileStat, SourceTreeError> {
            self.0.stat(root, path).await
        }
        async fn watch(&self, root: &FileUri) -> Result<FakeWatch, SourceTreeError> {
            self.0.watch(root).await
        }
        async fn filesystem(&self, root: &FileUri) -> Result<FsKind, SourceTreeError> {
            self.0.filesystem(root).await
        }
        async fn write_cookie(
            &self,
            root: &FileUri,
            name: &RelPath,
        ) -> Result<(), SourceTreeError> {
            self.0.write_cookie(root, name).await
        }
    }

    /// The fake tree, whose first listing writes `m/Late.java` once it has answered: a scan that
    /// started before the watch would never hear of that file.
    pub(crate) struct LateWriter(pub(crate) FakeSourceTree, pub(crate) AtomicBool);

    impl SourceTree for LateWriter {
        type Watch = FakeWatch;

        async fn stat_batch(
            &self,
            root: &FileUri,
            paths: Vec<RelPath>,
            links: Links,
        ) -> Vec<Result<Option<FileStat>, SourceTreeError>> {
            self.0.stat_batch(root, paths, links).await
        }

        async fn list(&self, root: &FileUri, mode: ListMode) -> Result<Listing, SourceTreeError> {
            let listing = self.0.list(root, mode).await;
            if !self.1.swap(true, Ordering::Relaxed) {
                self.0.write("m/Late.java", b"class Late {}").unwrap();
            }
            listing
        }
        async fn read(
            &self,
            root: &FileUri,
            path: &RelPath,
            limit: usize,
        ) -> Result<ReadBytes, SourceTreeError> {
            self.0.read(root, path, limit).await
        }
        async fn stat(&self, root: &FileUri, path: &RelPath) -> Result<FileStat, SourceTreeError> {
            self.0.stat(root, path).await
        }
        async fn watch(&self, root: &FileUri) -> Result<FakeWatch, SourceTreeError> {
            self.0.watch(root).await
        }
        async fn filesystem(&self, root: &FileUri) -> Result<FsKind, SourceTreeError> {
            self.0.filesystem(root).await
        }
        async fn write_cookie(
            &self,
            root: &FileUri,
            name: &RelPath,
        ) -> Result<(), SourceTreeError> {
            self.0.write_cookie(root, name).await
        }
    }

    /// The fake tree, recording the paths of every prefetch it is asked for, in order.
    pub(crate) struct Prefetches(
        pub(crate) FakeSourceTree,
        pub(crate) Arc<Mutex<Vec<Vec<String>>>>,
    );

    impl SourceTree for Prefetches {
        type Watch = FakeWatch;

        async fn stat_batch(
            &self,
            root: &FileUri,
            paths: Vec<RelPath>,
            links: Links,
        ) -> Vec<Result<Option<FileStat>, SourceTreeError>> {
            self.0.stat_batch(root, paths, links).await
        }

        async fn list(&self, root: &FileUri, mode: ListMode) -> Result<Listing, SourceTreeError> {
            self.0.list(root, mode).await
        }
        async fn read(
            &self,
            root: &FileUri,
            path: &RelPath,
            limit: usize,
        ) -> Result<ReadBytes, SourceTreeError> {
            self.0.read(root, path, limit).await
        }
        async fn stat(&self, root: &FileUri, path: &RelPath) -> Result<FileStat, SourceTreeError> {
            self.0.stat(root, path).await
        }
        async fn prefetch(&self, root: &FileUri, paths: &[RelPath], limit: usize) {
            self.1
                .lock()
                .unwrap()
                .push(paths.iter().map(|p| p.as_str().to_owned()).collect());
            self.0.prefetch(root, paths, limit).await;
        }
        async fn watch(&self, root: &FileUri) -> Result<FakeWatch, SourceTreeError> {
            self.0.watch(root).await
        }
        async fn filesystem(&self, root: &FileUri) -> Result<FsKind, SourceTreeError> {
            self.0.filesystem(root).await
        }
        async fn write_cookie(
            &self,
            root: &FileUri,
            name: &RelPath,
        ) -> Result<(), SourceTreeError> {
            self.0.write_cookie(root, name).await
        }
    }

    /// The fake wall clock, counting the deadlines that were waited out: each resolves at its
    /// first poll, as the fake's do, and counts it.
    #[derive(Debug, Clone)]
    pub(crate) struct DeadlinesCounted(pub(crate) FakeWallClock, pub(crate) Arc<AtomicUsize>);

    impl WallClock for DeadlinesCounted {
        fn now(&self) -> MTime {
            self.0.now()
        }

        fn deadline(&self, after: Duration) -> impl Future<Output = ()> + Send {
            let _ = after;
            let expired = Arc::clone(&self.1);
            std::future::poll_fn(move |_| {
                expired.fetch_add(1, Ordering::Relaxed);
                Poll::Ready(())
            })
        }
    }

    /// The fake tree, whose first cookie is written while a rescan waits on the watch (FSEvents'
    /// event on the root): the cookie's events fold into that rescan and are never hinted alone.
    pub(crate) struct RescanAtCookie(pub(crate) FakeSourceTree, pub(crate) AtomicBool);

    impl SourceTree for RescanAtCookie {
        type Watch = FakeWatch;

        async fn stat_batch(
            &self,
            root: &FileUri,
            paths: Vec<RelPath>,
            links: Links,
        ) -> Vec<Result<Option<FileStat>, SourceTreeError>> {
            self.0.stat_batch(root, paths, links).await
        }

        async fn list(&self, root: &FileUri, mode: ListMode) -> Result<Listing, SourceTreeError> {
            self.0.list(root, mode).await
        }
        async fn read(
            &self,
            root: &FileUri,
            path: &RelPath,
            limit: usize,
        ) -> Result<ReadBytes, SourceTreeError> {
            self.0.read(root, path, limit).await
        }
        async fn stat(&self, root: &FileUri, path: &RelPath) -> Result<FileStat, SourceTreeError> {
            self.0.stat(root, path).await
        }
        async fn watch(&self, root: &FileUri) -> Result<FakeWatch, SourceTreeError> {
            self.0.watch(root).await
        }
        async fn filesystem(&self, root: &FileUri) -> Result<FsKind, SourceTreeError> {
            self.0.filesystem(root).await
        }
        async fn write_cookie(
            &self,
            root: &FileUri,
            name: &RelPath,
        ) -> Result<(), SourceTreeError> {
            if !self.1.swap(true, Ordering::Relaxed) {
                self.0.event_on_root();
            }
            self.0.write_cookie(root, name).await
        }
    }

    /// The fake tree whose second watch is refused at the system's limit: the view opens
    /// watched, and its first re-watch after a loss fails, so the view stays unwatched until a
    /// later request watches it again.
    pub(crate) struct RefusesTheRewatch(pub(crate) FakeSourceTree, pub(crate) Arc<AtomicUsize>);

    impl SourceTree for RefusesTheRewatch {
        type Watch = FakeWatch;

        async fn stat_batch(
            &self,
            root: &FileUri,
            paths: Vec<RelPath>,
            links: Links,
        ) -> Vec<Result<Option<FileStat>, SourceTreeError>> {
            self.0.stat_batch(root, paths, links).await
        }

        async fn list(&self, root: &FileUri, mode: ListMode) -> Result<Listing, SourceTreeError> {
            self.0.list(root, mode).await
        }
        async fn read(
            &self,
            root: &FileUri,
            path: &RelPath,
            limit: usize,
        ) -> Result<ReadBytes, SourceTreeError> {
            self.0.read(root, path, limit).await
        }
        async fn stat(&self, root: &FileUri, path: &RelPath) -> Result<FileStat, SourceTreeError> {
            self.0.stat(root, path).await
        }
        async fn watch(&self, root: &FileUri) -> Result<FakeWatch, SourceTreeError> {
            if self.1.fetch_add(1, Ordering::Relaxed) == 1 {
                return Err(SourceTreeError::WatchFailed(WatchErrorKind::LimitReached));
            }
            self.0.watch(root).await
        }
        async fn filesystem(&self, root: &FileUri) -> Result<FsKind, SourceTreeError> {
            self.0.filesystem(root).await
        }
        async fn write_cookie(
            &self,
            root: &FileUri,
            name: &RelPath,
        ) -> Result<(), SourceTreeError> {
            self.0.write_cookie(root, name).await
        }
    }

    /// The fake tree on a watchable filesystem whose every watch is refused at the system's
    /// limit, as `notify` 9 refuses an FSEvents root past its budget (`MaxFilesWatch`), counting
    /// the watches asked for.
    pub(crate) struct RefusingWatch(pub(crate) FakeSourceTree, pub(crate) Arc<AtomicUsize>);

    impl SourceTree for RefusingWatch {
        type Watch = FakeWatch;

        async fn may_write(
            &self,
            root: &FileUri,
            paths: Vec<RelPath>,
            name: &str,
            limit: usize,
        ) -> Vec<bool> {
            self.0.may_write(root, paths, name, limit).await
        }

        async fn stat_batch(
            &self,
            root: &FileUri,
            paths: Vec<RelPath>,
            links: Links,
        ) -> Vec<Result<Option<FileStat>, SourceTreeError>> {
            self.0.stat_batch(root, paths, links).await
        }

        async fn list(&self, root: &FileUri, mode: ListMode) -> Result<Listing, SourceTreeError> {
            self.0.list(root, mode).await
        }
        async fn read(
            &self,
            root: &FileUri,
            path: &RelPath,
            limit: usize,
        ) -> Result<ReadBytes, SourceTreeError> {
            self.0.read(root, path, limit).await
        }
        async fn stat(&self, root: &FileUri, path: &RelPath) -> Result<FileStat, SourceTreeError> {
            self.0.stat(root, path).await
        }
        async fn watch(&self, _root: &FileUri) -> Result<FakeWatch, SourceTreeError> {
            self.1.fetch_add(1, Ordering::Relaxed);
            Err(SourceTreeError::WatchFailed(WatchErrorKind::LimitReached))
        }
        async fn filesystem(&self, root: &FileUri) -> Result<FsKind, SourceTreeError> {
            self.0.filesystem(root).await
        }
        async fn write_cookie(
            &self,
            root: &FileUri,
            name: &RelPath,
        ) -> Result<(), SourceTreeError> {
            self.0.write_cookie(root, name).await
        }
    }

    /// The fake tree on a filesystem that ignores case and Unicode's two spellings, as far as one file each
    /// goes: what is listed as `foo.java` is found under `Foo.java` too, and one with its accent by itself
    /// under the composed name.
    pub(crate) struct MacsDisk(pub(crate) FakeSourceTree);

    fn spelled(path: &RelPath) -> RelPath {
        match path.as_str() {
            "Foo.java" => rel("foo.java"),
            "\u{c9}.java" => rel("E\u{301}.java"),
            _ => path.clone(),
        }
    }

    impl SourceTree for MacsDisk {
        type Watch = FakeWatch;

        async fn stat_batch(
            &self,
            root: &FileUri,
            paths: Vec<RelPath>,
            links: Links,
        ) -> Vec<Result<Option<FileStat>, SourceTreeError>> {
            let paths = paths.iter().map(spelled).collect();
            self.0.stat_batch(root, paths, links).await
        }

        async fn list(&self, root: &FileUri, mode: ListMode) -> Result<Listing, SourceTreeError> {
            self.0.list(root, mode).await
        }
        async fn list_matching(
            &self,
            root: &FileUri,
            mode: ListMode,
            names: NameRules,
        ) -> Result<Listing, SourceTreeError> {
            self.0.list_matching(root, mode, names).await
        }
        async fn read(
            &self,
            root: &FileUri,
            path: &RelPath,
            limit: usize,
        ) -> Result<ReadBytes, SourceTreeError> {
            self.0.read(root, &spelled(path), limit).await
        }
        async fn stat(&self, root: &FileUri, path: &RelPath) -> Result<FileStat, SourceTreeError> {
            self.0.stat(root, &spelled(path)).await
        }
        async fn watch(&self, root: &FileUri) -> Result<FakeWatch, SourceTreeError> {
            self.0.watch(root).await
        }
        async fn filesystem(&self, root: &FileUri) -> Result<FsKind, SourceTreeError> {
            self.0.filesystem(root).await
        }
        async fn write_cookie(
            &self,
            root: &FileUri,
            name: &RelPath,
        ) -> Result<(), SourceTreeError> {
            self.0.write_cookie(root, name).await
        }
    }
}
use given::{
    AsyncTakesOnly, DeadlinesCounted, Gates, LateWriter, MAIN, MacsDisk, NESTED, Prefetches,
    RefusesTheRewatch, RefusingWatch, RescanAtCookie, Service, SlowListing, Stalls, World, ask,
    ask_view, drop_at_a_gate, held, indexed, nested_repository, paths, reasons, rel, sizes,
    summary_of, uri, version,
};

#[test]
fn should_answer_complete_when_the_view_is_watched_and_nothing_changed() {
    // given
    let world = World::new(&[("A.java", b"class A {}"), ("B.java", b"class B {}")]);
    let mut service = world.service();

    // when
    let answer = ask(&mut service, "/w/m/A.java");

    // then
    assert!(answer.completeness.is_complete(), "{:?}", reasons(&answer));
    assert_eq!(answer.view, uri(MAIN));
    assert_eq!(answer.complete_view, uri(MAIN));
    assert_eq!(answer.cookie_round_trips.len(), 1);
    assert_eq!(answer.generation.index.len(), 2);
}

#[test]
fn should_bind_a_nested_worktree_file_to_its_own_view_when_the_parent_is_open() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    world.nested(&[("N.java", b"class N {}")]);
    let mut service = world.service();
    let parent = ask(&mut service, "/w/m/A.java");
    service.finish(parent.id).unwrap();

    // when
    let nested = ask(&mut service, "/w/m/.claude/worktrees/n/N.java");

    // then
    assert_eq!(nested.view, uri(NESTED));
    assert_eq!(nested.complete_view, uri(NESTED));
    assert!(nested.generation.index.contains_key(&rel("N.java")));
    let parent_view = service.registry().view(&uri(MAIN)).unwrap();
    assert!(
        parent_view
            .published
            .index
            .keys()
            .all(|p| !p.as_str().starts_with(".claude")),
        "{:?}",
        parent_view.published.index.keys().collect::<Vec<_>>()
    );
    assert!(nested.completeness.is_complete(), "{:?}", reasons(&nested));
}

#[test]
fn should_never_claim_complete_when_the_filesystem_cannot_be_watched() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    world.tree.set_filesystem(FsKind::Network);
    let mut service = world.service();

    // when
    let answer = ask(&mut service, "/w/m/A.java");

    // then
    assert!(!answer.completeness.is_complete());
    assert!(reasons(&answer).contains(&IncompleteReason::NotWatched));
    assert!(answer.cookie_round_trips.is_empty());
    assert_eq!(service.filesystem(&uri(MAIN)), Some(FsKind::Network));
}

#[test]
fn should_never_claim_complete_when_the_watch_is_refused_at_the_limit() {
    // given: a watchable filesystem whose watch is refused (the FSEvents root budget, inotify's
    // max_user_watches)
    let world = World::new(&[("A.java", b"class A {}")]);
    let watches = Arc::new(AtomicUsize::new(0));
    let mut service = world.service_over(RefusingWatch(world.tree.clone(), Arc::clone(&watches)));

    // when
    let first = block_on(service.request(&uri("/w/m/A.java"))).unwrap();
    service.finish(first.id).unwrap();
    let again = block_on(service.request(&uri("/w/m/A.java"))).unwrap();

    // then
    for answer in [&first, &again] {
        assert!(!answer.completeness.is_complete(), "{:?}", reasons(answer));
        assert!(reasons(answer).contains(&IncompleteReason::NotWatched));
        assert!(answer.cookie_round_trips.is_empty());
    }
    assert!(first.generation.index.contains_key(&rel("A.java")));
    assert!(
        service
            .filesystem(&uri(MAIN))
            .is_some_and(FsKind::watchable)
    );
    assert_eq!(
        watches.load(Ordering::Relaxed),
        2,
        "the second request asks again"
    );
}

#[test]
fn should_answer_incomplete_when_the_cookie_misses_its_deadline() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    world.tree.lose_cookies(true);
    let mut service = world.service();

    // when
    let answer = ask(&mut service, "/w/m/A.java");

    // then
    assert!(!answer.completeness.is_complete());
    assert!(
        reasons(&answer)
            .iter()
            .any(|r| matches!(r, IncompleteReason::PendingChanges { .. })),
        "{:?}",
        reasons(&answer)
    );
    assert!(answer.cookie_round_trips.is_empty());
}

#[test]
fn should_answer_incomplete_when_a_rescan_comes_in_place_of_the_cookie() {
    // given: the first cookie folds into a waiting Unnamed rescan, every time
    let world = World::new(&[("A.java", b"class A {}")]);
    let expired = Arc::new(AtomicUsize::new(0));
    let mut service = world.service_clocked(
        RescanAtCookie(world.tree.clone(), AtomicBool::new(false)),
        DeadlinesCounted(FakeWallClock::at(1_800_000_000), Arc::clone(&expired)),
    );

    // when
    let first = block_on(service.request(&uri("/w/m/A.java"))).unwrap();
    let first_expired = expired.load(Ordering::Relaxed);
    service.finish(first.id).unwrap();
    let second = block_on(service.request(&uri("/w/m/A.java"))).unwrap();

    // then: the rescan loses the cookie at once (no deadline waited out) and the answer is
    // incomplete; the rescan certifies the view again, so the next request is complete
    assert_eq!(first_expired, 0);
    assert!(!first.completeness.is_complete());
    assert!(
        reasons(&first)
            .iter()
            .any(|r| matches!(r, IncompleteReason::PendingChanges { .. })),
        "{:?}",
        reasons(&first)
    );
    assert!(first.cookie_round_trips.is_empty());
    assert!(second.completeness.is_complete(), "{:?}", reasons(&second));
    assert_eq!(second.cookie_round_trips.len(), 1);
}

#[test]
fn should_answer_from_the_new_content_when_a_write_lands_before_the_request() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    let mut service = world.service();
    let first = ask(&mut service, "/w/m/A.java");
    service.finish(first.id).unwrap();
    world.tree.write("m/A.java", b"class A { int x; }").unwrap();

    // when
    let answer = ask(&mut service, "/w/m/A.java");

    // then
    let old = first.generation.index.get(&rel("A.java")).unwrap();
    let new = answer.generation.index.get(&rel("A.java")).unwrap();
    assert_ne!(old.summary, new.summary);
    assert!(answer.generation.generation > first.generation.generation);
    assert!(answer.completeness.is_complete(), "{:?}", reasons(&answer));
    assert_eq!(answer.cookie_round_trips.len(), 2);
}

#[test]
fn should_take_every_hint_without_a_blocking_take_when_a_request_drains_and_waits_for_its_cookie() {
    // given: a view whose watch panics on a blocking take, and a write hinted between requests
    let world = World::new(&[("A.java", b"class A {}")]);
    let mut service = world.service_over(AsyncTakesOnly(world.tree.clone()));
    let first = block_on(service.request(&uri("/w/m/A.java"))).unwrap();
    service.finish(first.id).unwrap();
    world.tree.write("m/A.java", b"class A { int x; }").unwrap();

    // when: the request drains the write's hint and takes its cookies
    let answer = block_on(service.request(&uri("/w/m/A.java"))).unwrap();

    // then: every hint came through the async take, and the answer saw the write
    assert!(answer.completeness.is_complete(), "{:?}", reasons(&answer));
    assert!(answer.generation.generation > first.generation.generation);
    assert_eq!(answer.cookie_round_trips.len(), 2);
}

#[test]
fn should_answer_fresh_or_incomplete_when_a_request_is_dropped_while_it_takes_hints() {
    // given: a request dropped in its drain, after it took the hint of a write to B.java
    let world = World::new(&[("A.java", b"class A {}"), ("B.java", b"class B {}")]);
    let gates = Arc::new(Gates::default());
    let mut service = world.service_over(Stalls(world.tree.clone(), Arc::clone(&gates)));
    let first = block_on(service.request(&uri("/w/m/A.java"))).unwrap();
    service.finish(first.id).unwrap();
    world.tree.write("m/B.java", b"class B { int x; }").unwrap();
    world.tree.write("m/A.java", b"class A { int y; }").unwrap();
    gates.take.store(true, Ordering::SeqCst);
    drop_at_a_gate(&mut service, &gates, "/w/m/A.java");

    // when
    let answer = block_on(service.request(&uri("/w/m/A.java"))).unwrap();

    // then: B.java's taken hint was not lost: the answer holds its new content, or is incomplete
    let stale = summary_of(&answer, "B.java") == summary_of(&first, "B.java");
    assert!(
        !(answer.completeness.is_complete() && stale),
        "complete with B.java stale: {:?}",
        reasons(&answer)
    );
}

#[test]
fn should_answer_fresh_or_incomplete_when_a_request_is_dropped_while_it_applies_a_hint() {
    // given: a request dropped while it applies the hint of a Kotlin edit (its stat), with the
    // hint of a write to B.java taken behind it
    let world = World::new(&[
        ("A.java", b"class A {}"),
        ("B.java", b"class B {}"),
        ("src/L.kt", b"fun f() {}"),
    ]);
    let gates = Arc::new(Gates::default());
    let mut service = world.service_over(Stalls(world.tree.clone(), Arc::clone(&gates)));
    let first = block_on(service.request(&uri("/w/m/A.java"))).unwrap();
    service.finish(first.id).unwrap();
    world.tree.write("m/src/L.kt", b"fun g() {}").unwrap();
    world.tree.write("m/B.java", b"class B { int x; }").unwrap();
    *gates.stat.lock().unwrap() = Some("src/L.kt".to_owned());
    drop_at_a_gate(&mut service, &gates, "/w/m/A.java");

    // when
    let answer = block_on(service.request(&uri("/w/m/A.java"))).unwrap();

    // then
    let stale = summary_of(&answer, "B.java") == summary_of(&first, "B.java");
    assert!(
        !(answer.completeness.is_complete() && stale),
        "complete with B.java stale: {:?}",
        reasons(&answer)
    );
}

#[test]
fn should_read_a_file_created_during_an_overflow_when_the_rescan_lists_it() {
    // given
    let world = World::with_capacity(&[("A.java", b"class A {}")], 1);
    let mut service = world.service();
    let first = ask(&mut service, "/w/m/A.java");
    service.finish(first.id).unwrap();
    world.tree.write("m/B.java", b"class B {}").unwrap();
    world.tree.write("m/C.java", b"class C {}").unwrap();

    // when
    let answer = ask(&mut service, "/w/m/A.java");

    // then
    assert!(answer.generation.index.contains_key(&rel("C.java")));
    assert!(answer.generation.index.contains_key(&rel("B.java")));
    assert!(answer.completeness.is_complete(), "{:?}", reasons(&answer));
}

#[test]
fn should_watch_again_and_rescan_when_the_watch_degrades() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    let mut service = world.service();
    let first = ask(&mut service, "/w/m/A.java");
    service.finish(first.id).unwrap();
    world.tree.break_watches();
    world.tree.write("m/D.java", b"class D {}").unwrap();

    // when
    let answer = ask(&mut service, "/w/m/A.java");

    // then
    assert!(answer.generation.index.contains_key(&rel("D.java")));
    let view = service.registry().view(&uri(MAIN)).unwrap();
    assert!(view.watched && view.certain);
    assert!(answer.completeness.is_complete(), "{:?}", reasons(&answer));
}

/// Pins the incomplete window of a lost watch: the regression tests of the fs adapter's mapping
/// (an unmount, a changed FSEvents root) are its `watch::tests`, since the service never sees the
/// backend's info strings.
#[test]
fn should_answer_incomplete_until_the_rewatch_and_its_rescan_publish_when_the_watch_is_lost() {
    // given: a watched, complete view whose watch then reports its loss as the fs adapter does
    // for a watched filesystem unmounted or the FSEvents root moved, with a file created
    // after the loss and the first re-watch refused
    let world = World::new(&[("A.java", b"class A {}")]);
    let watches = Arc::new(AtomicUsize::new(0));
    let mut service =
        world.service_over(RefusesTheRewatch(world.tree.clone(), Arc::clone(&watches)));
    let before = block_on(service.request(&uri("/w/m/A.java"))).unwrap();
    service.finish(before.id).unwrap();
    world.tree.lose_watches(WatchErrorKind::Other);
    world.tree.write("m/mnt/D.java", b"class D {}").unwrap();

    // when: the request that takes the loss, its re-watch refused
    let lost = block_on(service.request(&uri("/w/m/A.java"))).unwrap();
    service.finish(lost.id).unwrap();
    let unwatched = service.registry().view(&uri(MAIN)).unwrap().watched;

    // when: the next request, which watches again and rescans
    let again = block_on(service.request(&uri("/w/m/A.java"))).unwrap();

    // then: complete before the loss; incomplete while no watch is up; complete again only once
    // the re-watch is up and its rescan has published
    assert!(before.completeness.is_complete(), "{:?}", reasons(&before));
    assert!(!lost.completeness.is_complete());
    assert!(reasons(&lost).contains(&IncompleteReason::NotWatched));
    assert!(lost.cookie_round_trips.is_empty());
    assert!(!unwatched);
    assert_eq!(
        watches.load(Ordering::Relaxed),
        3,
        "opened, refused, re-watched"
    );
    assert!(again.completeness.is_complete(), "{:?}", reasons(&again));
    assert!(again.generation.index.contains_key(&rel("mnt/D.java")));
    assert!(again.generation.generation > before.generation.generation);
    let view = service.registry().view(&uri(MAIN)).unwrap();
    assert!(view.watched && view.certain);
}

#[test]
fn should_say_once_why_a_view_is_not_watched_when_its_watch_is_refused_or_lost() {
    // given: a view whose every watch is refused at the system's limit, and one whose watch is up
    let world = World::new(&[("A.java", b"class A {}")]);
    let (root, file) = (uri("/w/m"), uri("/w/m/A.java"));
    let mut refused = world.service_over(RefusingWatch(world.tree.clone(), Arc::default()));
    let mut lost = world.service();

    // when: two requests of the first; one of the other, and two more after its watch ended
    let mut said = Vec::new();
    for _ in 0..2 {
        let answer = block_on(refused.request(&file)).unwrap();
        refused.finish(answer.id).unwrap();
        said.push(refused.take_unwatched(&root));
    }
    for ends in [false, true, true] {
        if ends {
            world.tree.lose_watches(WatchErrorKind::Io);
        }
        let answer = block_on(lost.request(&file)).unwrap();
        lost.finish(answer.id).unwrap();
        said.push(lost.take_unwatched(&root));
    }

    // then: each once, the second although it is watched again
    let said: Vec<_> = said
        .iter()
        .map(|why| why.map(|w| (w.event, w.reason)))
        .collect();
    let (at_open, later) = (("watch_refused", "limit_reached"), ("watch_lost", "io"));
    assert_eq!(said, [Some(at_open), None, None, Some(later), None]);
    assert!(lost.registry().view(&root).unwrap().watched);
}

#[test]
fn should_say_that_a_watch_was_lost_when_the_view_had_one_and_its_root_is_mounted_over() {
    for (kind, want) in [
        (FsKind::Local, Some(("watch_lost", "remounted"))),
        (FsKind::Network, None),
    ] {
        // given: an open view, on a filesystem that can be watched and on one that cannot
        let world = World::new(&[("A.java", b"class A {}")]);
        world.tree.set_filesystem(kind);
        let (root, file) = (uri("/w/m"), uri("/w/m/A.java"));
        let mut service = world.service();
        let answer = ask(&mut service, "/w/m/A.java");
        service.finish(answer.id).unwrap();
        let before = service.take_unwatched(&root);
        let mut seen = block_on(world.tree.root_seen(&root)).unwrap();
        seen.mount = 2;

        // when
        world.tree.hide_roots(Some(Ok(seen)));
        let answer = block_on(service.request(&file)).unwrap();
        service.finish(answer.id).unwrap();

        // then
        let said = service.take_unwatched(&root);
        assert_eq!(before, None);
        assert_eq!(said.map(|why| (why.event, why.reason)), want, "{kind:?}");
    }
}

#[test]
fn should_index_a_tracked_file_under_build_output_when_the_listing_skips_it() {
    // given
    let world = World::new(&[
        ("build.gradle", b"plugins {}"),
        ("A.java", b"class A {}"),
        ("build/Gen.java", b"class Gen {}"),
    ]);
    let mut service = world.service();

    // when
    let answer = ask(&mut service, "/w/m/A.java");

    // then
    assert!(answer.generation.index.contains_key(&rel("build/Gen.java")));
    assert!(answer.completeness.is_complete(), "{:?}", reasons(&answer));
}

#[test]
fn should_rebuild_when_a_commit_moves_the_branch_and_head_stays() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    let mut service = world.service();
    let first = ask(&mut service, "/w/m/A.java");
    service.finish(first.id).unwrap();
    world
        .probe
        .write(&uri("/w/m/A.java"), b"class A {}")
        .unwrap();
    world.probe.stage(&uri(MAIN), "A.java").unwrap();
    world.probe.commit(&uri(MAIN)).unwrap();

    // when
    let answer = ask(&mut service, "/w/m/A.java");

    // then
    assert!(answer.generation.generation > first.generation.generation);
    assert_ne!(answer.generation.git, first.generation.git);
    assert!(answer.completeness.is_complete(), "{:?}", reasons(&answer));
}

#[test]
fn should_count_a_refused_file_when_the_indexer_refuses_it() {
    // given
    let world = World::new(&[("A.java", b"class A {}"), ("Bad.java", b"BAD")]);
    let mut service = world.service();

    // when
    let answer = ask(&mut service, "/w/m/A.java");

    // then
    assert!(matches!(
        answer
            .generation
            .index
            .get(&rel("Bad.java"))
            .and_then(|e| e.summary.as_ref()),
        Some(Summary::Gap)
    ));
    assert!(
        reasons(&answer).contains(&IncompleteReason::ModulePartlyIndexed {
            module: ModuleName::worktree(),
            indexed: 1,
            files: 2,
        })
    );
}

#[test]
fn should_free_a_generation_when_the_request_that_pinned_it_finishes() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    let mut service = world.service();
    let first = ask(&mut service, "/w/m/A.java");
    let pinned = Arc::downgrade(&first.generation);
    let id = first.id;
    drop(first);
    world.tree.write("m/A.java", b"class A { int y; }").unwrap();
    let second = ask(&mut service, "/w/m/A.java");
    let kept = pinned.upgrade().is_some();

    // when
    service.finish(id).unwrap();

    // then
    assert!(kept);
    assert!(pinned.upgrade().is_none());
    assert!(service.registry().request(id).is_none());
    drop(second);
}

#[test]
fn should_publish_when_the_store_lost_a_summary_the_generation_names() {
    // given
    let world = World::new(&[("A.java", b"class A {}"), ("B.java", b"class B {}")]);
    let mut service = world.service();
    let first = ask(&mut service, "/w/m/A.java");
    service.finish(first.id).unwrap();
    assert_eq!(block_on(service.write_back(usize::MAX)), 0);
    world.backing.wipe();
    world.tree.write("m/B.java", b"class B { int z; }").unwrap();

    // when
    let answer = ask(&mut service, "/w/m/A.java");

    // then
    assert_eq!(block_on(service.write_back(usize::MAX)), 0);
    assert_eq!(service.ports().2.stats().entries, 1);
    assert!(answer.generation.generation > first.generation.generation);
    assert!(answer.completeness.is_complete(), "{:?}", reasons(&answer));
}

#[test]
fn should_read_from_the_store_when_a_second_view_holds_the_same_content() {
    // given: the first view's service gone (a restart), so nothing holds the summary in memory
    let world = World::new(&[("A.java", b"class A {}")]);
    world.nested(&[("A.java", b"class A {}")]);
    let mut service = world.service();
    let first = ask(&mut service, "/w/m/A.java");
    service.finish(first.id).unwrap();
    let indexed = world.indexer.0.load(Ordering::Relaxed);

    assert_eq!(block_on(service.write_back(usize::MAX)), 0);
    drop((service, first));
    let mut service = world.service();

    // when
    let nested = ask(&mut service, "/w/m/.claude/worktrees/n/A.java");

    // then
    assert_eq!(world.indexer.0.load(Ordering::Relaxed), indexed);
    assert!(nested.completeness.is_complete(), "{:?}", reasons(&nested));
}

#[test]
fn should_index_the_same_content_once_when_a_second_view_opens_before_the_write_back() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    world.nested(&[("A.java", b"class A {}")]);
    let mut service = world.service();
    let first = ask(&mut service, "/w/m/A.java");
    service.finish(first.id).unwrap();

    // when
    let nested = ask(&mut service, "/w/m/.claude/worktrees/n/A.java");

    // then
    assert_eq!(indexed(&world), 1);
    assert_eq!(service.ports().2.stats().entries, 0);
    assert!(nested.completeness.is_complete(), "{:?}", reasons(&nested));
}

#[test]
fn should_hold_one_summary_per_key_when_two_views_hold_the_same_content() {
    // given: a copy inside the first view, and a second view differing in one file
    let world = World::new(&[
        ("A.java", b"class A {}"),
        ("p/Copy.java", b"class A {}"),
        ("B.java", b"class B {}"),
    ]);
    world.nested(&[("A.java", b"class A {}"), ("B.java", b"class B { int y; }")]);
    let mut service = world.service();
    let main = ask(&mut service, "/w/m/A.java");
    // Written back, so the sharing is the views', not the write queue's.
    assert_eq!(block_on(service.write_back(usize::MAX)), 0);

    // when
    let nested = ask(&mut service, "/w/m/.claude/worktrees/n/A.java");

    // then: one summary for the one content, in both views and at both paths; another for the
    // other content at the same path
    let one = held(&main, "A.java");
    assert!(Arc::ptr_eq(&one, &held(&main, "p/Copy.java")));
    assert!(Arc::ptr_eq(&one, &held(&nested, "A.java")));
    assert!(!Arc::ptr_eq(
        &held(&main, "B.java"),
        &held(&nested, "B.java")
    ));
    assert_ne!(summary_of(&main, "B.java"), summary_of(&nested, "B.java"));
    assert!(nested.completeness.is_complete(), "{:?}", reasons(&nested));
}

#[test]
fn should_free_a_summary_when_the_last_view_holding_it_lets_go() {
    // given: two views holding one summary, written back to a store that keeps it no longer (the
    // fake store holds the summary itself)
    let world = World::new(&[("A.java", b"class A {}"), ("B.java", b"class B {}")]);
    world.nested(&[("A.java", b"class A {}"), ("B.java", b"class B {}")]);
    let nested_b = "/w/m/.claude/worktrees/n/B.java";
    let mut service = world.service();
    let main = ask(&mut service, "/w/m/B.java");
    let nested = ask(&mut service, nested_b);
    assert_eq!(block_on(service.write_back(usize::MAX)), 0);
    world.backing.wipe();
    let summary = Arc::downgrade(&held(&main, "A.java"));
    for answer in [main, nested] {
        service.finish(answer.id).unwrap();
    }

    // when: the file leaves one view, then the other
    let mut alive = Vec::new();
    for (file, ask_at) in [
        ("m/A.java", "/w/m/B.java"),
        ("m/.claude/worktrees/n/A.java", nested_b),
    ] {
        world.tree.remove(file).unwrap();
        let answer = ask(&mut service, ask_at);
        service.finish(answer.id).unwrap();
        drop(answer);
        alive.push(summary.strong_count() > 0);
    }

    // then
    assert_eq!(alive, [true, false]);
}

#[test]
fn should_store_the_summaries_only_when_written_back() {
    // given
    let world = World::new(&[
        ("A.java", b"class A {}"),
        ("B.java", b"class B {}"),
        ("C.java", b"class C {}"),
    ]);
    let mut service = world.service();
    let answer = ask(&mut service, "/w/m/A.java");
    service.finish(answer.id).unwrap();

    // when
    let stored_before = service.ports().2.stats().entries;
    let left = block_on(service.write_back(1));
    let stored_after_one = service.ports().2.stats().entries;
    let left_at_end = block_on(service.write_back(usize::MAX));

    // then
    assert_eq!(stored_before, 0);
    assert_eq!((left, stored_after_one), (2, 1));
    assert_eq!(left_at_end, 0);
    assert_eq!(service.ports().2.stats().entries, 3);
}

/// Two packages, `p` and `q`, in a view that opens whole only up to no files at all.
fn two_packages() -> (World, given::Service) {
    let world = World::new(&[
        ("p/A.java", b"class A {}"),
        ("p/B.java", b"class B {}"),
        ("q/C.java", b"class C {}"),
        ("q/D.java", b"class D {}"),
    ]);
    let service = world.deferring(0);
    (world, service)
}

#[test]
fn should_answer_partly_indexed_and_then_complete_when_the_open_defers_the_rest() {
    // given
    let (world, mut service) = two_packages();

    // when
    let first = ask(&mut service, "/w/m/p/A.java");
    service.finish(first.id).unwrap();
    let more = block_on(service.settle(usize::MAX)).unwrap();
    let after = ask(&mut service, "/w/m/p/A.java");

    // then
    assert!(!first.completeness.is_complete());
    assert!(
        reasons(&first).contains(&IncompleteReason::ModulePartlyIndexed {
            module: ModuleName::worktree(),
            indexed: 2,
            files: 4,
        }),
        "{:?}",
        reasons(&first)
    );
    assert_eq!(summary_of(&first, "q/C.java"), Some(Summary::Pending));
    assert!(matches!(
        summary_of(&first, "p/B.java"),
        Some(Summary::Indexed { .. })
    ));
    assert!(!more);
    assert_eq!(indexed(&world), 4);
    assert!(after.completeness.is_complete(), "{:?}", reasons(&after));
    assert!(matches!(
        summary_of(&after, "q/D.java"),
        Some(Summary::Indexed { .. })
    ));
    assert!(!block_on(service.settle(usize::MAX)).unwrap());
}

#[test]
fn should_publish_a_generation_per_slice_and_answer_between_them_when_settled_in_slices() {
    // given: a view whose open deferred `q/C.java` and `q/D.java`
    let (world, mut service) = two_packages();
    let first = ask(&mut service, "/w/m/p/A.java");
    service.finish(first.id).unwrap();
    let opened = first.generation.generation;

    // when: one slice of one file, a request on an indexed file, a request on the file still
    // deferred, and the next slice
    let more = block_on(service.settle(1)).unwrap();
    let between = ask(&mut service, "/w/m/p/A.java");
    service.finish(between.id).unwrap();
    let read_after_one = indexed(&world);
    let deferred = ask(&mut service, "/w/m/q/D.java");
    service.finish(deferred.id).unwrap();
    let more_after = block_on(service.settle(1)).unwrap();
    let after = ask(&mut service, "/w/m/p/A.java");

    // then: the slice published C alone, and the answer between the slices came from it,
    // incomplete while D waited; the request on D read D alone, which left the settle nothing
    assert!(more);
    assert_eq!(read_after_one, 3);
    assert_eq!(between.generation.generation.0, opened.0 + 1);
    assert!(matches!(
        summary_of(&between, "q/C.java"),
        Some(Summary::Indexed { .. })
    ));
    assert_eq!(summary_of(&between, "q/D.java"), Some(Summary::Pending));
    assert!(!between.completeness.is_complete());
    assert!(
        reasons(&between)
            .iter()
            .any(|r| matches!(r, IncompleteReason::PendingChanges { .. })),
        "{:?}",
        reasons(&between)
    );
    assert!(matches!(
        summary_of(&deferred, "q/D.java"),
        Some(Summary::Indexed { .. })
    ));
    assert!(!more_after);
    assert_eq!(indexed(&world), 4);
    assert!(after.completeness.is_complete(), "{:?}", reasons(&after));
}

#[test]
fn should_read_a_slice_of_the_view_asked_about_last_when_two_have_deferred_files() {
    // given: two views, each with one file its open deferred, opened in the order of their paths
    let world = World::new(&[("p/A.java", b"class A {}"), ("q/C.java", b"class C {}")]);
    world.nested(&[("p/N.java", b"class N {}"), ("q/O.java", b"class O {}")]);
    let mut service = world.deferring(0);
    let asked = |service: &mut given::Service, file: &str| {
        let answer = ask(service, file);
        service.finish(answer.id).unwrap();
        answer
    };
    let main = "/w/m/p/A.java";
    let nested = "/w/m/.claude/worktrees/n/p/N.java";
    asked(&mut service, main);
    asked(&mut service, nested);

    // when: two steps, the first of which is a rescan the new view has due
    block_on(service.settle(1)).unwrap();
    let more = block_on(service.settle(1)).unwrap();
    let main_after = asked(&mut service, main);
    let nested_after = asked(&mut service, nested);
    while block_on(service.settle(1)).unwrap() {}

    // then: the later one's file first, then the other's
    assert!(more);
    assert_eq!(summary_of(&main_after, "q/C.java"), Some(Summary::Pending));
    assert_ne!(
        summary_of(&nested_after, "q/O.java"),
        Some(Summary::Pending),
        "{:?}",
        reasons(&nested_after)
    );
    assert!(asked(&mut service, main).completeness.is_complete());
}

#[test]
fn should_read_the_files_that_write_the_name_first_when_a_view_is_partly_indexed() {
    // given: a view whose open read `p/` and deferred four files, the last of which names `A`, another
    // in Kotlin
    let world = World::new(&[
        ("p/A.java", b"class A {}"),
        ("q/C.java", b"class C {}"),
        ("q/D.java", b"class D {}"),
        ("q/K.kt", b"class K"),
        ("z/U.java", b"class U { A a; }"),
    ]);
    let mut service = world.deferring(0);
    let first = ask(&mut service, "/w/m/p/A.java");
    service.finish(first.id).unwrap();
    let root = uri("/w/m");
    let clock = FakeWallClock::at(1_800_000_000);
    let look = |service: &mut given::Service, name: &str| {
        let deadline = jfl_application::ClockDeadline::new(&clock, Duration::from_secs(1));
        block_on(service.unread_naming(&root, name, &deadline))
    };

    // when: the name is looked for, then as many files are read as it is waited for
    let before = (service.unread(&root), look(&mut service, "A"));
    block_on(service.settle(2)).unwrap();
    let after = (service.unread(&root), look(&mut service, "A"));
    let answer = ask(&mut service, "/w/m/p/A.java");

    // then: the two that may name it were read before the two that do not
    assert_eq!((before, after), ((4, 2), (2, 0)));
    assert_ne!(summary_of(&answer, "z/U.java"), Some(Summary::Pending));
    assert_eq!(summary_of(&answer, "q/C.java"), Some(Summary::Pending));
}

#[test]
fn should_count_the_files_that_cannot_be_indexed_when_they_may_write_the_name() {
    // given: two files the indexer refuses, one of which names `A`
    let world = World::new(&[
        ("p/A.java", b"class A {}"),
        ("p/C.java", b"BAD class C { A a; }"),
        ("p/D.java", b"BAD class D {}"),
        ("p/U.java", b"class U { A a; }"),
    ]);
    let mut service = world.service();
    let answer = ask(&mut service, "/w/m/p/A.java");
    let clock = FakeWallClock::at(1_800_000_000);
    let within = |budget| {
        let deadline = jfl_application::ClockDeadline::new(&clock, budget);
        block_on(service.unindexable_naming(&answer, &["A".to_owned()], &deadline))
    };

    // when: with time to look, and with none
    let (looked, late) = (within(Duration::from_secs(1)), within(Duration::ZERO));

    // then: a file not looked at may write it
    assert_eq!((looked, late), (1, 2));
}

#[test]
fn should_read_the_file_called_by_the_name_first_when_a_symbol_is_searched() {
    // given: a view whose open deferred files that write `Z`, and last the one called by it
    let world = World::new(&[
        ("p/A.java", b"class A {}"),
        ("q/C.java", b"class C { Z z; }"),
        ("q/D.java", b"class D { Z z; }"),
        ("q/Z.kt", b"class K"),
        ("z/E\u{301}.java", "class \u{c9} {}".as_bytes()),
        ("z/Z.java", b"class Z {}"),
    ]);
    let mut service = world.deferring(0);
    let first = ask(&mut service, "/w/m/p/A.java");
    service.finish(first.id).unwrap();
    let root = uri("/w/m");

    // when: the name is searched for, and one file is read
    let accented = service.unread_called(&root, "\u{c9}");
    let before = service.unread_called(&root, "Z");
    block_on(service.settle(1)).unwrap();
    let after = service.unread_called(&root, "Z");
    let answer = ask(&mut service, "/w/m/p/A.java");

    // then: that one, before those that only write the name; and a file is called by either spelling of its name
    assert_eq!((accented, before, after), (1, 1, 0));
    assert_ne!(summary_of(&answer, "z/Z.java"), Some(Summary::Pending));
    assert_eq!(summary_of(&answer, "q/C.java"), Some(Summary::Pending));
}

#[test]
fn should_read_the_file_called_by_the_name_first_when_the_view_is_listed_again() {
    // given: a view whose open deferred three files, the last called by a name that is searched for
    let world = World::new(&[
        ("p/A.java", b"class A {}"),
        ("q/C.java", b"class C {}"),
        ("q/D.java", b"class D {}"),
        ("z/Z.java", b"class Z {}"),
    ]);
    let mut service = world.deferring(0);
    let first = ask(&mut service, "/w/m/p/A.java");
    service.finish(first.id).unwrap();
    let root = uri("/w/m");
    let before = service.unread_called(&root, "Z");

    // when: a new file has the next request list the view again, and one file is read
    world.tree.write("m/a/B.java", b"class B {}").unwrap();
    let again = ask(&mut service, "/w/m/p/A.java");
    service.finish(again.id).unwrap();
    let listed = service.unread(&root);
    while service.unread(&root) == listed {
        block_on(service.settle(1)).unwrap();
    }
    let answer = ask(&mut service, "/w/m/p/A.java");

    // then: that one, though nobody searched since
    assert_eq!(before, 1);
    assert!(again.generation.generation > first.generation.generation);
    assert_ne!(summary_of(&answer, "z/Z.java"), Some(Summary::Pending));
    assert_eq!(summary_of(&answer, "q/C.java"), Some(Summary::Pending));
}

#[test]
fn should_keep_only_the_files_left_in_the_look_for_a_name_when_some_are_deleted_changed_and_read() {
    // given: a view whose open deferred 203 files, more than three looks of one batch (64 files) take. The last
    // three write `A`, which a look through all of them found; Git does not track the very last
    let mut files = vec![("p/A.java".to_owned(), &b"class A {}"[..])];
    files.extend((0..200).map(|n| (format!("q/C{n:03}.java"), &b"class C {}"[..])));
    files.extend(["z/U.java", "z/V.java"].map(|p| (p.to_owned(), &b"class U { A a; }"[..])));
    let files: Vec<(&str, &[u8])> = files.iter().map(|(p, b)| (p.as_str(), *b)).collect();
    let world = World::new(&files);
    world.tree.write("m/z/W.java", b"class W { A a; }").unwrap();
    let mut config = ServiceConfig::new("t1");
    (config.open_whole, config.parallelism) = (0, 1);
    let mut service = world.service_with(world.tree.clone(), config);
    let root = uri("/w/m");
    let first = ask(&mut service, "/w/m/p/A.java");
    service.finish(first.id).unwrap();
    let clock = FakeWallClock::at(1_800_000_000);
    let look = |service: &mut given::Service, budget| {
        let deadline = jfl_application::ClockDeadline::new(&clock, budget);
        block_on(service.unread_naming(&root, "A", &deadline))
    };
    let found = look(&mut service, Duration::from_secs(1));

    // when: two of the three are deleted, and a new file has the view listed again; a look has time for one batch
    world.tree.remove("m/z/V.java").unwrap();
    world.tree.remove("m/z/W.java").unwrap();
    world.tree.write("m/a/B.java", b"class B {}").unwrap();
    let again = ask(&mut service, "/w/m/p/A.java");
    service.finish(again.id).unwrap();
    let listed = (service.unread(&root), look(&mut service, Duration::ZERO));
    // and: one file is read; one is changed; then a hundred are read, some of them not looked at again
    block_on(service.settle(1)).unwrap();
    world.tree.write("m/q/C199.java", b"class C { }").unwrap();
    let one = ask(&mut service, "/w/m/p/A.java");
    service.finish(one.id).unwrap();
    block_on(service.settle(100)).unwrap();
    let rest = (service.unread(&root), look(&mut service, Duration::ZERO));

    // then: a deleted one is not waited for, unless Git tracks it and so still lists it: a slice finds it
    // gone. Found files are the first to be read, before the look comes to them again; no file that was read
    // is looked at, and a changed one counts once, found or not
    assert_eq!(found, 3);
    assert_eq!(listed, (202, 2 + 200 - 64));
    assert_ne!(summary_of(&one, "z/U.java"), Some(Summary::Pending));
    assert_eq!(summary_of(&one, "q/C000.java"), Some(Summary::Pending));
    assert_eq!(rest, (202 - 1 - 100, 101 - 64));
}

#[test]
fn should_publish_one_generation_per_listing_and_one_per_slice_when_the_view_is_not_watched() {
    // given: a view whose watch is refused, so each request that names no file lists it again; its open
    // deferred two files
    let world = World::new(&[
        ("p/A.java", b"class A {}"),
        ("q/C.java", b"class C {}"),
        ("q/D.java", b"class D {}"),
    ]);
    let mut config = ServiceConfig::new("t1");
    config.open_whole = 0;
    let mut service = world.service_with(RefusingWatch(world.tree.clone(), Arc::default()), config);
    let root = uri("/w/m");
    let at = uri("/w/m/p/A.java");
    let first = block_on(service.request(&at)).unwrap();
    service.finish(first.id).unwrap();
    let published = |service: &given::Service<RefusingWatch>| {
        let view = service.registry().view(&root).unwrap();
        (
            view.published.generation.0 - first.generation.generation.0,
            service.unread(&root),
        )
    };

    // when: a request, a slice of one file, and the same again
    let mut seen = vec![published(&service)];
    for _ in 0..2 {
        let asked = block_on(service.request_on_view(&at)).unwrap();
        service.finish(asked.id).unwrap();
        seen.push(published(&service));
        block_on(service.settle(1)).unwrap();
        seen.push(published(&service));
    }

    // then: the listing publishes a generation that reads none of the deferred files, the slice one that reads one
    assert_eq!(seen, [(0, 2), (1, 2), (2, 1), (3, 1), (4, 0)]);
}

#[test]
fn should_go_on_with_the_look_for_a_name_when_each_request_lists_the_view_again() {
    // given: a view with no watch, which each request that names no file lists again. Its open deferred more
    // files than two looks take, each of one batch (64 files): the last but one writes `A`. Git does not track the last
    let mut files = vec![("p/A.java".to_owned(), &b"class A {}"[..])];
    files.extend((0..130).map(|n| (format!("q/C{n:03}.java"), &b"class C {}"[..])));
    files.push(("z/U.java".to_owned(), b"class U { A a; }"));
    let files: Vec<(&str, &[u8])> = files.iter().map(|(p, b)| (p.as_str(), *b)).collect();
    let world = World::new(&files);
    world.tree.write("m/z/V.java", b"class V {}").unwrap();
    let mut config = ServiceConfig::new("t1");
    (config.open_whole, config.parallelism) = (0, 1);
    let mut service = world.service_with(RefusingWatch(world.tree.clone(), Arc::default()), config);
    let root = uri("/w/m");
    let first = block_on(service.request(&uri("/w/m/p/A.java"))).unwrap();
    service.finish(first.id).unwrap();
    let clock = FakeWallClock::at(1_800_000_000);

    // when: each of three requests has time for one batch, the last file is deleted after the first of them,
    // before a look comes to it, and then one file is read
    let mut left = Vec::new();
    let look = |service: &mut given::Service<RefusingWatch>| {
        let deadline = jfl_application::ClockDeadline::new(&clock, Duration::ZERO);
        block_on(service.unread_naming(&root, "A", &deadline))
    };
    let mut generation = first.generation.generation;
    for _ in 0..3 {
        let asked = block_on(service.request_on_view(&uri("/w/m/p/A.java"))).unwrap();
        service.finish(asked.id).unwrap();
        assert!(asked.generation.generation > generation, "not listed again");
        generation = asked.generation.generation;
        left.push(look(&mut service));
        let _ = world.tree.remove("m/z/V.java");
    }
    let unread = service.unread(&root);
    while service.unread(&root) == unread {
        block_on(service.settle(1)).unwrap();
    }
    let answer = block_on(service.request(&uri("/w/m/p/A.java"))).unwrap();

    // then: the one that writes the name was found and read. A file looked at before the last listing may
    // have changed, so it is still waited for, and the deleted one is not
    assert_eq!(left, [132 - 64, 131 - 64, 131 - 63]);
    assert_ne!(summary_of(&answer, "z/U.java"), Some(Summary::Pending));
    assert_eq!(summary_of(&answer, "q/C000.java"), Some(Summary::Pending));
}

#[test]
fn should_count_the_files_that_are_not_searched_when_they_may_write_the_name() {
    // given: files the indexer refuses and files in Kotlin, one of each naming `A`, and the files of `LKt` and of
    // `ÉKt`, the last with its accent by itself
    let world = World::new(&[
        ("p/B.java", b"class B { A a; }"),
        ("p/C.java", b"BAD class C { A a; }"),
        ("p/D.java", b"BAD class D {}"),
        ("p/K.kt", b"class K(val a: A)"),
        ("p/L.kt", b"fun f() = 1"),
        ("p/E\u{301}.kt", b"fun g() = 1"),
    ]);
    let mut service = world.service();
    let answer = ask(&mut service, "/w/m/p/B.java");
    let clock = FakeWallClock::at(1_800_000_000);
    let within = |name: &str, budget| {
        let deadline = jfl_application::ClockDeadline::new(&clock, budget);
        block_on(service.unsearched_naming(&answer, name, &deadline))
    };

    // when
    let second = Duration::from_secs(1);
    let looked = ["A", "LKt", "\u{c9}Kt", "X"].map(|name| within(name, second));
    let late = within("A", Duration::ZERO);

    // then: a file not looked at may write it
    assert_eq!((looked, late), ([2, 1, 1, 0], 3));
}

#[test]
fn should_count_no_file_of_a_build_tool_when_it_writes_the_name_searched() {
    // given: a name that only a POM holds, and one that a script holds as well
    let world = World::new(&[
        ("p/B.java", b"class B {}"),
        ("pom.xml", b"<project><name>Account</name></project>"),
        ("q/com.sun.source.util.Plugin", b"a.Account"),
        ("r/build.gradle", b"def b = new Ledger()"),
        ("r/pom.xml", b"<mainClass>a.Ledger</mainClass>"),
    ]);
    let clock = FakeWallClock::at(1_800_000_000);
    let deadline = || jfl_application::ClockDeadline::new(&clock, Duration::from_secs(1));
    let root = uri("/w/m");
    let mut unread = world.deferring(0);
    ask(&mut unread, "/w/m/p/B.java");
    let mut service = world.service();
    let answer = ask(&mut service, "/w/m/p/B.java");

    // when
    let looked = ["Account", "Ledger"]
        .map(|name| block_on(service.unsearched_naming(&answer, name, &deadline())));
    let waiting = block_on(unread.unread_naming(&root, "Account", &deadline()));

    // then: the script alone counts, before it is read as well
    assert_eq!((looked, waiting), ([0, 1], 1));
}

#[test]
fn should_look_at_a_file_again_when_it_changes_before_it_is_indexed() {
    // given: a deferred file that did not name `A` when it was looked at
    let world = World::new(&[
        ("p/A.java", b"class A {}"),
        ("q/C.java", b"class C {}"),
        ("z/U.java", b"class U {}"),
    ]);
    let mut service = world.deferring(0);
    let first = ask(&mut service, "/w/m/p/A.java");
    service.finish(first.id).unwrap();
    let root = uri("/w/m");
    let clock = FakeWallClock::at(1_800_000_000);
    let look = |service: &mut given::Service| {
        let deadline = jfl_application::ClockDeadline::new(&clock, Duration::from_secs(1));
        block_on(service.unread_naming(&root, "A", &deadline))
    };
    let before = look(&mut service);

    // when: it is made to name it, and another request takes the change
    world.tree.write("m/z/U.java", b"class U { A a; }").unwrap();
    let again = ask(&mut service, "/w/m/p/A.java");
    service.finish(again.id).unwrap();
    let after = look(&mut service);

    // then
    assert_eq!(summary_of(&again, "z/U.java"), Some(Summary::Pending));
    assert_eq!((before, after), (0, 1));
}

#[test]
fn should_prefetch_the_slice_and_the_next_when_settling() {
    // given: a view whose open read `p/` and deferred `q/C.java`, `q/D.java` and `q/E.java`
    let world = World::new(&[
        ("p/A.java", b"class A {}"),
        ("q/C.java", b"class C {}"),
        ("q/D.java", b"class D {}"),
        ("q/E.java", b"class E {}"),
    ]);
    let asked = Arc::new(Mutex::new(Vec::new()));
    let mut config = ServiceConfig::new("t1");
    config.open_whole = 0;
    let mut service =
        world.service_with(Prefetches(world.tree.clone(), Arc::clone(&asked)), config);
    let first = block_on(service.request(&uri("/w/m/p/A.java"))).unwrap();
    service.finish(first.id).unwrap();
    let at_open = asked.lock().unwrap().clone();

    // when: the settle in slices of one file
    let mut steps = 0;
    while block_on(service.settle(1)).unwrap() {
        steps += 1;
    }
    let settled = block_on(service.request(&uri("/w/m/p/A.java"))).unwrap();

    // then: nothing was prefetched for the open's own reads; each slice prefetched its file and
    // the next slice's, and the view settled complete, every file indexed once
    assert!(at_open.is_empty(), "{at_open:?}");
    assert_eq!(steps, 2);
    assert_eq!(
        *asked.lock().unwrap(),
        [
            vec!["q/C.java", "q/D.java"],
            vec!["q/D.java", "q/E.java"],
            vec!["q/E.java"],
        ]
    );
    assert!(
        settled.completeness.is_complete(),
        "{:?}",
        reasons(&settled)
    );
    assert_eq!(indexed(&world), 4);
}

#[test]
fn should_leave_the_deferred_files_to_the_settle_when_a_request_finds_a_commit() {
    // given: a view whose open deferred `q/C.java` and `q/D.java`, and a commit no watcher sees
    // (a linked worktree's `HEAD` lives outside its root)
    let (world, mut service) = two_packages();
    let first = ask(&mut service, "/w/m/p/A.java");
    service.finish(first.id).unwrap();
    world
        .probe
        .write(&uri("/w/m/p/A.java"), b"class A {}")
        .unwrap();
    world.probe.stage(&uri(MAIN), "p/A.java").unwrap();
    world.probe.commit(&uri(MAIN)).unwrap();

    // when: a request's stat sees the commit, so it runs the rescan; then the settle's slices
    let answer = ask(&mut service, "/w/m/p/A.java");
    service.finish(answer.id).unwrap();
    let read_by_the_request = indexed(&world);
    let more = block_on(service.settle(1)).unwrap();
    let read_by_one_slice = indexed(&world);
    let more_after = block_on(service.settle(1)).unwrap();
    let settled = ask(&mut service, "/w/m/p/A.java");

    // then: the rescan published the new HEAD and read no deferred file, so the answer is
    // incomplete with both still pending; each slice then read one
    assert_ne!(answer.generation.git, first.generation.git);
    assert_eq!(read_by_the_request, 2);
    assert_eq!(summary_of(&answer, "q/C.java"), Some(Summary::Pending));
    assert_eq!(summary_of(&answer, "q/D.java"), Some(Summary::Pending));
    assert!(!answer.completeness.is_complete());
    assert!(more);
    assert_eq!(read_by_one_slice, 3);
    assert!(!more_after);
    assert_eq!(indexed(&world), 4);
    assert!(
        settled.completeness.is_complete(),
        "{:?}",
        reasons(&settled)
    );
}

#[test]
fn should_read_the_requested_pending_file_and_leave_the_rest_when_a_request_finds_a_commit() {
    // given: a view whose open deferred `q/C.java` and `q/D.java`, and a commit no watcher sees
    let (world, mut service) = two_packages();
    let first = ask(&mut service, "/w/m/p/A.java");
    service.finish(first.id).unwrap();
    world
        .probe
        .write(&uri("/w/m/p/A.java"), b"class A {}")
        .unwrap();
    world.probe.stage(&uri(MAIN), "p/A.java").unwrap();
    world.probe.commit(&uri(MAIN)).unwrap();

    // when: a request on a file still pending sees the commit and runs the rescan inline; it needs
    // its own file, so the rescan may not leave it
    let answer = ask(&mut service, "/w/m/q/C.java");

    // then: the rescan read the requested file and left the other deferred one
    assert_ne!(answer.generation.git, first.generation.git);
    assert!(matches!(
        summary_of(&answer, "q/C.java"),
        Some(Summary::Indexed { .. })
    ));
    assert_eq!(summary_of(&answer, "q/D.java"), Some(Summary::Pending));
    assert_eq!(indexed(&world), 3);
    assert!(!answer.completeness.is_complete());
}

#[test]
fn should_read_one_slice_per_step_when_a_hint_asks_for_a_rescan_during_the_settle() {
    // given: a view settling one file a slice, its first slice read
    let (world, mut service) = two_packages();
    let first = ask(&mut service, "/w/m/p/A.java");
    service.finish(first.id).unwrap();
    assert!(block_on(service.settle(1)).unwrap());
    let before = indexed(&world);

    // when: a hint that names no Java file (as a `.git` change does) asks for a rescan, and the
    // settle steps on
    world.tree.write("m/build.gradle", b"plugins {}").unwrap();
    let more = block_on(service.settle(1)).unwrap();
    let read_by_the_rescan = indexed(&world) - before;
    let more_after = block_on(service.settle(1)).unwrap();
    let settled = ask(&mut service, "/w/m/p/A.java");

    // then: the step that ran the rescan read no deferred file and left one; the next read it
    assert_eq!(before, 3);
    assert!(more);
    assert_eq!(read_by_the_rescan, 0);
    assert!(!more_after);
    assert_eq!(indexed(&world), 4);
    assert!(
        settled.completeness.is_complete(),
        "{:?}",
        reasons(&settled)
    );
}

#[test]
fn should_read_a_file_created_during_the_settle_and_leave_the_deferred_ones_when_it_is_asked_for() {
    // given: a view whose open deferred `q/C.java` and `q/D.java`
    let (world, mut service) = two_packages();
    let first = ask(&mut service, "/w/m/p/A.java");
    service.finish(first.id).unwrap();

    // when: a file is created in the view and asked for: a part takes it, finds it unknown to
    // the generation and asks for a rescan, whose listing admits it
    world.tree.write("m/q/E.java", b"class E {}").unwrap();
    let answer = ask(&mut service, "/w/m/q/E.java");

    // then: the request read the new file alone, and the deferred ones wait for the settle
    assert_eq!(indexed(&world), 3);
    assert!(matches!(
        summary_of(&answer, "q/E.java"),
        Some(Summary::Indexed { .. })
    ));
    assert_eq!(summary_of(&answer, "q/C.java"), Some(Summary::Pending));
    assert_eq!(summary_of(&answer, "q/D.java"), Some(Summary::Pending));
    assert!(!answer.completeness.is_complete());
}

#[test]
fn should_read_only_the_requested_file_when_a_request_finds_it_pending() {
    // given
    let (world, mut service) = two_packages();
    let first = ask(&mut service, "/w/m/p/A.java");
    service.finish(first.id).unwrap();

    // when
    let answer = ask(&mut service, "/w/m/q/C.java");

    // then
    assert_eq!(indexed(&world), 3);
    assert!(matches!(
        summary_of(&answer, "q/C.java"),
        Some(Summary::Indexed { .. })
    ));
    assert_eq!(summary_of(&answer, "q/D.java"), Some(Summary::Pending));
    assert!(!answer.completeness.is_complete());
}

#[test]
fn should_settle_from_the_disk_when_a_pending_file_changes_before_settle() {
    // given
    let (world, mut service) = two_packages();
    let first = ask(&mut service, "/w/m/p/A.java");
    service.finish(first.id).unwrap();
    world
        .tree
        .write("m/q/C.java", b"class C { int longer; }")
        .unwrap();

    // when
    block_on(service.settle(usize::MAX)).unwrap();
    let answer = ask(&mut service, "/w/m/q/C.java");

    // then
    let entry = answer.generation.index.get(&rel("q/C.java")).unwrap();
    assert_eq!(entry.seen.stat.map(|s| s.size), Some(23));
    assert!(answer.completeness.is_complete(), "{:?}", reasons(&answer));
}

#[test]
fn should_drop_a_pending_file_from_the_count_when_it_is_deleted_before_settle() {
    // given
    let (world, mut service) = two_packages();
    let first = ask(&mut service, "/w/m/p/A.java");
    service.finish(first.id).unwrap();
    world.tree.remove("m/q/D.java").unwrap();

    // when
    block_on(service.settle(usize::MAX)).unwrap();
    let answer = ask(&mut service, "/w/m/p/A.java");

    // then
    assert_eq!(indexed(&world), 3);
    assert_eq!(summary_of(&answer, "q/D.java"), Some(Summary::Absent));
    assert!(answer.completeness.is_complete(), "{:?}", reasons(&answer));
}

#[test]
fn should_keep_at_most_the_cap_for_the_store_when_more_summaries_wait() {
    // given
    let world = World::new(&[
        ("A.java", b"class A {}"),
        ("B.java", b"class B {}"),
        ("C.java", b"class C {}"),
    ]);
    let mut config = ServiceConfig::new("t1");
    config.unwritten_cap = 2;
    let mut service = world.service_with(world.tree.clone(), config);
    let answer = ask(&mut service, "/w/m/A.java");
    service.finish(answer.id).unwrap();

    // when
    let left = block_on(service.write_back(usize::MAX));

    // then
    assert_eq!(left, 0);
    assert_eq!(service.ports().2.stats().entries, 2);
    assert!(answer.completeness.is_complete(), "{:?}", reasons(&answer));
}

#[test]
fn should_read_every_pending_file_when_sync_runs_before_settle() {
    // given
    let (world, mut service) = two_packages();
    let first = ask(&mut service, "/w/m/p/A.java");
    service.finish(first.id).unwrap();

    // when
    block_on(service.sync(&uri("/w/m/p/A.java"))).unwrap();
    let answer = ask(&mut service, "/w/m/p/A.java");

    // then
    assert_eq!(indexed(&world), 4);
    assert!(answer.completeness.is_complete(), "{:?}", reasons(&answer));
    assert!(!block_on(service.settle(usize::MAX)).unwrap());
}

#[test]
fn should_refuse_the_request_when_the_worktree_cannot_be_resolved() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    let io = RepoProbeError::Io(std::io::ErrorKind::Other);
    world.probe.fail_with(Some(io));
    let mut service = world.service();

    // when
    let refused = block_on(service.request(&uri("/w/m/A.java")));
    let outside = {
        world.probe.fail_with(None);
        block_on(service.request(&uri("/elsewhere/A.java")))
    };

    // then
    assert_eq!(refused.err(), Some(ServiceError::Probe(io)));
    assert_eq!(outside.err(), Some(ServiceError::NotInWorktree));
}

#[test]
fn should_return_from_sync_when_a_rescan_started_after_it_has_published() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    world.tree.lose_cookies(true);
    let mut service = world.service();
    let first = ask(&mut service, "/w/m/A.java");
    service.finish(first.id).unwrap();

    // when
    let generation = block_on(service.sync(&uri("/w/m/A.java"))).unwrap();

    // then
    assert!(generation > first.generation.generation);
    let view = service.registry().view(&uri(MAIN)).unwrap();
    assert!(view.certain);
}

#[test]
fn should_keep_a_nested_worktree_file_out_of_the_parent_when_it_is_edited() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    world.tree.mkdir("m/sub/.git").unwrap();
    world.tree.write("m/sub/X.java", b"class X {}").unwrap();
    let mut service = world.service();
    let first = ask(&mut service, "/w/m/A.java");
    service.finish(first.id).unwrap();
    world
        .tree
        .write("m/sub/X.java", b"class X { int a; }")
        .unwrap();

    // when
    let answer = ask(&mut service, "/w/m/A.java");

    // then
    assert_eq!(paths(&answer), ["A.java"]);
    assert!(answer.completeness.is_complete(), "{:?}", reasons(&answer));
}

#[test]
fn should_keep_a_new_worktree_out_of_the_parent_when_it_is_created_under_it() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    let mut service = world.service();
    let first = ask(&mut service, "/w/m/A.java");
    service.finish(first.id).unwrap();
    world.tree.write("m/wt/.git", b"gitdir: elsewhere").unwrap();
    world.tree.write("m/wt/Y.java", b"class Y {}").unwrap();

    // when
    let answer = ask(&mut service, "/w/m/A.java");

    // then
    assert_eq!(paths(&answer), ["A.java"]);
    assert!(answer.completeness.is_complete(), "{:?}", reasons(&answer));
}

#[test]
fn should_keep_an_ignored_file_out_of_the_view_when_it_is_hinted_or_asked_for() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    world.tree.write("m/.gitignore", b"gen/").unwrap();
    let mut service = world.service();
    let first = ask(&mut service, "/w/m/A.java");
    service.finish(first.id).unwrap();
    world.tree.write("m/gen/G.java", b"class G {}").unwrap();

    // when
    let hinted = ask(&mut service, "/w/m/A.java");
    service.finish(hinted.id).unwrap();
    let asked = ask(&mut service, "/w/m/gen/G.java");

    // then
    assert_eq!(paths(&hinted), ["A.java"]);
    assert_eq!(paths(&asked), ["A.java"]);
    assert!(hinted.completeness.is_complete(), "{:?}", reasons(&hinted));
}

#[test]
fn should_drop_a_nested_view_s_files_from_the_parent_when_the_nested_view_opens() {
    // given
    let world = World::new(&[("A.java", b"class A {}"), ("later/Z.java", b"class Z {}")]);
    let mut service = world.service();
    let before = ask(&mut service, "/w/m/A.java");
    service.finish(before.id).unwrap();
    world
        .probe
        .add_worktree(&uri(MAIN), &uri("/w/m/later"), "later")
        .unwrap();
    world.tree.write("m/later/.git", b"gitdir: x").unwrap();
    let nested = ask(&mut service, "/w/m/later/Z.java");
    service.finish(nested.id).unwrap();

    // when
    let after = ask(&mut service, "/w/m/A.java");

    // then
    assert!(paths(&before).contains(&"later/Z.java".to_owned()));
    assert_eq!(nested.view, uri("/w/m/later"));
    assert_eq!(paths(&after), ["A.java"]);
    assert!(after.completeness.is_complete(), "{:?}", reasons(&after));
}

#[test]
fn should_hear_of_a_file_written_during_the_open_scan_when_the_watch_came_first() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    let mut service = world.service_over(LateWriter(world.tree.clone(), AtomicBool::new(false)));

    // when
    let answer = block_on(service.request(&uri("/w/m/A.java"))).unwrap();

    // then
    assert!(world.tree.exists("m/Late.java"));
    assert_eq!(paths(&answer), ["A.java", "Late.java"]);
    assert!(answer.completeness.is_complete(), "{:?}", reasons(&answer));
}

#[test]
fn should_rescan_when_a_hint_names_no_java_file() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    let mut service = world.service();
    let first = ask(&mut service, "/w/m/A.java");
    service.finish(first.id).unwrap();
    world.tree.write("m/build.gradle", b"plugins {}").unwrap();

    // when
    let answer = ask(&mut service, "/w/m/A.java");

    // then
    assert!(answer.generation.generation > first.generation.generation);
    assert!(answer.completeness.is_complete(), "{:?}", reasons(&answer));
}

#[test]
fn should_count_other_language_files_again_when_one_is_created_or_removed() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    let mut service = world.service();
    let first = ask(&mut service, "/w/m/A.java");
    service.finish(first.id).unwrap();
    let a = jfl_domain::RelPath::new("A.java").unwrap();

    // when: a Kotlin file created, edited, then removed
    world.tree.write("m/src/L.kt", b"class K : f()").unwrap();
    let created = ask(&mut service, "/w/m/A.java");
    service.finish(created.id).unwrap();
    world.tree.write("m/src/L.kt", b"class K : g()").unwrap();
    let edited = ask(&mut service, "/w/m/A.java");
    service.finish(edited.id).unwrap();
    world.tree.remove("m/src/L.kt").unwrap();
    let removed = ask(&mut service, "/w/m/A.java");

    // then: each change is published, and what the file holds with it
    assert_eq!(first.other_sources().seen_from(&a), 0);
    assert!(created.generation.generation > first.generation.generation);
    assert_eq!(created.other_sources().seen_from(&a), 1);
    assert!(edited.generation.generation > created.generation.generation);
    assert_eq!([naming(&created, "f"), naming(&created, "g")], [1, 0]);
    assert_eq!([naming(&edited, "f"), naming(&edited, "g")], [0, 1]);
    assert_eq!(edited.other_sources().seen_from(&a), 1);
    assert!(removed.generation.generation > edited.generation.generation);
    assert_eq!(removed.other_sources().seen_from(&a), 0);
}

/// How many files of other languages of the answer's generation may have the type `name` for a supertype.
#[cfg(test)]
fn naming(answer: &Answer, name: &str) -> u32 {
    let types = jfl_application::TypeNames::new([(name, false)]);
    let files = answer.other_sources();
    files.mentioning(&rel("A.java"), &types, || false).unwrap()
}

/// Whether each of `paths` may have its fields made private, by the answer's settings.
#[cfg(test)]
fn private<const N: usize>(answer: &Answer, paths: [&str; N]) -> [bool; N] {
    let settings = answer.settings();
    paths.map(|path| settings.may_be_private(&rel(path)))
}

#[cfg(test)]
const PRIVATE: &[u8] = b"lombok.fieldDefaults.defaultPrivate = true";

#[test]
fn should_read_the_settings_again_when_a_config_of_the_view_changes() {
    // given: a view read whole, and one whose open defers the config's directory; the config is one Git ignores
    for budget in [256, 1] {
        let world = World::new(&[("A.java", b"class A {}"), ("p/B.java", b"class B {}")]);
        world.tree.write("m/.gitignore", b"lombok.config").unwrap();
        world.tree.write("m/p/lombok.config", PRIVATE).unwrap();
        let mut service = world.deferring(budget);
        let mut seen = Vec::new();
        let mut note = |answer: Answer| {
            seen.push(private(&answer, ["A.java", "p/B.java"]));
            answer
        };
        // when: opened, edited, one more made, and both removed
        let opened = note(ask_view(&mut service));
        world.tree.write("m/p/lombok.config", b"").unwrap();
        note(ask_view(&mut service));
        world.tree.write("m/lombok.config", PRIVATE).unwrap();
        note(ask_view(&mut service));
        world.tree.remove("m/lombok.config").unwrap();
        world.tree.remove("m/p/lombok.config").unwrap();
        let last = note(ask_view(&mut service));
        // then
        let expected = [[false, true], [false, false], [true, true], [false, false]];
        assert_eq!(seen, expected, "{budget}");
        assert!(last.generation.generation > opened.generation.generation);
        assert_eq!(opened.completeness.is_complete(), budget == 256);
    }
}

#[test]
fn should_count_only_a_config_as_one_when_files_have_no_summary() {
    // given: a config that says nothing, and one source that waits to be read
    let world = World::new(&[
        ("A.java", b"class A {}"),
        ("p/B.java", b"class B {}"),
        ("p/lombok.config", b""),
    ]);
    let mut answer = ask_view(&mut world.deferring(1));
    assert_eq!(summary_of(&answer, "p/B.java"), Some(Summary::Pending));
    let config = rel("p/lombok.config");
    let mut seen = vec![private(&answer, ["A.java", "p/B.java"])];
    // when: the config has none either, for each reason there is, and then is gone
    let none = [Some(Summary::Gap), Some(Summary::Pending), None];
    for summary in none.into_iter().chain([Some(Summary::Absent)]) {
        let index = &mut Arc::make_mut(&mut answer.generation).index;
        let mut entry = index.get(&config).unwrap().clone();
        entry.summary = summary;
        index.insert(config.clone(), entry);
        seen.push(private(&answer, ["A.java", "p/B.java"]));
    }
    // then
    let (no, unknown) = ([false, false], [false, true]);
    assert_eq!(seen, [no, unknown, unknown, unknown, no]);
}

#[test]
fn should_read_the_settings_again_when_a_config_above_the_root_changes() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    let mut service = world.service();
    let mut answers = vec![ask_view(&mut service)];
    // when: made, left alone, edited to say nothing, one that cannot be read, and removed; no watch is there
    world.tree.write("lombok.config", PRIVATE).unwrap();
    answers.push(ask_view(&mut service));
    answers.push(ask_view(&mut service));
    world.tree.write("lombok.config", b"").unwrap();
    answers.push(ask_view(&mut service));
    world.tree.deny("lombok.config", true);
    answers.push(ask_view(&mut service));
    world.tree.remove("lombok.config").unwrap();
    answers.push(ask_view(&mut service));
    // then: each change is in a generation of its own
    let seen: Vec<bool> = answers
        .iter()
        .map(|a| private(a, ["A.java"]) == [true])
        .collect();
    assert_eq!(seen, [false, true, true, false, true, false]);
    let generations: Vec<_> = answers.iter().map(|a| a.generation.generation).collect();
    let new: Vec<bool> = generations.windows(2).map(|two| two[1] > two[0]).collect();
    assert_eq!(new, [true, false, true, true, true]);
    for answer in &answers {
        assert!(answer.completeness.is_complete(), "{:?}", reasons(answer));
    }
}

/// `/w/m` with a tracked file in an ignored directory, in which no change is heard.
#[cfg(test)]
fn beside_an_ignored_file() -> World {
    let world = World::new(&[("A.java", b"class A {}"), ("gen/p/B.java", b"class B {}")]);
    world.tree.write("m/.gitignore", b"gen/").unwrap();
    world.tree.deafen("m/gen", true);
    world
}

#[test]
fn should_read_a_config_when_it_is_beside_a_tracked_file_in_an_ignored_directory() {
    // given: a tracked file that the listing leaves out, where no watch is
    let world = beside_an_ignored_file();
    let mut service = world.service();
    let paths = ["A.java", "gen/p/B.java"];
    let before = ask_view(&mut service);
    // when: one is made above it, changed, made a link, and removed
    world.tree.write("m/gen/lombok.config", PRIVATE).unwrap();
    let made = ask_view(&mut service);
    world
        .tree
        .write("m/gen/lombok.config", b"# nothing")
        .unwrap();
    let edited = ask_view(&mut service);
    world.tree.remove("m/gen/lombok.config").unwrap();
    world.tree.link("m/gen/lombok.config", false).unwrap();
    let linked = ask_view(&mut service);
    let still = ask_view(&mut service);
    world.tree.remove("m/gen/lombok.config").unwrap();
    let removed = ask_view(&mut service);
    // then: where a link leads is not known, and once a scan found it, neither is how many there are
    let answers = [&before, &made, &edited, &linked, &still, &removed];
    let (none, below, all) = ([false, false], [false, true], [true, true]);
    let seen = answers.map(|answer| private(answer, paths));
    assert_eq!(seen, [none, below, none, below, all, none]);
}

#[test]
fn should_see_a_link_when_it_comes_where_an_answer_saw_the_config_gone() {
    // given
    let world = beside_an_ignored_file();
    world.tree.write("m/gen/lombok.config", PRIVATE).unwrap();
    let mut service = world.service();
    let paths = ["A.java", "gen/p/B.java"];
    let opened = ask_view(&mut service);
    // when: a request between the removal and the link
    world.tree.remove("m/gen/lombok.config").unwrap();
    let removed = ask_view(&mut service);
    world.tree.link("m/gen/lombok.config", false).unwrap();
    let linked = ask_view(&mut service);
    let still = ask_view(&mut service);
    world.tree.remove("m/gen/lombok.config").unwrap();
    let gone = ask_view(&mut service);
    // then
    let answers = [&opened, &removed, &linked, &still, &gone];
    let (none, below, all) = ([false, false], [false, true], [true, true]);
    let seen = answers.map(|answer| private(answer, paths));
    assert_eq!(seen, [below, none, all, all, none]);
}

#[test]
fn should_publish_nothing_when_a_directory_has_a_config_s_name() {
    // given: one that takes the place of a config in an ignored directory
    let world = beside_an_ignored_file();
    world.tree.write("m/gen/lombok.config", PRIVATE).unwrap();
    let mut service = world.service();
    ask_view(&mut service);
    world.tree.remove("m/gen/lombok.config").unwrap();
    world.tree.mkdir("m/gen/lombok.config").unwrap();
    let (taken, _) = twice(&mut service);
    let listed = world.tree.listings();
    // when
    let (first, second) = twice(&mut service);
    // then
    assert!(second.completeness.is_complete(), "{:?}", reasons(&second));
    assert_eq!(first.generation.generation, second.generation.generation);
    assert_eq!(world.tree.listings(), listed);
    // Lombok reads nothing there, but what the file system may show it later is not known.
    assert_eq!(private(&taken, ["gen/p/B.java"]), [true]);
}

#[test]
fn should_publish_nothing_when_a_tracked_config_stays_away() {
    // given: Git goes on tracking it, so the view goes on asking for it
    let world = World::new(&[("A.java", b"class A {}"), ("gen/lombok.config", PRIVATE)]);
    world.tree.write("m/.gitignore", b"gen/").unwrap();
    world.tree.deafen("m/gen", true);
    world.tree.remove("m/gen/lombok.config").unwrap();
    let mut service = world.service();
    ask_view(&mut service);
    let listed = world.tree.listings();
    // when
    let (first, second) = twice(&mut service);
    // then
    assert!(second.completeness.is_complete(), "{:?}", reasons(&second));
    assert_eq!(first.generation.generation, second.generation.generation);
    assert_eq!(world.tree.listings(), listed);
}

#[test]
fn should_see_a_link_when_the_config_went_between_a_listing_and_its_read() {
    // given: a config that a rescan finds, and that is gone once it looks at the files
    let world = beside_an_ignored_file();
    let moment = given::Moment::default();
    let tree = given::Interrupted(world.tree.clone(), Arc::clone(&moment));
    let mut service = world.service_over(tree);
    let paths = ["A.java", "gen/p/B.java"];
    ask_view(&mut service);
    let disk = world.tree.clone();
    let remove = move || disk.remove("m/gen/lombok.config").unwrap();
    *moment.lock().unwrap() = Some((given::Call::Stat, false, Box::new(remove)));
    world.tree.write("m/gen/lombok.config", PRIVATE).unwrap();
    let without = ask_view(&mut service);
    // when
    world.tree.link("m/gen/lombok.config", false).unwrap();
    let linked = ask_view(&mut service);
    // then
    assert!(moment.lock().unwrap().is_none());
    assert_eq!(private(&without, paths), [false, false]);
    assert_eq!(private(&linked, paths), [true, true]);
}

#[test]
fn should_not_know_the_settings_when_a_config_may_be_where_it_cannot_look() {
    // given: a directory that may not be read, a config that may not be looked at beside an ignored file, a tracked
    // one whose path is not UTF-8, and a file name of which it is not sure what Git's rules see, which hides none
    let unreadable = beside_an_ignored_file();
    unreadable.tree.write("m/q/C.java", b"class C {}").unwrap();
    unreadable.tree.unreadable("m/q").unwrap();
    let denied = beside_an_ignored_file();
    denied.tree.deny("m/gen/lombok.config", true);
    let unnamed = beside_an_ignored_file();
    let root = uri(MAIN);
    unnamed
        .probe
        .write_below_non_utf8(&root, "lombok.config", PRIVATE)
        .unwrap();
    unnamed.probe.stage(&root, ".").unwrap();
    let unsure = beside_an_ignored_file();
    unsure
        .probe
        .set_config(&root, "core.precomposeUnicode", "true")
        .unwrap();
    unsure.tree.write("m/\u{2126}.java", b"class Y {}").unwrap();
    // when
    let answers = [&unreadable, &denied, &unnamed, &unsure].map(|w| ask_view(&mut w.service()));
    // then
    let seen = answers.map(|answer| private(&answer, ["A.java"]));
    assert_eq!(seen, [[true], [true], [true], [false]]);
}

#[test]
fn should_not_know_the_settings_when_a_link_takes_a_config_s_place() {
    // given
    let world = World::new(&[("A.java", b"class A {}"), ("p/lombok.config", b"")]);
    let mut service = world.service();
    let plain = ask_view(&mut service);
    // when
    world.tree.remove("m/p/lombok.config").unwrap();
    world.tree.link("m/p/lombok.config", false).unwrap();
    let linked = ask_view(&mut service);
    world.tree.remove("m/p/lombok.config").unwrap();
    world.tree.write("m/p/lombok.config", b"").unwrap();
    let again = ask_view(&mut service);
    // then
    let seen = [&plain, &linked, &again].map(|answer| private(answer, ["p/B.java"]));
    assert_eq!(seen, [[false], [true], [false]]);
}

#[test]
fn should_know_a_build_when_its_settings_file_is_a_link() {
    // given: a sample whose settings file is added as a link, then a file, then gone
    let world = World::new(&[("A.java", b"class A {}"), ("s/B.java", b"class B {}")]);
    let mut service = world.service();
    let mut answers = vec![ask_view(&mut service)];
    // when
    for step in 0..3 {
        match step {
            0 => world.tree.link("m/s/settings.gradle", false).unwrap(),
            1 => {
                world.tree.remove("m/s/settings.gradle").unwrap();
                world.tree.write("m/s/settings.gradle", b"").unwrap();
            }
            _ => world.tree.remove("m/s/settings.gradle").unwrap(),
        }
        answers.push(ask_view(&mut service));
    }
    // then
    let [a, b] = ["A.java", "s/B.java"].map(|path| RelPath::new(path).unwrap());
    let one = |answer: &Answer| answer.other_sources().are_of_one_build(&a, &b);
    let seen: Vec<bool> = answers.iter().map(one).collect();
    assert_eq!(seen, [true, false, false, true]);
    // and a snapshot is kept by the generation, so the link has made a new one
    let generations: Vec<_> = answers.iter().map(|a| a.generation.generation).collect();
    assert!(generations.is_sorted_by(|a, b| a < b), "{generations:?}");
}

#[test]
fn should_take_a_config_for_one_that_may_say_anything_when_it_cannot_be_read() {
    // given
    let long = vec![b' '; jfl_application::lombok_config::MAX_CONFIG_BYTES + 1];
    let world = World::new(&[("A.java", b"class A {}"), ("p/lombok.config", &long)]);
    // when
    let answer = ask_view(&mut world.service());
    // then
    assert_eq!(private(&answer, ["A.java", "p/B.java"]), [false, true]);
    assert!(answer.settings().may_write_any());
}

#[test]
fn should_count_an_unread_file_of_another_language_when_the_open_defers_it() {
    // given: a Kotlin file whose class has `g` alone above it, in a view whose open reads one directory; then the
    // same view in a service started again over the same store
    let files: [(&str, &[u8]); 3] = [
        ("A.java", b"class A {}"),
        ("k/K.kt", b"class K : g()"),
        ("k/B.java", b"class B {}"),
    ];
    let world = World::new(&files);
    let mut seen = Vec::new();
    for _ in 0..2 {
        let mut service = world.deferring(1);
        // when
        let first = ask(&mut service, "/w/m/A.java");
        service.finish(first.id).unwrap();
        assert!(!block_on(service.settle(usize::MAX)).unwrap());
        let settled = ask(&mut service, "/w/m/A.java");
        service.finish(settled.id).unwrap();
        block_on(service.write_back(usize::MAX));
        for answer in [&first, &settled] {
            let counts = [naming(answer, "f"), naming(answer, "g")];
            seen.push((answer.completeness.is_complete(), counts));
        }
    }
    // then: until it is read it may name anything, and nothing is complete; the restarted service
    // knows no more of it than the first did
    let (unread, read) = ((false, [1, 1]), (true, [0, 1]));
    assert_eq!(seen, [unread, read, unread, read]);
}

#[test]
fn should_hold_the_names_of_one_content_once_when_two_views_and_two_languages_hold_it() {
    // given: one text as Kotlin in two views, and as Groovy
    let text = b"foo";
    let world = World::new(&[
        ("A.java", b"class A {}"),
        ("K.kt", text),
        ("G.groovy", text),
    ]);
    world.nested(&[("A.java", b"class A {}"), ("K.kt", text)]);
    let mut service = world.service();
    // when
    let main = ask(&mut service, "/w/m/A.java");
    let nested = ask(&mut service, "/w/m/.claude/worktrees/n/A.java");
    // then
    let names = |answer: &Answer, path| match summary_of(answer, path) {
        Some(Summary::Other {
            key: Some(_),
            names,
        }) => names,
        other => panic!("{path}: {other:?}"),
    };
    let kotlin = names(&main, "K.kt");
    assert!(Arc::ptr_eq(&kotlin, &names(&nested, "K.kt")));
    assert!(!Arc::ptr_eq(&kotlin, &names(&main, "G.groovy")));
    assert_ne!(summary_of(&main, "K.kt"), summary_of(&main, "G.groovy"));
}

#[test]
fn should_count_a_file_of_another_language_for_every_target_when_it_cannot_be_read_as_text() {
    // given: Kotlin that is no UTF-8, and Kotlin larger than what is read: by a byte, which the reader
    // still reads whole (it leaves room for a byte-order mark), and by more, which it cuts
    let limit = jfl_application::syntax_indexer::MAX_SOURCE_BYTES;
    let (large, cut) = (vec![b' '; limit + 1], vec![b' '; limit + 5]);
    let world = World::new(&[
        ("A.java", b"class A {}"),
        ("K.kt", b"caf\xE9"),
        ("L.kt", &large),
        ("C.kt", &cut),
        ("M.kt", b"class K : g()"),
    ]);
    let mut service = world.service();
    // when
    let answer = ask(&mut service, "/w/m/A.java");
    // then: all three count for a name none shows, and what is said of Java alone stays complete
    assert_eq!([naming(&answer, "f"), naming(&answer, "g")], [3, 4]);
    assert!(answer.completeness.is_complete(), "{:?}", reasons(&answer));
}

#[test]
fn should_see_an_edit_of_a_tracked_file_of_another_language_when_no_event_tells_of_it() {
    // given: a tracked Kotlin file in an ignored directory, where no watch is
    let world = World::new(&[
        ("A.java", b"class A {}"),
        (".gitignore", b"gen/\n"),
        ("gen/K.kt", b"class K : f()"),
    ]);
    let mut service = world.service();
    let first = ask(&mut service, "/w/m/A.java");
    service.finish(first.id).unwrap();
    // when
    world
        .tree
        .write_unheard("m/gen/K.kt", b"class K : g()")
        .unwrap();
    let after = ask(&mut service, "/w/m/A.java");
    // then
    assert_eq!([naming(&first, "f"), naming(&first, "g")], [1, 0]);
    assert_eq!([naming(&after, "f"), naming(&after, "g")], [0, 1]);
}

#[test]
fn should_count_a_tracked_other_language_file_when_the_listing_cannot_see_it() {
    // given: a Kotlin file the index tracks under a `.gitignore`d directory, and one under a
    // build's output directory, which the listing skips
    let world = World::new(&[
        ("A.java", b"class A {}"),
        (".gitignore", b"gen/\n"),
        ("gen/L.kt", b"fun f() {}"),
        ("build.gradle", b"plugins {}"),
        ("build/K.kt", b"fun k() {}"),
    ]);
    let mut service = world.service();
    let a = jfl_domain::RelPath::new("A.java").unwrap();

    // when
    let answer = ask(&mut service, "/w/m/A.java");

    // then: both tracked files count; the build script counts for build logic only
    assert_eq!(answer.other_sources().seen_from(&a), 2);
    assert_eq!(answer.other_sources().total(), 3);
}

#[test]
fn should_ignore_another_daemon_s_cookie_when_it_is_hinted() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    let mut service = world.service();
    let first = ask(&mut service, "/w/m/A.java");
    service.finish(first.id).unwrap();
    world.tree.write("m/.jfl-cookie-other9-2", b"").unwrap();

    // when
    let answer = ask(&mut service, "/w/m/A.java");

    // then
    assert_eq!(answer.generation.generation, first.generation.generation);
    assert!(answer.completeness.is_complete(), "{:?}", reasons(&answer));
}

#[test]
fn should_sweep_stale_cookies_and_keep_fresh_ones_when_a_view_opens() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    world.tree.write("m/.jfl-cookie-gone1-4", b"").unwrap();
    world.tree.write("m/.jfl-cookie-live2-5", b"").unwrap();
    world
        .tree
        .set_mtime("m/.jfl-cookie-live2-5", 1_800_000_000)
        .unwrap();
    world.tree.write("m/.jfl-cookie-notacookie", b"").unwrap();
    let mut service = world.service();

    // when
    let answer = ask(&mut service, "/w/m/A.java");

    // then
    assert!(!world.tree.exists("m/.jfl-cookie-gone1-4"));
    assert!(world.tree.exists("m/.jfl-cookie-live2-5"));
    assert!(world.tree.exists("m/.jfl-cookie-notacookie"));
    assert!(answer.completeness.is_complete(), "{:?}", reasons(&answer));
}

#[test]
fn should_take_the_next_name_and_keep_the_file_when_a_cookie_name_is_taken() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    world.tree.write("m/.jfl-cookie-t1-1", b"theirs").unwrap();
    world
        .tree
        .set_mtime("m/.jfl-cookie-t1-1", 1_800_000_000)
        .unwrap();
    let mut service = world.service();

    // when
    let answer = ask(&mut service, "/w/m/A.java");

    // then
    assert!(world.tree.exists("m/.jfl-cookie-t1-1"));
    assert_eq!(answer.cookie_round_trips.len(), 1);
    assert!(answer.completeness.is_complete(), "{:?}", reasons(&answer));
}

#[test]
fn should_answer_partly_indexed_when_a_directory_is_another_filesystem() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    world.tree.mount("m/mnt").unwrap();
    world.tree.write("m/mnt/R.java", b"class R {}").unwrap();
    let mut service = world.service();

    // when
    let answer = ask(&mut service, "/w/m/A.java");

    // then
    assert_eq!(paths(&answer), ["A.java"]);
    assert!(
        reasons(&answer).contains(&IncompleteReason::ModulePartlyIndexed {
            module: ModuleName::worktree(),
            indexed: 1,
            files: 2,
        })
    );
}

#[test]
fn should_publish_nothing_when_an_unchanged_view_is_asked_without_a_file() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    world.nested(&[("A.java", b"class A {}")]);
    let mut service = world.service();
    let first = ask_view(&mut service);

    // when
    let again = ask_view(&mut service);

    // then: the generation the view opened with, its one cookie waited for
    for answer in [&first, &again] {
        assert!(answer.completeness.is_complete(), "{:?}", reasons(answer));
        assert_eq!(answer.generation.generation.0, 1);
        assert_eq!(answer.cookie_round_trips.len(), 1);
        assert_eq!(paths(answer), ["A.java"]);
    }
    let view = service.registry().view(&uri(MAIN)).unwrap();
    assert!(!view.rescan && view.dirty.is_empty());
}

#[test]
fn should_hold_each_change_when_a_view_is_asked_without_a_file_right_after_it() {
    // given: watched, watched with its hints lost to a full queue, and never watched
    for (capacity, kind) in [
        (1024, FsKind::Local),
        (1, FsKind::Local),
        (1024, FsKind::Network),
    ] {
        let world = World::with_capacity(
            &[("A.java", b"class A {}"), ("p/B.java", b"class B {}")],
            capacity,
        );
        world.tree.set_filesystem(kind);
        let mut service = world.service();
        let before = ask_view(&mut service);
        let key = |answer: &Answer, path: &str| summary_of(answer, path);

        // when: an edit, a new file in a new directory, a removal, each asked right after
        world.tree.write("m/A.java", b"class A { int x; }").unwrap();
        let edited = ask_view(&mut service);
        world.tree.write("m/q/r/C.java", b"class C {}").unwrap();
        let created = ask_view(&mut service);
        world.tree.remove("m/p").unwrap();
        let removed = ask_view(&mut service);

        // then: every answer holds the change; only a watched view's may be complete
        let case = format!("capacity {capacity}, {kind:?}");
        assert_ne!(key(&edited, "A.java"), key(&before, "A.java"), "{case}");
        assert_eq!(
            paths(&created),
            ["A.java", "p/B.java", "q/r/C.java"],
            "{case}"
        );
        assert_eq!(paths(&removed), ["A.java", "q/r/C.java"], "{case}");
        for answer in [&before, &edited, &created, &removed] {
            let complete = answer.completeness.is_complete();
            assert!(
                !complete || kind == FsKind::Local,
                "{case}: complete with no watch"
            );
            assert!(
                complete || kind != FsKind::Local || capacity == 1,
                "{case}: {:?}",
                reasons(answer)
            );
        }
    }
}

#[test]
fn should_hold_a_change_made_while_the_watch_was_lost_when_a_view_is_asked_without_a_file() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    let mut service = world.service();
    let before = ask_view(&mut service);
    world.tree.lose_watches(WatchErrorKind::Other);
    world.tree.deafen("m", true);
    world.tree.write("m/N.java", b"class N {}").unwrap();
    world.tree.deafen("m", false);

    // when
    let after = ask_view(&mut service);

    // then: the watch is up again and its rescan listed the file no event told of
    assert_eq!(paths(&before), ["A.java"]);
    assert_eq!(paths(&after), ["A.java", "N.java"]);
    let view = service.registry().view(&uri(MAIN)).unwrap();
    assert!(view.watched && view.certain);
}

#[test]
fn should_say_incomplete_when_a_view_is_asked_without_a_file_and_its_cookie_is_lost() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    let mut service = world.service();
    ask_view(&mut service);
    world.tree.lose_cookies(true);
    world.tree.deafen("m/A.java", true);
    world.tree.write("m/A.java", b"class A { int x; }").unwrap();

    // when: the edit's event has not come, and the cookie after it does not either
    let answer = ask_view(&mut service);

    // then
    assert!(!answer.completeness.is_complete());
}

#[test]
fn should_read_the_rest_in_slices_when_a_settling_view_is_asked_without_a_file() {
    // given: a view opened in two steps, its first slice read
    let world = World::new(&[
        ("a/A.java", b"class A {}"),
        ("b/B.java", b"class B {}"),
        ("c/C.java", b"class C {}"),
    ]);
    let mut service = world.deferring(1);
    let opened = ask_view(&mut service);
    block_on(service.settle(1)).unwrap();
    let read = indexed(&world);

    // when
    let during = ask_view(&mut service);

    // then: partly indexed, and none of the settle's files read for it
    assert!(!opened.completeness.is_complete());
    assert!(!during.completeness.is_complete());
    assert_eq!(indexed(&world), read);
    while block_on(service.settle(1)).unwrap() {}
    let settled = ask_view(&mut service);
    assert!(
        settled.completeness.is_complete(),
        "{:?}",
        reasons(&settled)
    );
}

#[test]
fn should_rescan_when_a_view_with_a_gap_is_asked_without_a_file() {
    // given: a directory that could not be read at the open
    let world = World::new(&[("A.java", b"class A {}")]);
    world.tree.mount("m/data").unwrap();
    let mut service = world.service();
    let first = ask_view(&mut service);

    // when
    let again = ask_view(&mut service);

    // then
    assert!(again.generation.generation > first.generation.generation);
    assert!(!again.completeness.is_complete());
}

#[test]
fn should_answer_from_a_tracked_file_the_watch_cannot_hear_when_it_is_edited() {
    // given: a tracked file in a build's output, where the fs watch holds no watch
    let world = World::new(&[
        ("build.gradle", b"plugins {}"),
        ("A.java", b"class A {}"),
        ("build/Gen.java", b"class Gen {}"),
    ]);
    let mut service = world.service();
    let before = ask_view(&mut service);
    let unchanged = ask_view(&mut service);
    world
        .tree
        .write("m/build/Gen.java", b"class Gen { int x; }")
        .unwrap();

    // when: by a request that names no file, then, edited again, by one that names another
    let on_view = ask_view(&mut service);
    world
        .tree
        .write("m/build/Gen.java", b"class Gen {}")
        .unwrap();
    let on_file = ask(&mut service, "/w/m/A.java");

    // then
    let gen_of = |answer: &Answer| summary_of(answer, "build/Gen.java");
    assert_eq!(
        unchanged.generation.generation,
        before.generation.generation
    );
    assert!(before.completeness.is_complete(), "{:?}", reasons(&before));
    assert_ne!(gen_of(&on_view), gen_of(&before));
    assert_eq!(gen_of(&on_file), gen_of(&before));
    for answer in [&on_view, &on_file] {
        assert!(answer.completeness.is_complete(), "{:?}", reasons(answer));
    }
}

#[test]
fn should_watch_a_nested_root_s_files_when_its_git_entry_is_removed() {
    // given: a nested repository, where the parent's watch hears nothing
    let world = World::new(&[("A.java", b"class A {}")]);
    world.tree.mkdir("m/sub/.git").unwrap();
    world.tree.write("m/sub/X.java", b"class X {}").unwrap();
    let mut service = world.service();
    let before = ask_view(&mut service);
    let watches = world.tree.watches();

    // when: it is a plain directory of the parent from now on
    world.tree.remove("m/sub/.git").unwrap();
    let first = ask_view(&mut service);
    let second = ask_view(&mut service);

    // then: its files are the parent's, incomplete until they are watched
    assert_eq!(paths(&before), ["A.java"]);
    assert_eq!(paths(&first), ["A.java", "sub/X.java"]);
    assert!(!first.completeness.is_complete());
    assert_eq!(world.tree.watches(), watches + 1, "watched again");
    assert_eq!(paths(&second), ["A.java", "sub/X.java"]);
    assert!(second.completeness.is_complete(), "{:?}", reasons(&second));
}

#[test]
fn should_leave_a_directory_s_files_out_when_it_becomes_a_repository() {
    // given
    let world = World::new(&[("A.java", b"class A {}"), ("sub/X.java", b"class X {}")]);
    let mut service = world.service();
    let before = ask_view(&mut service);

    // when: `git init` in it, which changes nothing else
    world.tree.mkdir("m/sub/.git").unwrap();
    let after = ask_view(&mut service);

    // then
    assert_eq!(paths(&before), ["A.java", "sub/X.java"]);
    assert_eq!(paths(&after), ["A.java"]);
}

#[test]
fn should_list_again_when_the_exclude_file_changes() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    let mut service = world.service();
    let before = ask_view(&mut service);

    // when
    world
        .probe
        .write(&uri("/w/m/.git/info/exclude"), b"gen/")
        .unwrap();
    let after = ask_view(&mut service);

    // then
    assert!(after.generation.generation > before.generation.generation);
    assert!(after.completeness.is_complete(), "{:?}", reasons(&after));
}

/// Asks `/w/m` twice with no file: the first answer, and whether the second is complete.
fn twice(service: &mut given::Service) -> (Answer, Answer) {
    (ask_view(service), ask_view(service))
}

/// Fails when `answer` is complete and its files are not `want`.
fn never_wrong(answer: &Answer, want: &[&str]) {
    assert!(
        !answer.completeness.is_complete() || paths(answer) == want,
        "complete with {:?}, the disk has {want:?}",
        paths(answer)
    );
}

#[test]
fn should_hear_later_changes_when_an_ignored_directory_joins_the_view() {
    // given: a module's build output and a nested repository, both ignored, so no listing named them
    for (dir, before) in [
        ("mod/build", ["m/mod/.gitignore", "m/mod/pom.xml"]),
        ("work/one", ["m/work/.gitignore", "m/work/one/.git"]),
    ] {
        let world = World::new(&[("A.java", b"class A {}")]);
        world.tree.write(before[0], b"build/\none/").unwrap();
        world.tree.write(before[1], b"x").unwrap();
        world
            .tree
            .write(&format!("m/{dir}/gen/Old.java"), b"class Old {}")
            .unwrap();
        let mut service = world.service();
        let first = ask_view(&mut service);

        // when: a branch switch takes away what hid it, then a file is made and edited there
        world.tree.remove(before[1]).unwrap();
        world.tree.remove(before[0]).unwrap();
        let (joined, settled) = twice(&mut service);
        world
            .tree
            .write(&format!("m/{dir}/gen/New.java"), b"class New {}")
            .unwrap();
        let (made, _) = twice(&mut service);

        // then
        let old = format!("{dir}/gen/Old.java");
        let new = format!("{dir}/gen/New.java");
        assert_eq!(paths(&first), ["A.java"], "{dir}");
        never_wrong(&joined, &["A.java", &old]);
        assert_eq!(paths(&settled), ["A.java", old.as_str()], "{dir}");
        assert!(
            settled.completeness.is_complete(),
            "{:?}",
            reasons(&settled)
        );
        assert_eq!(
            paths(&made),
            ["A.java", new.as_str(), old.as_str()],
            "{dir}"
        );
    }
}

#[test]
fn should_hear_the_real_file_or_directory_when_a_link_is_replaced_by_it() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    world.tree.link("m/L.java", false).unwrap();
    world.tree.link("m/linked", true).unwrap();
    let mut service = world.service();
    let before = ask_view(&mut service);

    // when
    world.tree.remove("m/L.java").unwrap();
    world.tree.write("m/L.java", b"class L {}").unwrap();
    let file = ask_view(&mut service);
    world.tree.remove("m/linked").unwrap();
    world.tree.write("m/linked/D.java", b"class D {}").unwrap();
    let dir = ask_view(&mut service);
    world.tree.write("m/linked/E.java", b"class E {}").unwrap();
    let later = ask_view(&mut service);

    // then
    assert_eq!(paths(&before), ["A.java"]);
    assert_eq!(paths(&file), ["A.java", "L.java"]);
    assert_eq!(paths(&dir), ["A.java", "L.java", "linked/D.java"]);
    assert_eq!(
        paths(&later),
        ["A.java", "L.java", "linked/D.java", "linked/E.java"]
    );
}

#[test]
fn should_read_the_files_below_when_a_directory_takes_a_file_s_name() {
    // given: a file of the view, read or still deferred, tracked or not
    for (budget, tracked) in [(256, false), (1, false), (256, true)] {
        let files: [(&str, &[u8]); 2] = [("A.java", b"class A {}"), ("p/B.java", b"class B {}")];
        let world = World::new(files.get(..if tracked { 2 } else { 1 }).unwrap());
        world.tree.write("m/p/B.java", b"class B {}").unwrap();
        let mut service = world.deferring(budget);
        let before = ask(&mut service, "/w/m/A.java");
        service.finish(before.id).unwrap();

        // when
        world.tree.remove("m/p/B.java").unwrap();
        // Moved in whole, so the one hint is of the directory: what is written below a new one before
        // it is watched has none either.
        world.tree.write("new/C.java", b"class C {}").unwrap();
        world.tree.rename("new", "m/p/B.java").unwrap();
        while block_on(service.settle(1)).unwrap() {}
        let first = ask(&mut service, "/w/m/A.java");
        service.finish(first.id).unwrap();
        let after = ask(&mut service, "/w/m/A.java");
        service.finish(after.id).unwrap();

        // then: right after, never complete without the file below; then whole
        never_wrong(&first, &["A.java", "p/B.java/C.java"]);
        assert_eq!(paths(&after), ["A.java", "p/B.java/C.java"], "{budget}");
        assert!(after.completeness.is_complete(), "{:?}", reasons(&after));
        // and no request after it finds more to do
        let still = ask(&mut service, "/w/m/A.java");
        assert_eq!(still.generation.generation, after.generation.generation);
    }
}

#[test]
fn should_leave_a_tracked_file_out_and_stay_complete_when_a_link_takes_its_place() {
    // given: tracked files the listing leaves out, where the watch hears and where it does not
    for dir in ["gen", "build"] {
        let (deep, flat) = (format!("{dir}/d/F.java"), format!("{dir}/G.java"));
        let world = World::new(&[
            ("A.java", b"class A {}"),
            ("pom.xml", b"<project/>"),
            (&deep, b"class F {}"),
            (&flat, b"class G {}"),
        ]);
        world.tree.write("m/.gitignore", b"gen/").unwrap();
        world.tree.write("m/out.txt", b"class O {}").unwrap();
        let link_dir = || {
            world.tree.remove(&format!("m/{dir}/d")).unwrap();
            world.tree.link(&format!("m/{dir}/d"), true).unwrap();
        };
        let link_file = || {
            world.tree.remove(&format!("m/{flat}")).unwrap();
            let at = format!("m/{flat}");
            world.tree.link_to(&at, "m/out.txt").unwrap();
        };
        let mut open = world.service();
        let before = ask_view(&mut open);
        // Right after a change an answer may be incomplete, never complete and wrong; then it settles.
        let mut settled = |want: &[&str]| {
            let first = ask_view(&mut open);
            never_wrong(&first, want);
            let next = ask_view(&mut open);
            assert_eq!(paths(&next), want, "{dir}");
            assert!(next.completeness.is_complete(), "{:?}", reasons(&next));
        };

        // when
        link_dir();
        settled(&["A.java", &flat]);
        link_file();
        settled(&["A.java"]);
        let mut fresh = world.service();
        let opened = ask_view(&mut fresh);
        let asked = ask(&mut fresh, &format!("/w/m/{flat}"));
        let again = ask_view(&mut fresh);
        world.tree.remove(&format!("m/{dir}/d")).unwrap();
        world
            .tree
            .write(&format!("m/{deep}"), b"class F {}")
            .unwrap();
        settled(&["A.java", &deep]);
        world.tree.remove(&format!("m/{flat}")).unwrap();
        world
            .tree
            .write(&format!("m/{flat}"), b"class G {}")
            .unwrap();

        // then
        settled(&["A.java", &flat, &deep]);
        assert_eq!(paths(&before), ["A.java", &flat, &deep]);
        for answer in [&opened, &again] {
            assert_eq!(paths(answer), ["A.java"]);
            assert!(answer.completeness.is_complete(), "{:?}", reasons(answer));
        }
        assert_eq!(paths(&asked), ["A.java"]);
    }
}

#[test]
fn should_read_nothing_through_a_link_when_it_takes_a_listed_file_s_place() {
    // given
    let world = World::new(&[("A.java", b"class A {}"), ("S.java", b"class S {}")]);
    world.tree.write("m/out.txt", b"class O {}").unwrap();
    let mut service = world.service();
    ask_view(&mut service);

    // when
    world.tree.remove("m/S.java").unwrap();
    world.tree.link_to("m/S.java", "m/out.txt").unwrap();
    let linked = ask_view(&mut service);
    world.tree.remove("m/S.java").unwrap();
    world.tree.write("m/S.java", b"class S {}").unwrap();
    let real = ask_view(&mut service);

    // then
    assert_eq!(paths(&linked), ["A.java"]);
    assert!(linked.completeness.is_complete(), "{:?}", reasons(&linked));
    assert_eq!(paths(&real), ["A.java", "S.java"]);
    assert!(real.completeness.is_complete(), "{:?}", reasons(&real));
}

#[test]
fn should_answer_from_a_tracked_file_of_the_same_size_and_mtime_when_it_is_edited() {
    // given: the last of two tracked files in a build's output, where no watch is
    let world = World::new(&[
        ("pom.xml", b"<project/>"),
        ("build/A.java", b"class A {}"),
        ("build/B.java", b"class B {}"),
    ]);
    let mut service = world.service();
    let before = ask_view(&mut service);
    let entry = before.generation.index.get(&rel("build/B.java")).unwrap();
    let mtime = entry.seen.stat.unwrap().mtime;

    // when
    world.tree.write("m/build/B.java", b"class C {}").unwrap();
    world.tree.set_mtime("m/build/B.java", mtime.secs).unwrap();
    let after = ask_view(&mut service);

    // then
    assert_ne!(
        summary_of(&after, "build/B.java"),
        summary_of(&before, "build/B.java")
    );
    assert!(after.completeness.is_complete(), "{:?}", reasons(&after));
}

#[test]
fn should_answer_from_a_tracked_file_the_watch_cannot_hear_when_it_goes_and_comes_back() {
    // given
    let world = World::new(&[("pom.xml", b"<project/>"), ("build/A.java", b"class A {}")]);
    world.tree.remove("m/build/A.java").unwrap();
    let mut service = world.service();
    let gone = ask_view(&mut service);

    // when
    world.tree.write("m/build/A.java", b"class A {}").unwrap();
    let made = ask_view(&mut service);
    world.tree.remove("m/build/A.java").unwrap();
    let removed = ask_view(&mut service);

    // then
    assert_eq!(paths(&gone), Vec::<String>::new());
    assert!(gone.completeness.is_complete(), "{:?}", reasons(&gone));
    never_wrong(&made, &["build/A.java"]);
    assert_eq!(paths(&ask_view(&mut service)), paths(&removed));
    never_wrong(&removed, &[]);
    assert_eq!(paths(&removed), Vec::<String>::new());
}

#[test]
fn should_never_answer_complete_from_half_a_change_when_one_file_is_heard_and_one_is_not() {
    // given
    let world = World::new(&[
        ("pom.xml", b"<project/>"),
        ("A.java", b"class A {}"),
        ("build/B.java", b"class B {}"),
    ]);
    let mut service = world.service();
    let before = ask_view(&mut service);

    // when: both change before one request, whose one build of what it heard comes first
    world.tree.write("m/A.java", b"class A { int x; }").unwrap();
    world
        .tree
        .write("m/build/B.java", b"class B { int x; }")
        .unwrap();
    let (first, second) = twice(&mut service);

    // then
    for (answer, whole) in [(&first, false), (&second, true)] {
        let fresh = ["A.java", "build/B.java"]
            .iter()
            .all(|path| summary_of(answer, path) != summary_of(&before, path));
        assert!(fresh || !answer.completeness.is_complete());
        assert!(fresh || !whole);
    }
    assert!(second.completeness.is_complete(), "{:?}", reasons(&second));
}

#[test]
fn should_notice_the_last_of_several_nested_roots_when_its_git_entry_is_removed() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    for root in ["n1", "n2", "n3"] {
        world.tree.mkdir(&format!("m/{root}/.git")).unwrap();
        world
            .tree
            .write(&format!("m/{root}/X.java"), b"class X {}")
            .unwrap();
    }
    let mut service = world.service();
    ask_view(&mut service);

    // when
    world.tree.remove("m/n3/.git").unwrap();
    let after = ask_view(&mut service);

    // then
    assert_eq!(paths(&after), ["A.java", "n3/X.java"]);
}

#[test]
fn should_stay_complete_when_a_nested_root_s_git_entry_is_a_dangling_link() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    world.tree.write("m/sub/X.java", b"class X {}").unwrap();
    world.tree.link_to("m/sub/.git", "nowhere").unwrap();
    let mut service = world.service();

    // when
    let (first, second) = twice(&mut service);

    // then
    assert_eq!(paths(&first), ["A.java"]);
    assert_eq!(first.generation.generation, second.generation.generation);
    assert!(second.completeness.is_complete(), "{:?}", reasons(&second));
}

#[test]
fn should_list_again_when_an_ignore_file_changes_under_another_name() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    world.tree.write("m/d/Skip.java", b"class Skip {}").unwrap();
    world.tree.write("m/d/.gitignore", b"Skip.java").unwrap();
    world.tree.set_links("m/d/.gitignore", 2).unwrap();
    let mut service = world.service();
    let (before, again) = twice(&mut service);

    // when
    let changed = b"Other.java";
    world.tree.write_unheard("m/d/.gitignore", changed).unwrap();
    let after = ask_view(&mut service);

    // then
    assert_eq!(paths(&before), ["A.java"]);
    assert_eq!(before.generation.generation, again.generation.generation);
    assert_eq!(paths(&after), ["A.java", "d/Skip.java"]);
    assert!(after.completeness.is_complete(), "{:?}", reasons(&after));
}

#[test]
fn should_hold_what_only_a_linked_ignore_file_hides_when_git_does_not_follow_it() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    world.tree.write("rules.txt", b"Skip.java").unwrap();
    world.tree.write("m/d/Skip.java", b"class Skip {}").unwrap();
    world.tree.link_to("m/d/.gitignore", "rules.txt").unwrap();
    let mut service = world.service();

    // when: the view opens over the link, a real file takes its place, and the link comes back
    let (linked, again) = twice(&mut service);
    world.tree.remove("m/d/.gitignore").unwrap();
    world.tree.write("m/d/.gitignore", b"Skip.java").unwrap();
    let real = ask_view(&mut service);
    world.tree.remove("m/d/.gitignore").unwrap();
    world.tree.link_to("m/d/.gitignore", "rules.txt").unwrap();
    let back = ask_view(&mut service);

    // then
    assert_eq!(linked.generation.generation, again.generation.generation);
    for (answer, want) in [
        (&linked, &["A.java", "d/Skip.java"][..]),
        (&real, &["A.java"]),
        (&back, &["A.java", "d/Skip.java"]),
    ] {
        assert_eq!(paths(answer), want);
        assert!(answer.completeness.is_complete(), "{:?}", reasons(answer));
    }
}

#[test]
fn should_never_claim_complete_when_git_follows_a_linked_ignore_file() {
    // given: an older Git, which reads rules this listing does not, one that re-includes among them
    let world = World::new(&[("A.java", b"class A {}")]);
    world.tree.write("rules.txt", b"!Kept.java").unwrap();
    world.tree.link_to("m/d/.gitignore", "rules.txt").unwrap();
    world.probe.follow_linked_ignores(true);
    let mut service = world.service();

    // when
    let (first, second) = twice(&mut service);
    world.tree.remove("m/d/.gitignore").unwrap();
    let without = ask_view(&mut service);

    // then
    assert!(!first.completeness.is_complete() && !second.completeness.is_complete());
    assert!(
        without.completeness.is_complete(),
        "{:?}",
        reasons(&without)
    );
}

#[test]
fn should_compare_names_as_git_does_when_its_setting_changes_under_an_open_view() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    world.tree.write("m/.gitignore", b"skip.java").unwrap();
    world.tree.write("m/Skip.java", b"class Skip {}").unwrap();
    let mut service = world.service();
    let set = |key: &str, value: &str| world.probe.set_config(&uri(MAIN), key, value).unwrap();

    // when: the configuration changes in what does not matter, then the setting does, both ways
    let (before, again) = twice(&mut service);
    let asked_at_first = world.probe.name_rules_asked();
    set("branch.main.remote", "origin");
    let (other, _) = twice(&mut service);
    let asked_then = world.probe.name_rules_asked();
    set("core.ignoreCase", "true");
    let ignored = ask_view(&mut service);
    set("core.ignoreCase", "false");
    let exact = ask_view(&mut service);

    // then: asked for once and once for each change, and only the setting makes a new generation
    assert_eq!((asked_at_first, asked_then), (1, 2));
    assert_eq!(world.probe.name_rules_asked(), 4);
    assert_eq!(before.generation.generation, again.generation.generation);
    assert_eq!(before.generation.generation, other.generation.generation);
    for (answer, want) in [
        (&before, &["A.java", "Skip.java"][..]),
        (&other, &["A.java", "Skip.java"]),
        (&ignored, &["A.java"]),
        (&exact, &["A.java", "Skip.java"]),
    ] {
        assert_eq!(paths(answer), want);
        assert!(answer.completeness.is_complete(), "{:?}", reasons(answer));
    }
}

#[test]
fn should_never_claim_complete_when_git_does_not_say_how_it_compares_names() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    world.probe.refuse_name_rules(true);
    let mut service = world.service();

    // when
    let (first, second) = twice(&mut service);
    world.probe.refuse_name_rules(false);
    let said = ask_view(&mut service);

    // then
    assert!(!first.completeness.is_complete() && !second.completeness.is_complete());
    assert!(said.completeness.is_complete(), "{:?}", reasons(&said));
}

#[test]
fn should_compare_names_as_git_does_when_a_checkout_changes_what_the_configuration_includes() {
    // given
    let world = World::new(&[("A.java", b"class A {}")]);
    world.tree.write("m/.gitignore", b"skip.java").unwrap();
    world.tree.write("m/Skip.java", b"class Skip {}").unwrap();
    let main = uri(MAIN);
    world.probe.branch(&main, "other").unwrap();
    world.probe.ignore_case_on(&main, "other").unwrap();
    let mut service = world.service();

    // when: no configuration file moves from here on
    let before = ask_view(&mut service);
    world.probe.checkout(&main, "other").unwrap();
    let there = ask_view(&mut service);
    world.probe.checkout(&main, "main").unwrap();
    let back = ask_view(&mut service);

    // then
    for (answer, want) in [
        (&before, &["A.java", "Skip.java"][..]),
        (&there, &["A.java"]),
        (&back, &["A.java", "Skip.java"]),
    ] {
        assert_eq!(paths(answer), want);
        assert!(answer.completeness.is_complete(), "{:?}", reasons(answer));
    }
}

#[test]
fn should_compare_names_as_git_does_when_the_configuration_changes_within_a_clock_tick() {
    // given: Git is asked at the instant the configuration was written, so its stat proves nothing
    let world = World::new(&[("A.java", b"class A {}")]);
    world.tree.write("m/.gitignore", b"skip.java").unwrap();
    world.tree.write("m/Skip.java", b"class Skip {}").unwrap();
    let main = uri(MAIN);
    world.probe.set_config(&main, "core.bare", "false").unwrap();
    let worktree = block_on(world.probe.resolve(&main)).unwrap().unwrap();
    let files = block_on(world.probe.snapshot(&worktree)).unwrap().files;
    let config = files.iter().find(|f| f.file == GitFile::Config);
    let clock = FakeWallClock::at(config.unwrap().stat.unwrap().mtime.secs);
    let mut service = world.service_clocked(world.tree.clone(), clock);

    // when
    let before = ask_view(&mut service);
    world.probe.ignore_case_unseen(&main).unwrap();
    let after = ask_view(&mut service);

    // then
    assert_eq!(paths(&before), ["A.java", "Skip.java"]);
    assert_eq!(paths(&after), ["A.java"]);
}

#[test]
fn should_ask_once_in_each_request_when_git_does_not_say_how_it_compares_names() {
    // given: each request looks at Git more than once, and a `git config` may hang to its deadline
    let world = World::new(&[("A.java", b"class A {}")]);
    world.probe.refuse_name_rules(true);
    let mut service = world.service();

    // when
    let asked = [(); 3].map(|()| {
        ask_view(&mut service);
        world.probe.name_rules_asked()
    });

    // then
    assert_eq!(asked, [1, 2, 3]);
}

#[test]
fn should_hold_both_files_when_two_that_differ_in_case_alone_are_tracked() {
    // given: `gen/`'s are ignored and `Gen/`'s are listed: two files, and two names of one
    let world = World::new(&[
        ("gen/Twin.java", b"class Twin {}"),
        ("Gen/Twin.java", b"class Twin { }"),
        ("gen/Pair.java", b"class Pair {}"),
        ("Gen/Pair.java", b"class Pair {}"),
    ]);
    let rules = b"Twin.java\nPair.java";
    world.tree.write("m/gen/.gitignore", rules).unwrap();
    world
        .tree
        .hard_link("m/Gen/Pair.java", "m/gen/Pair.java")
        .unwrap();
    let on = world
        .probe
        .set_config(&uri(MAIN), "core.ignoreCase", "true");
    on.unwrap();
    let mut service = world.service();

    // when
    let answer = ask_view(&mut service);

    // then
    assert_eq!(
        paths(&answer),
        [
            "Gen/Pair.java",
            "Gen/Twin.java",
            "gen/Pair.java",
            "gen/Twin.java"
        ]
    );
    assert!(answer.completeness.is_complete(), "{:?}", reasons(&answer));
}

#[test]
fn should_hold_a_file_once_when_the_index_spells_it_in_another_case() {
    // given: renamed in its case alone, which Git does not see where the filesystem ignores case
    let world = World::new(&[("A.java", b"class A {}"), ("Foo.java", b"class Foo {}")]);
    world.tree.remove("m/Foo.java").unwrap();
    world.tree.write("m/foo.java", b"class Foo {}").unwrap();
    let mut service = world.service_over(MacsDisk(world.tree.clone()));

    // when
    let exact = ask_view(&mut service);
    let on = world
        .probe
        .set_config(&uri(MAIN), "core.ignoreCase", "true");
    on.unwrap();
    let ignored = ask_view(&mut service);
    world.tree.write("m/foo.java", b"BAD").unwrap();
    let written = ask_view(&mut service);

    // then
    assert_eq!(paths(&exact), ["A.java", "Foo.java", "foo.java"]);
    assert_eq!(paths(&ignored), ["A.java", "foo.java"]);
    assert!(
        ignored.completeness.is_complete(),
        "{:?}",
        reasons(&ignored)
    );
    assert_ne!(
        summary_of(&written, "foo.java"),
        summary_of(&ignored, "foo.java")
    );
}

#[test]
fn should_hold_a_file_once_when_the_index_has_its_name_composed() {
    // given: made with the accent by itself, and staged by a Mac's Git
    let world = World::new(&[("A.java", b"class A {}"), ("\u{c9}.java", b"class E {}")]);
    let on_disk = "E\u{301}.java";
    let write = |text: &[u8]| world.tree.write(&format!("m/{on_disk}"), text).unwrap();
    world.tree.remove("m/\u{c9}.java").unwrap();
    write(b"class E {}");
    let mut service = world.service_over(MacsDisk(world.tree.clone()));

    // when
    let as_is = ask_view(&mut service);
    let on = world
        .probe
        .set_config(&uri(MAIN), "core.precomposeUnicode", "true");
    on.unwrap();
    let composed = ask_view(&mut service);
    write(b"BAD");
    let written = ask_view(&mut service);

    // then: under the disk's spelling
    assert_eq!(paths(&as_is), ["A.java", on_disk, "\u{c9}.java"]);
    assert_eq!(paths(&composed), ["A.java", on_disk]);
    assert!(
        composed.completeness.is_complete(),
        "{:?}",
        reasons(&composed)
    );
    assert_ne!(
        summary_of(&written, on_disk),
        summary_of(&composed, on_disk)
    );
}

#[test]
fn should_hold_what_git_shows_when_it_composes_a_name_before_the_rules() {
    // given: a rule with the accent by itself, as the disk has it, and one with the letter
    let world = World::new(&[("A.java", b"class A {}")]);
    let rules = "E\u{301}.java\nO\u{301}.java\n\u{d3}.java";
    world.tree.write("m/.gitignore", rules.as_bytes()).unwrap();
    for name in ["E\u{301}.java", "O\u{301}.java"] {
        world
            .tree
            .write(&format!("m/{name}"), b"class X {}")
            .unwrap();
    }
    let mut service = world.service();
    let set = |value: &str| {
        let set = world
            .probe
            .set_config(&uri(MAIN), "core.precomposeUnicode", value);
        set.unwrap();
    };

    // when
    let as_is = ask_view(&mut service);
    set("true");
    let composed = ask_view(&mut service);
    // The ohm sign: what Git's rules see in its place is not known.
    world.tree.write("m/\u{2126}.java", b"class Y {}").unwrap();
    let unsure = ask_view(&mut service);
    set("false");
    let as_is_again = ask_view(&mut service);

    // then
    for (answer, want, complete) in [
        (&as_is, &["A.java"][..], true),
        (&composed, &["A.java", "E\u{301}.java"], true),
        (
            &unsure,
            &["A.java", "E\u{301}.java", "\u{2126}.java"],
            false,
        ),
        (&as_is_again, &["A.java", "\u{2126}.java"], true),
    ] {
        assert_eq!(paths(answer), want);
        let reasons = reasons(answer);
        assert_eq!(answer.completeness.is_complete(), complete, "{reasons:?}");
    }
}

#[test]
fn should_list_no_more_when_a_name_stays_unsure_and_again_when_a_file_joins() {
    // given: a file named by the ohm sign, of which it is not known what Git's rules see
    let world = World::new(&[("A.java", b"class A {}")]);
    let set = world
        .probe
        .set_config(&uri(MAIN), "core.precomposeUnicode", "true");
    set.unwrap();
    world.tree.write("m/\u{2126}.java", b"class Y {}").unwrap();
    let mut service = world.service();
    ask_view(&mut service);
    let opened = world.tree.listings();

    // when
    let twice = [ask_view(&mut service), ask_view(&mut service)];
    let after_two = world.tree.listings();
    world.tree.write("m/B.java", b"class B {}").unwrap();
    let joined = ask_view(&mut service);
    let after_joining = world.tree.listings();
    // The angstrom sign, as unsure: the view then has one such gap more than when it opened.
    world.tree.write("m/\u{212b}.java", b"class Z {}").unwrap();
    ask_view(&mut service);
    let with_another = world.tree.listings();
    ask_view(&mut service);

    // then: never complete, and listed again for the new files alone
    assert_eq!(after_two, opened);
    for answer in &twice {
        assert!(!answer.completeness.is_complete());
    }
    assert!(after_joining > after_two && with_another > after_joining);
    assert_eq!(world.tree.listings(), with_another);
    assert_eq!(paths(&joined), ["A.java", "B.java", "\u{2126}.java"]);
    assert!(!joined.completeness.is_complete());
}

#[test]
fn should_answer_from_a_file_with_two_names_when_it_is_written_through_the_other() {
    // given: one linked when the view opened, one made since
    let world = World::new(&[("A.java", b"class A {}"), ("B.java", b"class B {}")]);
    world.tree.set_links("m/A.java", 2).unwrap();
    let mut service = world.service();
    let opened = ask_view(&mut service);
    world.tree.set_links("m/B.java", 2).unwrap();
    world.tree.write("m/B.java", b"class B { }").unwrap();
    let before = ask_view(&mut service);

    // when
    world
        .tree
        .write_unheard("m/A.java", b"class A { int x; }")
        .unwrap();
    let first = ask_view(&mut service);
    world
        .tree
        .write_unheard("m/B.java", b"class B { int x; }")
        .unwrap();
    let second = ask_view(&mut service);

    // then
    assert_ne!(summary_of(&first, "A.java"), summary_of(&opened, "A.java"));
    assert_ne!(summary_of(&second, "B.java"), summary_of(&before, "B.java"));
    for answer in [&first, &second] {
        assert!(answer.completeness.is_complete(), "{:?}", reasons(answer));
    }
}

#[test]
fn should_leave_a_tracked_file_out_when_its_ignored_directory_becomes_a_repository() {
    // given: tracked files the listing leaves out, one where the watch hears and one where not
    let world = World::new(&[
        ("A.java", b"class A {}"),
        ("pom.xml", b"<project/>"),
        ("gen/one/B.java", b"class B {}"),
        ("build/two/C.java", b"class C {}"),
    ]);
    world.tree.write("m/.gitignore", b"gen/").unwrap();
    let mut service = world.service();
    let before = ask_view(&mut service);

    // when
    world.tree.mkdir("m/gen/one/.git").unwrap();
    let heard = ask_view(&mut service);
    world.tree.mkdir("m/build/two/.git").unwrap();
    let unheard = ask_view(&mut service);
    world.tree.remove("m/build/two/.git").unwrap();
    let back = ask_view(&mut service);

    // then
    assert_eq!(
        paths(&before),
        ["A.java", "build/two/C.java", "gen/one/B.java"]
    );
    assert_eq!(paths(&heard), ["A.java", "build/two/C.java"]);
    assert_eq!(paths(&unheard), ["A.java"]);
    assert_eq!(paths(&back), ["A.java", "build/two/C.java"]);
}

#[test]
fn should_never_claim_complete_when_more_than_the_cap_goes_unheard() {
    // given: one file more with two names than a pin stats
    let world = World::new(&[("A.java", b"class A {}")]);
    for n in 0..=UNHEARD_CAP {
        let path = format!("m/d/F{n}.java");
        world.tree.write(&path, b"class F {}").unwrap();
        world.tree.set_links(&path, 2).unwrap();
    }
    let mut service = world.deferring(usize::MAX);
    let before = ask_view(&mut service);

    // when
    world
        .tree
        .write_unheard("m/d/F7.java", b"class F { int x; }")
        .unwrap();
    let on_file = ask(&mut service, "/w/m/A.java");
    service.finish(on_file.id).unwrap();
    let on_view = ask_view(&mut service);

    // then: the reason says what there is too much of, and the disk is still read
    let over = IncompleteReason::UnheardPathsOverLimit {
        paths: 4097,
        largest: UnheardKind::SeveralNames,
        of_largest: 4097,
        limit: 4096,
    };
    for answer in [&before, &on_file, &on_view] {
        assert!(reasons(answer).contains(&over), "{:?}", reasons(answer));
        assert!(!reasons(answer).contains(&IncompleteReason::NotWatched));
    }
    assert_ne!(
        summary_of(&on_view, "d/F7.java"),
        summary_of(&before, "d/F7.java")
    );
}

#[test]
fn should_recover_when_the_paths_past_the_cap_are_gone_and_only_files_are_asked() {
    // given: more files with a second name than a pin stats
    let world = World::new(&[("A.java", b"class A {}")]);
    let linked: Vec<String> = (0..UNHEARD_CAP + 100)
        .map(|n| format!("m/d/F{n}.java"))
        .collect();
    for path in &linked {
        world.tree.write(path, b"class F {}").unwrap();
        world.tree.set_links(path, 2).unwrap();
    }
    let mut service = world.deferring(usize::MAX);
    let over = ask(&mut service, "/w/m/A.java");
    service.finish(over.id).unwrap();
    let again = ask(&mut service, "/w/m/A.java");
    service.finish(again.id).unwrap();

    // when: the copy that held the other names is deleted, with no event here
    for path in &linked {
        world.tree.set_links(path, 1).unwrap();
    }
    let lists = world.tree.listings();
    let answers: Vec<Answer> = (0..2)
        .map(|_| {
            let answer = ask(&mut service, "/w/m/A.java");
            service.finish(answer.id).unwrap();
            answer
        })
        .collect();

    // then: complete within two asks, and nothing listed the worktree again
    assert!(!over.completeness.is_complete() && !again.completeness.is_complete());
    assert_eq!(over.generation.generation, again.generation.generation);
    let last = answers.last().unwrap();
    assert!(last.completeness.is_complete(), "{:?}", reasons(last));
    assert_eq!(world.tree.listings(), lists);
}

#[test]
fn should_read_a_change_within_a_turn_when_it_is_the_last_of_the_paths_past_the_cap() {
    // given: more files with a second name than a pin stats; `F999` is the last in their order
    let world = World::new(&[("A.java", b"class A {}")]);
    for n in 0..UNHEARD_CAP + 100 {
        let path = format!("m/d/F{n}.java");
        world.tree.write(&path, b"class F {}").unwrap();
        world.tree.set_links(&path, 2).unwrap();
    }
    let mut service = world.deferring(usize::MAX);
    let before = ask(&mut service, "/w/m/A.java");
    service.finish(before.id).unwrap();

    // when
    let changed = b"class F { int x; }";
    world.tree.write_unheard("m/d/F999.java", changed).unwrap();
    for _ in 0..2 {
        let answer = ask(&mut service, "/w/m/A.java");
        service.finish(answer.id).unwrap();
    }
    let after = ask(&mut service, "/w/m/A.java");

    // then
    assert_ne!(
        summary_of(&after, "d/F999.java"),
        summary_of(&before, "d/F999.java")
    );
}

#[test]
fn should_stay_complete_when_an_ignore_file_is_a_loop_or_cannot_be_reached() {
    // given
    for denied in [false, true] {
        let world = World::new(&[("A.java", b"class A {}")]);
        world.tree.write("m/d/B.java", b"class B {}").unwrap();
        if denied {
            world.tree.write("m/d/.gitignore", b"Skip.java").unwrap();
            world.tree.set_links("m/d/.gitignore", 2).unwrap();
        } else {
            let itself = "m/d/.gitignore";
            world.tree.link_to(itself, itself).unwrap();
        }
        world.tree.deny("m/d/.gitignore", denied);
        let mut service = world.service();

        // when
        let (first, second) = twice(&mut service);

        // then
        assert_eq!(paths(&first), ["A.java", "d/B.java"], "denied {denied}");
        assert_eq!(first.generation.generation, second.generation.generation);
        assert!(second.completeness.is_complete(), "{:?}", reasons(&second));
    }
}

#[test]
fn should_list_again_when_an_ignore_file_was_written_as_the_listing_began() {
    // given: the clock read just before the listing is the instant the rules were written, so an
    // equal stat proves nothing of them, though it is taken an hour later
    let world = World::new(&[("A.java", b"class A {}")]);
    world.tree.write("m/d/.gitignore", b"Skip.java").unwrap();
    world.tree.set_links("m/d/.gitignore", 2).unwrap();
    let written = world.tree.now();
    let clock = FakeWallClock::at(written);
    let tree = SlowListing(world.tree.clone(), clock.clone());
    let mut service = world.service_clocked(tree, clock);
    let mut ask = || {
        let answer = block_on(service.request_on_view(&uri("/w/m/.no-file"))).unwrap();
        service.finish(answer.id).unwrap();
        world.tree.listings()
    };

    // when
    let (first, second) = (ask(), ask());

    // then: listed again before the first answer, and settled from then on
    assert_eq!((first, second), (2, 2));
}

#[test]
fn should_watch_a_directory_that_joined_when_the_cookie_of_that_request_was_lost() {
    // given: an ignored build output joins the view in a request whose cookie never comes back
    let world = World::new(&[("A.java", b"class A {}")]);
    world.tree.write("m/mod/.gitignore", b"build/").unwrap();
    world.tree.write("m/mod/pom.xml", b"x").unwrap();
    world.tree.mkdir("m/mod/build/gen").unwrap();
    let mut service = world.service();
    ask_view(&mut service);
    world.tree.remove("m/mod/pom.xml").unwrap();
    world.tree.remove("m/mod/.gitignore").unwrap();
    world.tree.lose_cookies(true);
    let lost = ask_view(&mut service);
    world.tree.lose_cookies(false);

    // when
    let next = ask_view(&mut service);
    world
        .tree
        .write("m/mod/build/gen/New.java", b"class New {}")
        .unwrap();
    let made = ask_view(&mut service);

    // then
    assert!(!lost.completeness.is_complete());
    never_wrong(&next, &["A.java"]);
    assert_eq!(paths(&made), ["A.java", "mod/build/gen/New.java"]);
}

#[test]
fn should_publish_nothing_when_more_than_one_batch_of_unheard_files_is_unchanged() {
    // given: three batches of files, no two with one stat
    let world = World::new(&[("A.java", b"class A {}")]);
    for n in 0..600 {
        let path = format!("m/d/F{n}.java");
        world.tree.write(&path, b"class F {}").unwrap();
        world.tree.set_links(&path, 2).unwrap();
    }
    let mut service = world.deferring(usize::MAX);

    // when
    let (first, second) = twice(&mut service);

    // then
    assert_eq!(first.generation.generation, second.generation.generation);
    for answer in [&first, &second] {
        assert!(answer.completeness.is_complete(), "{:?}", reasons(answer));
    }
}

#[test]
fn should_rest_on_no_look_when_something_it_read_may_have_changed() {
    // given: each change alone, after a look at a build that includes `inc`
    type Change = fn(&FakeSourceTree);
    const SOURCES: &str = "m/src/main/java";
    let changes: [(&str, Change, bool); 19] = [
        ("nothing", |_| (), true),
        // Of what lies there no event is sure to come, and the answer that rests on the look stats it (`Unwatched`).
        (
            "a JAR of another repository",
            |tree| tree.write("m/sub/lib/x.jar", b"2").unwrap(),
            true,
        ),
        (
            "as many new files as are stat'ed",
            |tree| {
                for n in 0..64 {
                    tree.write(&format!("{SOURCES}/N{n}.java"), b"class N {}")
                        .unwrap();
                }
            },
            true,
        ),
        (
            "one more",
            |tree| {
                for n in 0..65 {
                    tree.write(&format!("{SOURCES}/N{n}.java"), b"class N {}")
                        .unwrap();
                }
            },
            false,
        ),
        (
            "an indexed source",
            |tree| {
                tree.write(&format!("{SOURCES}/A.java"), b"class A { int a; }")
                    .unwrap();
            },
            true,
        ),
        (
            "a source gone",
            |tree| tree.remove(&format!("{SOURCES}/A.java")).unwrap(),
            true,
        ),
        (
            "a new source",
            |tree| {
                tree.write(&format!("{SOURCES}/N.java"), b"class N {}")
                    .unwrap();
            },
            true,
        ),
        (
            "an editor's own file",
            |tree| {
                tree.write(&format!("{SOURCES}/A.java.tmp.1"), b"class A {}")
                    .unwrap();
                tree.remove(&format!("{SOURCES}/A.java.tmp.1")).unwrap();
            },
            true,
        ),
        (
            "another worktree's build",
            |tree| {
                tree.write("m/.claude/worktrees/n/build.gradle", b"n")
                    .unwrap();
            },
            true,
        ),
        (
            "a new directory",
            |tree| tree.mkdir(&format!("{SOURCES}/d")).unwrap(),
            false,
        ),
        (
            "a directory in the place of an indexed source",
            |tree| {
                tree.remove(&format!("{SOURCES}/A.java")).unwrap();
                tree.mkdir(&format!("{SOURCES}/A.java")).unwrap();
            },
            false,
        ),
        (
            "a directory gone",
            |tree| tree.remove("m/src/main/java/p").unwrap(),
            false,
        ),
        (
            "a build file",
            |tree| tree.write("m/build.gradle", b"y").unwrap(),
            false,
        ),
        (
            "a file that no view reads",
            |tree| tree.write("m/versions.txt", b"2").unwrap(),
            false,
        ),
        (
            "a JAR among sources",
            |tree| {
                tree.write(&format!("{SOURCES}/lib.jar"), b"j").unwrap();
            },
            false,
        ),
        (
            "a module",
            |tree| {
                tree.write(&format!("{SOURCES}/module-info.java"), b"module m {}")
                    .unwrap();
            },
            false,
        ),
        (
            "what Git ignores",
            |tree| {
                tree.write(&format!("{SOURCES}/.gitignore"), b"N.java")
                    .unwrap();
            },
            false,
        ),
        (
            "an included build's source",
            |tree| {
                tree.write("m/inc/src/main/java/P.java", b"class P { int p; }")
                    .unwrap();
            },
            false,
        ),
        (
            "more than is named",
            |tree| {
                for n in 0..=16 {
                    tree.write(&format!("{SOURCES}/{n}.class"), b"c").unwrap();
                }
            },
            false,
        ),
    ];

    for (what, change, expected) in changes {
        let world = World::new(&[
            (".claude/worktrees/o/build.gradle", b"o"),
            ("build.gradle", b"x"),
            ("sub/.git/HEAD", b"ref: refs/heads/main"),
            ("sub/lib/x.jar", b"1"),
            ("inc/src/main/java/P.java", b"class P {}"),
            ("src/main/java/A.java", b"class A {}"),
            ("src/main/java/p/B.java", b"class B {}"),
        ]);
        let mut service = world.service();
        let before = ask_view(&mut service).look;
        let mark = service.look_start(&uri(MAIN)).unwrap();
        let looked_at = LookedAt::new([("".into(), Box::from([rel("inc")]), Arc::default())]);
        let look = service.look_end(&uri(MAIN), mark, Arc::new(looked_at));

        // when
        change(&world.tree);
        let answer = ask_view(&mut service);

        // then
        assert_eq!(before, None);
        assert!(look.is_some());
        assert_eq!(answer.look, look.filter(|_| expected), "{what}");
    }
}

/// What a request finds by itself, with no event, counts for the request that finds it: the pin reads the mark after that.
#[test]
fn should_rest_on_no_look_when_the_request_itself_finds_what_no_event_told() {
    // given: a file with a second name, written through that one
    for (path, expected) in [
        ("src/main/java/A.java", true),
        ("inc/src/main/java/P.java", false),
        ("m/.gitignore", false),
    ] {
        let world = World::new(&[
            ("inc/src/main/java/P.java", b"class P {}"),
            ("m/.gitignore", b"x"),
            ("src/main/java/A.java", b"class A {}"),
        ]);
        let there = format!("m/{path}");
        world.tree.set_links(&there, 2).unwrap();
        let mut service = world.service();
        ask_view(&mut service);
        let mark = service.look_start(&uri(MAIN)).unwrap();
        let looked_at = LookedAt::new([("".into(), Box::from([rel("inc")]), Arc::default())]);
        let look = service.look_end(&uri(MAIN), mark, Arc::new(looked_at));

        // when
        world.tree.write_unheard(&there, b"class Q {}").unwrap();
        let answer = ask_view(&mut service);

        // then
        assert_eq!(answer.look, look.filter(|_| expected), "{path}");
    }
}

/// Past the cap a pin leaves files unchecked: the sources may be of another moment than the build that the look read.
#[test]
fn should_rest_on_no_look_when_more_than_the_cap_goes_unheard() {
    // given: as many files with a second name as a pin stats, and one more
    for (more, expected) in [(0, true), (1, false)] {
        let world = World::new(&[("A.java", b"class A {}")]);
        for n in 0..UNHEARD_CAP + more {
            let path = format!("m/d/F{n}.java");
            world.tree.write(&path, b"class F {}").unwrap();
            world.tree.set_links(&path, 2).unwrap();
        }
        let mut service = world.deferring(usize::MAX);
        ask_view(&mut service);
        let mark = service.look_start(&uri(MAIN)).unwrap();
        let looked_at = Arc::new(LookedAt::new([("".into(), Box::default(), Arc::default())]));
        let look = service.look_end(&uri(MAIN), mark, looked_at);

        // when
        let answer = ask_view(&mut service);

        // then
        assert!(look.is_some());
        assert_eq!(answer.look, look.filter(|_| expected), "{more} more");
    }
}

#[test]
fn should_rest_on_no_look_when_a_file_changed_while_it_ran() {
    // given: which builds it reads is not known before it ended, so any change may be of what it read: of a source, or of a file
    // that is told of beside the view
    for file in ["A.java", "A.java.tmp.1"] {
        let world = World::new(&[("src/main/java/A.java", b"class A {}")]);
        let mut service = world.service();
        ask_view(&mut service);
        // A look before says that neither is read.
        look_at(&mut service);
        let mark = service.look_start(&uri(MAIN)).unwrap();
        let path = format!("m/src/main/java/{file}");
        world.tree.write(&path, b"class A { int a; }").unwrap();
        ask_view(&mut service);

        // when
        let looked_at = Arc::new(LookedAt::new([("".into(), Box::default(), Arc::default())]));
        let look = service.look_end(&uri(MAIN), mark, looked_at);
        let answer = ask_view(&mut service);

        // then
        assert!(look.is_some());
        assert_eq!(answer.look, None, "{file}");
    }
}

/// A whole look at the view of [`MAIN`], whose only build is its root.
fn look_at<T: SourceTree>(service: &mut Service<T>) -> Option<Look> {
    let mark = service.look_start(&uri(MAIN))?;
    let looked_at = Arc::new(LookedAt::new([("".into(), Box::default(), Arc::default())]));
    service.look_end(&uri(MAIN), mark, looked_at)
}

/// That a path was a file's once says nothing of the directory that was there after it.
#[test]
fn should_rest_on_no_look_when_a_directory_goes_that_took_the_name_of_a_file() {
    // given: an editor's own file, gone, and a directory by its name, each told of
    const NAME: &str = "m/src/main/java/A.java.tmp.1";
    let world = World::new(&[("src/main/java/A.java", b"class A {}")]);
    let mut service = world.service();
    ask_view(&mut service);
    look_at(&mut service);
    world.tree.write(NAME, b"class A {}").unwrap();
    ask_view(&mut service);
    world.tree.remove(NAME).unwrap();
    let of_the_file = ask_view(&mut service).look;
    world.tree.mkdir(NAME).unwrap();
    let of_the_directory = ask_view(&mut service).look;
    let look = look_at(&mut service);

    // when
    world.tree.remove(NAME).unwrap();
    let answer = ask_view(&mut service);

    // then
    assert!(of_the_file.is_some() && look.is_some());
    assert_eq!((of_the_directory, answer.look), (None, None));
}

/// The nested worktree's file of the tests below.
const NESTED_A: &str = "/w/m/.claude/worktrees/n/A.java";

/// `m`, and a nested worktree sharing its `A.java` with a file of its own beside it.
fn main_and_nested() -> World {
    let world = World::new(&[("A.java", b"class A {}")]);
    world.nested(&[("A.java", b"class A {}"), ("Own.java", b"class Own {}")]);
    world
}

#[test]
fn should_free_a_deleted_view_when_nothing_asks_for_it() {
    // given: two views, asked and written back to a store that keeps nothing
    let world = main_and_nested();
    let mut service = world.service();
    let main = ask(&mut service, "/w/m/A.java");
    let nested = ask(&mut service, NESTED_A);
    assert_eq!(block_on(service.write_back(usize::MAX)), 0);
    world.backing.wipe();
    let own = Arc::downgrade(&held(&nested, "Own.java"));
    let shared = Arc::downgrade(&held(&nested, "A.java"));
    for answer in [main, nested] {
        service.finish(answer.id).unwrap();
    }

    // when
    world.delete_nested();
    let closed = service.close_gone().unwrap();

    // then: its watch and what it alone held are freed, what the other view holds is kept
    assert_eq!(closed, 1);
    assert_eq!(service.take_closed(), [uri(NESTED)]);
    assert_eq!(world.probe.forgotten(), [uri(NESTED)]);
    assert!(service.registry().view(&uri(NESTED)).is_none());
    assert_eq!(world.tree.live_watches(), 1);
    assert_eq!((own.strong_count(), shared.strong_count() > 0), (0, true));
    let main = ask(&mut service, "/w/m/A.java");
    assert!(main.completeness.is_complete(), "{:?}", reasons(&main));
    assert_eq!(service.close_gone(), Ok(0));
}

#[test]
fn should_keep_a_deleted_view_open_when_a_request_has_it_pinned() {
    // given
    let world = main_and_nested();
    let mut service = world.service();
    let pinned = ask(&mut service, NESTED_A);
    world.delete_nested();

    // when
    let while_pinned = service.close_gone().unwrap();
    let read = service.registry().read(pinned.id, &rel("Own.java")).is_ok();
    service.finish(pinned.id).unwrap();
    let finished = service.close_gone().unwrap();

    // then
    assert_eq!((while_pinned, read, finished), (0, true, 1));
}

#[test]
fn should_open_afresh_when_a_worktree_is_made_again_at_its_path() {
    // given: a view past its first generation, with hints its watch still holds
    let world = main_and_nested();
    let mut service = world.service();
    for size in 1..4 {
        let own = "m/.claude/worktrees/n/Own.java";
        world.tree.write(own, &vec![b' '; size]).unwrap();
        let answer = ask(&mut service, NESTED_A);
        service.finish(answer.id).unwrap();
    }
    world
        .tree
        .write("m/.claude/worktrees/n/New.java", b"class New {}")
        .unwrap();

    // when
    world.make_again(&[("A.java", b"class A { int again; }")]);
    let first = ask(&mut service, NESTED_A);
    service.finish(first.id).unwrap();
    let second = ask(&mut service, NESTED_A);

    // then: at once complete, from generation 1, with the new files alone, and heard
    for answer in [&first, &second] {
        assert_eq!(sizes(answer), [("A.java".to_owned(), 22)]);
        assert_eq!(answer.generation.generation.0, 1);
        assert!(answer.completeness.is_complete(), "{:?}", reasons(answer));
        assert_eq!(answer.cookie_round_trips.len(), 1);
    }
    assert_eq!(service.take_closed(), [uri(NESTED)]);
    assert_eq!(world.tree.live_watches(), 1);
}

#[test]
fn should_drop_the_hints_a_view_had_taken_when_it_is_closed() {
    // given: a request on the nested worktree dropped with a hint taken and not applied
    let world = main_and_nested();
    let gates = Arc::new(Gates::default());
    let mut service = world.service_over(Stalls(world.tree.clone(), Arc::clone(&gates)));
    let opened = block_on(service.request(&uri(NESTED_A))).unwrap();
    service.finish(opened.id).unwrap();
    world
        .tree
        .write("m/.claude/worktrees/n/New.java", b"class New {}")
        .unwrap();
    gates.take.store(true, Ordering::SeqCst);
    drop_at_a_gate(&mut service, &gates, NESTED_A);

    // when
    world.make_again(&[("A.java", b"class A { int again; }")]);
    let after = block_on(service.request(&uri(NESTED_A))).unwrap();

    // then: the old view's hint asks nothing of the new one
    assert_eq!(after.generation.generation.0, 1);
    assert!(after.completeness.is_complete(), "{:?}", reasons(&after));
}

#[test]
fn should_open_afresh_when_a_root_is_moved_away_and_replaced() {
    // given
    let world = main_and_nested();
    let mut service = world.service();
    let before = ask(&mut service, NESTED_A);
    service.finish(before.id).unwrap();
    let root = "m/.claude/worktrees/n";
    world.tree.write("other/.git", b"gitdir: x").unwrap();
    world
        .tree
        .write("other/A.java", b"class A { int o; }")
        .unwrap();

    // when
    world.tree.rename(root, "away").unwrap();
    world.tree.rename("other", root).unwrap();
    let after = ask(&mut service, NESTED_A);

    // then
    assert_eq!(sizes(&after), [("A.java".to_owned(), 18)]);
    assert_eq!(after.generation.generation.0, 1);
    assert!(after.completeness.is_complete(), "{:?}", reasons(&after));
}

#[test]
fn should_open_afresh_when_a_root_s_git_entry_names_another_repository() {
    // given
    let world = main_and_nested();
    let mut service = world.service();
    let before = ask(&mut service, NESTED_A);
    service.finish(before.id).unwrap();

    // when: `git init` in place of the linked worktree's `.git`, the directory and its files kept
    world.probe.remove_worktree(&uri(NESTED)).unwrap();
    let files: [(&str, &[u8]); 1] = [("A.java", b"class A {}")];
    world.probe.init(&uri(NESTED), &files).unwrap();
    let after = ask(&mut service, NESTED_A);

    // then: its commits are asked of the new repository
    assert_eq!(service.take_closed(), [uri(NESTED)]);
    assert!(after.completeness.is_complete(), "{:?}", reasons(&after));
}

#[test]
fn should_refuse_a_request_when_the_old_view_at_its_path_is_still_in_use() {
    // given
    let world = main_and_nested();
    let mut service = world.service();
    let pinned = ask(&mut service, NESTED_A);
    world.make_again(&[("A.java", b"class A { int again; }")]);

    // when
    let refused = block_on(service.request(&uri(NESTED_A))).map(|a| a.id);
    service.finish(pinned.id).unwrap();
    let answered = ask(&mut service, NESTED_A);

    // then
    assert_eq!(refused, Err(ServiceError::View(ViewError::InUse)));
    assert_eq!(sizes(&answered), [("A.java".to_owned(), 22)]);
}

#[test]
fn should_keep_a_view_when_its_root_cannot_be_looked_at() {
    // given
    let world = main_and_nested();
    let mut service = world.service();
    let before = ask(&mut service, NESTED_A);
    service.finish(before.id).unwrap();
    let unmounted = RootSeen {
        mount: 2,
        dir: None,
        marked: false,
    };
    let unseen = [
        Err(SourceTreeError::PermissionDenied),
        Err(SourceTreeError::Io(std::io::ErrorKind::TimedOut)),
        Err(SourceTreeError::Interrupted),
        Ok(unmounted),
    ];

    for seen in unseen {
        // when
        world.tree.hide_roots(Some(seen));
        let closed = service.close_gone();
        let during = ask(&mut service, NESTED_A);
        service.finish(during.id).unwrap();

        // then: the view goes on as it was
        assert_eq!(closed, Ok(0), "{seen:?}");
        let (was, is) = (&before.generation, &during.generation);
        assert!(Arc::ptr_eq(was, is), "{seen:?}: {:?}", is.generation);
    }
    assert_eq!(service.take_closed(), []);
}

#[test]
fn should_have_one_look_out_and_answer_others_when_a_root_hangs() {
    for views in [1, 4] {
        // given: idle views on a filesystem that stops answering, over a pool of four threads
        let (world, files) = given::with_views_on_a_mount(views);
        let threads = given::Threads::four();
        let tree = given::SmallPool(world.tree.clone(), Arc::clone(&threads));
        let mut service = world.service_over(tree);
        for file in files.iter().map(String::as_str).chain([NESTED_A]) {
            let answer = block_on(service.request(&uri(file))).unwrap();
            service.finish(answer.id).unwrap();
        }
        *threads.hangs.lock().unwrap() = Some("/w/m/hung".to_owned());

        for tick in 0..40 {
            // when
            let closed = service.close_gone();
            let asked = given::at_once(service.request(&uri(NESTED_A)));

            // then: it does not wait, and another worktree is answered as ever
            assert_eq!(closed, Ok(0));
            let Some(Ok(answer)) = asked else {
                panic!("tick {tick}, {views} views: {asked:?}");
            };
            assert!(answer.completeness.is_complete(), "{:?}", reasons(&answer));
            service.finish(answer.id).unwrap();
        }
        assert_eq!(threads.free.load(Ordering::SeqCst), 3, "{views} views");

        // when: a request on the hanging root itself, which nothing can answer
        let hung = given::at_once(service.request(&uri(&files[0])));

        // then: its look takes one thread more, and the others are still answered
        assert!(hung.is_none());
        assert_eq!(threads.free.load(Ordering::SeqCst), 2, "{views} views");
        assert!(given::at_once(service.request(&uri(NESTED_A))).is_some());
    }
}

#[test]
fn should_keep_a_view_opened_since_when_a_late_look_saw_nothing_at_its_root() {
    // given: a look that starts, sees the worktree deleted and answers only later
    let world = main_and_nested();
    let gate = given::Late::default();
    let mut service = world.service_over(given::LateLooks(world.tree.clone(), gate.clone()));
    let before = block_on(service.request(&uri(NESTED_A))).unwrap();
    service.finish(before.id).unwrap();
    gate.hold(true);
    world.delete_nested();
    assert_eq!(service.close_gone(), Ok(0));

    // when: it is made again and asked about before the look is back
    world.nested(&NEW);
    let again = block_on(service.request(&uri(NESTED_A))).unwrap();
    service.finish(again.id).unwrap();
    service.take_closed();
    gate.hold(false);
    let late = service.close_gone();

    // then: what the look saw was the old view's; and the next one starts at once
    assert_eq!((late, service.take_closed()), (Ok(0), vec![]));
    world.delete_nested();
    assert_eq!(service.close_gone(), Ok(1));
}

#[test]
fn should_take_the_directory_there_now_when_another_filesystem_is_mounted_over_the_root() {
    for ticked in [false, true] {
        // given
        let world = main_and_nested();
        let mut service = world.service();
        let before = ask(&mut service, NESTED_A);
        service.finish(before.id).unwrap();
        let mut seen = block_on(world.tree.root_seen(&uri(NESTED))).unwrap();
        seen.mount = 2;

        // when: another mount shows a worktree there, a file of it with the old one's very stat
        let own = "m/.claude/worktrees/n/Own.java";
        world.tree.swap_unseen(own, b"class Now {}").unwrap();
        world.tree.hide_roots(Some(Ok(seen)));
        if ticked {
            assert_eq!(service.close_gone(), Ok(0));
            assert_eq!(world.tree.live_watches(), 0, "the old watch is let go");
        }
        let first = ask(&mut service, NESTED_A);
        service.finish(first.id).unwrap();
        let watches = world.tree.watches();
        let second = ask(&mut service, NESTED_A);
        service.finish(second.id).unwrap();

        // then: read, watched and complete at once, and taken for the view's own since
        for answer in [&first, &second] {
            let (was, is) = (held(&before, "Own.java"), held(answer, "Own.java"));
            assert!(!Arc::ptr_eq(&was, &is), "ticked: {ticked}");
            assert!(answer.completeness.is_complete(), "{:?}", reasons(answer));
        }
        assert_eq!(service.close_gone(), Ok(0));
        assert_eq!(world.tree.watches(), watches, "watched once");
        assert_eq!(service.take_closed(), []);
    }
}

#[test]
fn should_read_every_file_again_when_a_root_made_again_cannot_be_told_from_the_old_one() {
    for lost in [true, false] {
        // given: a filesystem with no birth times, whose root is always the same to look at
        let world = main_and_nested();
        let mut seen = block_on(world.tree.root_seen(&uri(NESTED))).unwrap();
        seen.dir.as_mut().unwrap().born = None;
        world.tree.hide_roots(Some(Ok(seen)));
        let mut service = world.service();
        let before = ask(&mut service, NESTED_A);
        service.finish(before.id).unwrap();

        // when: a file holds another text of the same size and stat, and its directory's going was
        // heard, or lost with other events
        let own = "m/.claude/worktrees/n/Own.java";
        world.tree.swap_unseen(own, b"class Now {}").unwrap();
        if lost {
            world.tree.lose_watches(WatchErrorKind::Other);
        } else {
            world.tree.overflow_watches();
        }
        let mut after = ask(&mut service, NESTED_A);
        if !after.completeness.is_complete() {
            service.finish(after.id).unwrap();
            after = ask(&mut service, NESTED_A);
        }

        // then
        assert!(after.completeness.is_complete(), "{:?}", reasons(&after));
        let (was, is) = (held(&before, "Own.java"), held(&after, "Own.java"));
        assert!(!Arc::ptr_eq(&was, &is), "lost: {lost}");
        service.finish(after.id).unwrap();
        // and once it has, a rescan with no such doubt reads only what a stat cannot prove
        let (listings, reads) = (world.tree.listings(), world.tree.reads());
        world.tree.event_on_root();
        let later = ask(&mut service, NESTED_A);
        service.finish(later.id).unwrap();
        assert!(world.tree.listings() > listings, "a rescan");
        assert_eq!(world.tree.reads(), reads, "lost: {lost}");
    }
}

#[test]
fn should_say_the_cookie_can_be_written_when_only_the_git_entry_was_away() {
    for (read_only, lasting) in [(false, false), (true, true)] {
        // given
        let world = main_and_nested();
        let moment = given::Moment::default();
        let tree = given::Interrupted(world.tree.clone(), Arc::clone(&moment));
        let mut service = world.service_over(tree);
        let before = block_on(service.request(&uri(NESTED_A))).unwrap();
        service.finish(before.id).unwrap();

        // when: no cookie can be written, for the `.git` is away just then or for good
        let disk = world.tree.clone();
        let act = Box::new(move || {
            if read_only {
                disk.refuse_cookies(true);
            } else {
                disk.remove("m/.claude/worktrees/n/.git").unwrap();
            }
        });
        *moment.lock().unwrap() = Some((given::Call::WriteCookie, false, act));
        let during = block_on(service.request(&uri(NESTED_A))).unwrap();
        service.finish(during.id).unwrap();

        // then: incomplete both times, and only the read-only worktree stays so
        assert!(!during.completeness.is_complete());
        assert_eq!(during.progress.cookies, !lasting);
        let git = "m/.claude/worktrees/n/.git";
        if !read_only {
            world.tree.write(git, b"gitdir: x").unwrap();
        }
        let next = block_on(service.request(&uri(NESTED_A))).unwrap();
        assert_eq!(next.completeness.is_complete(), !lasting);
    }
}

#[test]
fn should_close_the_outer_view_too_when_a_checkout_and_its_nested_repository_are_both_replaced() {
    // given
    let (world, mut service) = nested_repository();

    // when: both deleted, and the checkout alone made again, with a plain directory at the path
    world.tree.remove("m").unwrap();
    world.probe.remove_worktree(&uri("/w/m/sub")).unwrap();
    for (path, bytes) in [
        ("m/.git/HEAD", "ref: refs/heads/main"),
        ("m/A.java", "class A { int again; }"),
        ("m/sub/X.java", "class X { again }"),
    ] {
        world.tree.write(path, bytes.as_bytes()).unwrap();
    }
    let after = ask(&mut service, "/w/m/sub/X.java");

    // then: neither old view answers
    assert_eq!(service.take_closed(), [uri("/w/m/sub"), uri(MAIN)]);
    assert_eq!(
        (after.view.clone(), after.generation.generation.0),
        (uri(MAIN), 1)
    );
    assert_eq!(
        sizes(&after),
        [("A.java".to_owned(), 22), ("sub/X.java".to_owned(), 17)]
    );
}

#[test]
fn should_close_the_view_when_its_worktree_is_made_again_just_after_its_watch_is_set() {
    // given: a view opening, its directory replaced once the watch is on the old one
    let world = main_and_nested();
    let moment = given::Moment::default();
    let tree = given::Interrupted(world.tree.clone(), Arc::clone(&moment));
    let mut service = world.service_over(tree);
    let disk = world.clone();
    let act = Box::new(move || disk.make_again(&NEW));
    *moment.lock().unwrap() = Some((given::Call::Watch, true, act));

    // when
    let opened = block_on(service.request(&uri(NESTED_A)));
    if let Ok(answer) = opened {
        service.finish(answer.id).unwrap();
    }
    let closed = service.close_gone();

    // then: the view is known to be of the old directory, which its watch is on
    assert_eq!(closed, Ok(1));
}

#[test]
fn should_set_no_watch_when_it_was_lost_and_the_root_cannot_be_looked_at() {
    // given
    let world = main_and_nested();
    let mut service = world.service();
    let before = ask(&mut service, NESTED_A);
    service.finish(before.id).unwrap();
    let watches = world.tree.watches();

    // when: whose directory is there now cannot be told
    let refused = Err(SourceTreeError::PermissionDenied);
    world.tree.hide_roots(Some(refused));
    world.tree.lose_watches(WatchErrorKind::Other);
    let during = ask(&mut service, NESTED_A);
    service.finish(during.id).unwrap();

    // then: none is set until it can be
    assert_eq!(world.tree.watches(), watches);
    assert!(!during.completeness.is_complete());
    world.tree.hide_roots(None);
    let after = ask(&mut service, NESTED_A);
    assert!(after.completeness.is_complete(), "{:?}", reasons(&after));
}

#[test]
fn should_give_the_files_to_the_parent_when_an_open_nested_root_loses_its_git_entry() {
    for looked in [false, true] {
        // given
        let (world, mut service) = nested_repository();

        // when: only its `.git` goes; its view is closed on a tick, or by the request
        world.tree.remove("m/sub/.git").unwrap();
        world.probe.remove_worktree(&uri("/w/m/sub")).unwrap();
        if looked {
            assert_eq!(service.close_gone(), Ok(1));
        }
        let first = ask(&mut service, "/w/m/sub/X.java");
        service.finish(first.id).unwrap();
        let second = ask(&mut service, "/w/m/sub/X.java");

        // then
        assert_eq!(world.probe.forgotten(), [uri("/w/m/sub")], "{looked}");
        assert_eq!(first.view, uri(MAIN));
        assert_eq!(paths(&second), ["A.java", "sub/X.java"], "{looked}");
        assert!(second.completeness.is_complete(), "{:?}", reasons(&second));
        world
            .tree
            .write("m/sub/X.java", b"class X { int y; }")
            .unwrap();
        let third = ask(&mut service, "/w/m/A.java");
        assert!(sizes(&third).contains(&("sub/X.java".to_owned(), 18)));
    }
}

#[test]
fn should_keep_a_deleted_nested_view_s_files_out_of_the_parent_when_it_is_closed() {
    // given
    let (world, mut service) = nested_repository();

    // when: deleted and closed; then a plain directory made at its path
    world.tree.remove("m/sub").unwrap();
    world.probe.remove_worktree(&uri("/w/m/sub")).unwrap();
    assert_eq!(service.close_gone(), Ok(1));
    let deleted = ask_view(&mut service);
    world.tree.write("m/sub/Y.java", b"class Y {}").unwrap();
    let mut plain = ask_view(&mut service);
    if !plain.completeness.is_complete() {
        plain = ask_view(&mut service);
    }

    // then: nothing of it joins, and what is made there since does
    assert_eq!(paths(&deleted), ["A.java"]);
    assert!(
        deleted.completeness.is_complete(),
        "{:?}",
        reasons(&deleted)
    );
    assert_eq!(paths(&plain), ["A.java", "sub/Y.java"]);
    assert!(plain.completeness.is_complete(), "{:?}", reasons(&plain));
}

/// The two versions of the nested worktree in the race tests, each file of its own size.
const OLD: [(&str, &[u8]); 2] = [("A.java", b"class A {}"), ("B.java", b"class B {}")];
const NEW: [(&str, &[u8]); 2] = [("A.java", b"class A { a }"), ("B.java", b"class B { bb }")];

#[test]
fn should_answer_honestly_and_then_afresh_when_a_worktree_is_made_again_at_any_step_of_a_request() {
    let mut met = Vec::new();
    for call in given::Call::ALL {
        for after in [false, true] {
            for (open, edited) in [(false, false), (true, false), (true, true)] {
                // given: a request that opens the view (a cold index), or one on an open view, with
                // or without an edit it has to read
                let case = format!("{call:?}, after: {after}, open: {open}, edited: {edited}");
                let world = World::new(&[("A.java", b"class A {}")]);
                world.nested(&OLD);
                let moment = given::Moment::default();
                let tree = given::Interrupted(world.tree.clone(), Arc::clone(&moment));
                let mut service = world.service_over(tree);
                if open {
                    let answer = block_on(service.request(&uri(NESTED_A))).unwrap();
                    service.finish(answer.id).unwrap();
                }
                let mut old = OLD;
                if edited {
                    old[0].1 = b"class A { edited }";
                    let file = "m/.claude/worktrees/n/A.java";
                    world.tree.write(file, old[0].1).unwrap();
                }

                // when: the worktree is deleted and made again at that call
                let disk = world.clone();
                let act = Box::new(move || disk.make_again(&NEW));
                *moment.lock().unwrap() = Some((call, after, act));
                let during = block_on(service.request(&uri(NESTED_A)));
                if moment.lock().unwrap().take().is_some() {
                    continue;
                }
                met.push((call, after));
                if let Ok(answer) = &during {
                    // then: complete only over a state the disk held
                    let held = sizes(answer);
                    let whole = held == version(&old) || held == version(&NEW);
                    assert!(
                        whole || !answer.completeness.is_complete(),
                        "{case}: complete over {held:?}"
                    );
                    service.finish(answer.id).unwrap();
                }
                // and the next request is of the new worktree alone, or says it is not yet
                let next = block_on(service.request(&uri(NESTED_A))).unwrap();
                assert_eq!(sizes(&next), version(&NEW), "{case}");
                assert!(
                    next.completeness.is_complete(),
                    "{case}: {:?}",
                    reasons(&next)
                );
                service.finish(next.id).unwrap();
                // and with it deleted for good, nothing of it is left
                world.delete_nested();
                assert_eq!(service.close_gone(), Ok(1), "{case}");
                assert_eq!(world.tree.live_watches(), 0, "{case}");
            }
        }
    }
    met.dedup();
    assert_eq!(
        met.len(),
        14,
        "every call was met, before and after: {met:?}"
    );
}

#[test]
fn should_leave_nothing_open_when_a_worktree_is_deleted_at_any_step_of_its_cold_index() {
    for call in given::Call::ALL {
        for after in [false, true] {
            // given
            let world = World::new(&[("A.java", b"class A {}")]);
            world.nested(&OLD);
            let moment = given::Moment::default();
            let tree = given::Interrupted(world.tree.clone(), Arc::clone(&moment));
            let mut service = world.service_over(tree);

            // when
            let disk = world.clone();
            *moment.lock().unwrap() = Some((call, after, Box::new(move || disk.delete_nested())));
            let during = block_on(service.request(&uri(NESTED_A)));

            // then: an error, or an answer complete only over the worktree as it was or none
            let case = format!("{call:?}, after: {after}");
            if let Ok(answer) = during {
                let held = sizes(&answer);
                let whole = held == version(&OLD) || held.is_empty();
                assert!(
                    whole || !answer.completeness.is_complete(),
                    "{case}: {held:?}"
                );
                service.finish(answer.id).unwrap();
            }
            service.close_gone().unwrap();
            assert_eq!(world.tree.live_watches(), 0, "{case}");
            assert!(service.registry().view(&uri(NESTED)).is_none(), "{case}");
        }
    }
}

#[test]
fn should_not_watch_another_directory_for_the_old_view_when_its_root_is_replaced_during_a_request()
{
    // given
    let world = main_and_nested();
    let moment = given::Moment::default();
    let tree = given::Interrupted(world.tree.clone(), Arc::clone(&moment));
    let mut service = world.service_over(tree);
    let opened = block_on(service.request(&uri(NESTED_A))).unwrap();
    service.finish(opened.id).unwrap();
    let watches = world.tree.watches();

    // when
    let disk = world.clone();
    let act = Box::new(move || disk.make_again(&NEW));
    *moment.lock().unwrap() = Some((given::Call::WriteCookie, false, act));
    let during = block_on(service.request(&uri(NESTED_A))).unwrap();

    // then
    assert!(!during.completeness.is_complete());
    assert_eq!(world.tree.watches(), watches);
}

#[test]
fn should_name_the_files_with_a_syntax_error_until_they_are_mended_when_a_view_stands() {
    // given: more of them than are named, and the last by path are two that no diagnostic names
    let files: [(&str, &[u8]); 9] = [
        ("A.java", b"TOLD"),
        ("B.java", b"BOTH"),
        ("C.java", b"TOLD"),
        ("D.java", b"TOLD"),
        ("E.java", b"TOLD"),
        ("F.java", b""),
        ("G.java", b"BAD"),
        ("Y.java", b"LOST"),
        ("Z.java", b"LOST"),
    ];
    let world = World::new(&files);
    let mut service = world.service();
    let stands = |service: &mut Service| {
        let answer = ask(service, "/w/m/F.java");
        service.finish(answer.id).unwrap();
        let [view] = service.standing().try_into().unwrap();
        view
    };
    // when
    let before = stands(&mut service);
    for path in ["m/A.java", "m/C.java", "m/D.java", "m/Y.java"] {
        world.tree.write(path, b"mended").unwrap();
    }
    let after = stands(&mut service);
    for path in ["m/B.java", "m/E.java", "m/Z.java"] {
        world.tree.write(path, b"mended").unwrap();
    }
    let none = stands(&mut service);
    // then: those first that nothing else tells of
    let named = |view: &Standing| {
        let first = view.broken.first.iter();
        let first = first.map(|(path, line)| (path.as_str().to_owned(), *line));
        (view.broken.files, first.collect::<Vec<_>>())
    };
    let of = |files: &[(&str, Option<u32>)]| -> Vec<(String, Option<u32>)> {
        files
            .iter()
            .map(|(p, line)| ((*p).to_owned(), *line))
            .collect()
    };
    let five = [
        ("Y.java", Some(2)),
        ("Z.java", Some(2)),
        ("A.java", None),
        ("B.java", None),
        ("C.java", None),
    ];
    assert_eq!(named(&before), (7, of(&five)));
    let left = [("Z.java", Some(2)), ("B.java", None), ("E.java", None)];
    assert_eq!(named(&after), (3, of(&left)));
    assert_eq!(named(&none), (0, Vec::new()));
    let said = |view: &Standing| {
        let because = view.because.iter();
        because
            .filter(|why| matches!(why, IncompleteReason::SyntaxErrors { .. }))
            .cloned()
            .collect::<Vec<_>>()
    };
    let count = |files| vec![IncompleteReason::SyntaxErrors { files }];
    assert_eq!(
        [&before, &after, &none].map(said),
        [count(7), count(3), Vec::new()]
    );
}

#[test]
fn should_say_how_a_view_stands_and_look_at_nothing_when_no_question_is_asked() {
    // given: a view with two of its files left to the settle
    let (world, mut service) = two_packages();
    assert!(service.standing().is_empty());
    let first = ask(&mut service, "/w/m/p/A.java");
    service.finish(first.id).unwrap();
    let mut seen = Vec::new();
    // when: before the settle, after it, and after a write that no hint was taken of
    seen.push(service.standing());
    while block_on(service.settle(usize::MAX)).unwrap() {}
    seen.push(service.standing());
    world
        .tree
        .write("m/p/A.java", b"class A { int i; }")
        .unwrap();
    seen.push(service.standing());
    // then
    let seen = seen.concat();
    let numbers = seen
        .iter()
        .map(|v| [v.files, v.indexed, v.stale, v.pending]);
    assert_eq!(
        numbers.collect::<Vec<_>>(),
        [[4, 2, 0, 0], [4, 4, 0, 0], [4, 4, 0, 0]]
    );
    let partly = IncompleteReason::ModulePartlyIndexed {
        module: ModuleName::worktree(),
        indexed: 2,
        files: 4,
    };
    let because = seen.iter().map(|v| v.because.clone());
    assert_eq!(because.collect::<Vec<_>>(), [vec![partly], vec![], vec![]]);
    assert!(seen.iter().all(|view| view.root == uri(MAIN)));
    assert_eq!(seen[1], seen[2]);
}
