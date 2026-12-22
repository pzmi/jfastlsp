//! Component tests of the view service (IDX-09): the shell over the registry, driven over the
//! testkit's fakes (a fake tree, a scripted repository, an in-memory store, a fake wall clock).

use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::task::Poll;
use std::time::Duration;

use jfl_application::source_tree::{
    FileStat, FsKind, Hint, Hints, Links, ListMode, Listing, MTime, ReadBytes, SourceTree,
    SourceTreeError, WatchErrorKind,
};
use jfl_application::syntax_indexer::{GrammarId, Indexed, SyntaxIndexError, SyntaxIndexer};
use jfl_application::view_service::UNHEARD_CAP;
use jfl_application::{
    Answer, CountingClock, RepoProbeError, ServiceConfig, ServiceError, Summary, SummaryStore,
    ViewService, WallClock,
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

    /// Summarises any file to an empty summary, refuses one that starts with `BAD`, and counts calls.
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

        fn summariser_version(&self) -> u32 {
            1
        }

        fn index(
            &self,
            bytes: Vec<u8>,
        ) -> impl Future<Output = Result<Indexed, SyntaxIndexError>> + Send {
            self.0.fetch_add(1, Ordering::Relaxed);
            core::future::ready(if bytes.starts_with(b"BAD") {
                Err(SyntaxIndexError::TooMuchWork)
            } else {
                Ok(Indexed {
                    summary: SummaryBuilder::new(Language::Java).finish(),
                    diagnostics: Vec::new(),
                    diagnostics_dropped: 0,
                })
            })
        }
    }

    pub(crate) type Service = ViewService<
        FakeSourceTree,
        FakeRepoProbe,
        Indexer,
        MemorySummaryStore,
        FakeWallClock,
        FnvHasher,
    >;

    /// One repository at `/w/m`, its files written to the tree and committed; the tree's root is `/w`.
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
    pub(crate) fn ask_view(service: &mut Service) -> Answer {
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

    /// The paths of the answer's generation.
    pub(crate) fn paths(answer: &Answer) -> Vec<String> {
        answer
            .generation
            .index
            .iter()
            .filter(|(_, e)| e.seen.stat.is_some())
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
}
use given::{
    AsyncTakesOnly, DeadlinesCounted, Gates, LateWriter, MAIN, NESTED, Prefetches,
    RefusesTheRewatch, RefusingWatch, RescanAtCookie, SlowListing, Stalls, World, ask, ask_view,
    drop_at_a_gate, held, indexed, paths, reasons, rel, summary_of, uri,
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
    world.tree.write("m/src/L.kt", b"fun f() {}").unwrap();
    let created = ask(&mut service, "/w/m/A.java");
    service.finish(created.id).unwrap();
    world.tree.write("m/src/L.kt", b"fun g() {}").unwrap();
    let edited = ask(&mut service, "/w/m/A.java");
    service.finish(edited.id).unwrap();
    world.tree.remove("m/src/L.kt").unwrap();
    let removed = ask(&mut service, "/w/m/A.java");

    // then: a create or remove rescans and counts again; an edit costs no rescan
    assert_eq!(first.other_sources.seen_from(&a), 0);
    assert!(created.generation.generation > first.generation.generation);
    assert_eq!(created.other_sources.seen_from(&a), 1);
    assert_eq!(edited.generation.generation, created.generation.generation);
    assert_eq!(edited.other_sources.seen_from(&a), 1);
    assert!(removed.generation.generation > edited.generation.generation);
    assert_eq!(removed.other_sources.seen_from(&a), 0);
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
    assert_eq!(answer.other_sources.seen_from(&a), 2);
    assert_eq!(answer.other_sources.total(), 3);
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
    // given: an ignore file that is a link out of the worktree, and one with a second name
    for hard in [false, true] {
        let world = World::new(&[("A.java", b"class A {}")]);
        world.tree.write("rules.txt", b"Skip.java").unwrap();
        world.tree.write("m/d/Skip.java", b"class Skip {}").unwrap();
        if hard {
            world.tree.write("m/d/.gitignore", b"Skip.java").unwrap();
            world.tree.set_links("m/d/.gitignore", 2).unwrap();
        } else {
            world.tree.link_to("m/d/.gitignore", "rules.txt").unwrap();
        }
        let mut service = world.service();
        let (before, again) = twice(&mut service);

        // when
        let target = if hard { "m/d/.gitignore" } else { "rules.txt" };
        world.tree.write_unheard(target, b"Other.java").unwrap();
        let after = ask_view(&mut service);

        // then
        assert_eq!(paths(&before), ["A.java"]);
        assert_eq!(before.generation.generation, again.generation.generation);
        assert_eq!(paths(&after), ["A.java", "d/Skip.java"], "hard {hard}");
        assert!(after.completeness.is_complete(), "{:?}", reasons(&after));
    }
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
        world
            .tree
            .link_to("m/d/.gitignore", "m/d/.gitignore")
            .unwrap();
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
    world.tree.link_to("m/d/.gitignore", "rules.txt").unwrap();
    world.tree.write("rules.txt", b"Skip.java").unwrap();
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
