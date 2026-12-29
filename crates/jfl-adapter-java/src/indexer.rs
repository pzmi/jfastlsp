//! [`JavaIndexer`]: the `SyntaxIndexer` port over a [`Grammar`], with one parser per thread,
//! reused for every file that thread indexes, and the last few trees the queries' syntax facts
//! were read from ([`crate::trees`]).

use core::future::Future;
use std::cell::RefCell;
use std::sync::Arc;

use jfl_application::scope_facts::SiteSyntax;
use jfl_application::scope_facts::java::JavaSiteSyntax;
use jfl_application::syntax_indexer::{GrammarId, Indexed, SyntaxIndexError, SyntaxIndexer};
use jfl_application::{BlockingPool, FileText, Part};
use jfl_domain::{ByteRange, Language, RaisedBy};

use crate::extract::{self, Work, Worker};
use crate::grammar::Grammar;
use crate::scopes;
use crate::trees::{TREE_CACHE_BYTES, TREE_CACHE_FILES, Trees};

/// The card that last changed how the same bytes are summarised (a `SyntaxKey` input).
///
/// A change of the queries is one of these, and looks like none: pinned by
/// `indexer::tests::should_ask_for_a_raise_when_a_query_changes`.
pub const SUMMARISER_VERSION: RaisedBy = RaisedBy::card("PREC-20");

thread_local! {
    /// This thread's parser. A parser holds a few kilobytes of tables and its parse stack; making
    /// one per file would cost an allocation burst per file.
    static WORKER: RefCell<Option<Worker>> = const { RefCell::new(None) };
}

/// Summarises `bytes` with `grammar` on this thread's worker.
fn summarise_on_thread(
    grammar: &Grammar,
    bytes: &[u8],
) -> (Result<Indexed, SyntaxIndexError>, Work) {
    WORKER.with(|cell| match cell.try_borrow_mut() {
        Ok(mut slot) => {
            extract::index_counted(grammar, slot.get_or_insert_with(Worker::new), bytes)
        }
        // Only a re-entrant call could find it borrowed; it gets a worker of its own.
        Err(_) => extract::index_counted(grammar, &mut Worker::new(), bytes),
    })
}

/// The syntax facts of the site at `name` of `text` ([`scopes`]), parsed on this thread's worker.
fn site_on_thread(grammar: &Grammar, text: &str, name: ByteRange) -> Option<SiteSyntax> {
    WORKER
        .with(|cell| match cell.try_borrow_mut() {
            Ok(mut slot) => {
                scopes::site_syntax(grammar, slot.get_or_insert_with(Worker::new), text, name)
            }
            Err(_) => scopes::site_syntax(grammar, &mut Worker::new(), text, name),
        })
        .map(SiteSyntax::Java)
}

/// Java's facts, tagged as Java's for the port.
fn tagged(facts: Vec<Option<JavaSiteSyntax>>) -> Vec<Option<SiteSyntax>> {
    facts.into_iter().map(|f| f.map(SiteSyntax::Java)).collect()
}

/// [`site_on_thread`] for each of `names`, over the tree `trees` keeps for `part` of `text` (parsed on this
/// thread's worker when none is kept): the same facts, a walk instead of a parse for a text asked
/// before; none for a file past [`scopes::MAX_FACTS_BYTES`], as for one site.
fn sites_kept(
    grammar: &Grammar,
    trees: &Trees,
    text: &Arc<FileText>,
    names: &[ByteRange],
    part: &Part,
) -> Vec<Option<SiteSyntax>> {
    if text.text.len() > scopes::MAX_FACTS_BYTES {
        return vec![None; names.len()];
    }
    let parsed = trees.get_or_parse(text, part, || {
        WORKER.with(|cell| match cell.try_borrow_mut() {
            Ok(mut slot) => scopes::parse_for_facts(
                grammar,
                slot.get_or_insert_with(Worker::new),
                &text.text,
                part,
            ),
            Err(_) => scopes::parse_for_facts(grammar, &mut Worker::new(), &text.text, part),
        })
    });
    tagged(scopes::facts_of(&parsed, &text.text, names).0)
}

/// The tree-sitter `SyntaxIndexer`: parsing runs on the injected [`BlockingPool`] (fnd §4.4).
#[derive(Debug, Clone)]
pub struct JavaIndexer<P> {
    grammar: Arc<Grammar>,
    pool: P,
    trees: Arc<Trees>,
}

impl<P> JavaIndexer<P> {
    /// An indexer of `grammar` whose jobs run on `pool`, keeping the last
    /// [`TREE_CACHE_FILES`] trees of at most [`TREE_CACHE_BYTES`] of text for the queries.
    pub fn new(grammar: Arc<Grammar>, pool: P) -> Self {
        Self::with_trees(grammar, pool, TREE_CACHE_FILES, TREE_CACHE_BYTES)
    }

    /// An indexer that keeps at most `files` trees of at most `bytes` of text (`0`: none), for a
    /// daemon whose memory budget asks for other bounds.
    pub fn with_trees(grammar: Arc<Grammar>, pool: P, files: usize, bytes: usize) -> Self {
        Self {
            grammar,
            pool,
            trees: Arc::new(Trees::new(files, bytes)),
        }
    }

    /// Indexes `bytes` on the calling thread: what a pool job runs, for callers that already are
    /// on a thread that may block (composition's benchmark, tests).
    pub fn index_blocking(&self, bytes: &[u8]) -> Result<Indexed, SyntaxIndexError> {
        summarise_on_thread(&self.grammar, bytes).0
    }

    /// [`JavaIndexer::index_blocking`], and what it spent of the file's work budget: the
    /// benchmark reports the headroom.
    pub fn index_blocking_with_work(
        &self,
        bytes: &[u8],
    ) -> (Result<Indexed, SyntaxIndexError>, Work) {
        summarise_on_thread(&self.grammar, bytes)
    }

    /// [`SyntaxIndexer::site_syntax`] on the calling thread: for the benchmark and tests.
    pub fn site_syntax_blocking(&self, text: &str, name: ByteRange) -> Option<SiteSyntax> {
        site_on_thread(&self.grammar, text, name)
    }

    /// The same for each of `names` over one parse of `part`, on the calling thread: of the whole, what keeping
    /// the facts in the summary at index time would cost (`just bench-queries` measures it).
    pub fn sites_syntax_blocking(
        &self,
        text: &str,
        names: &[ByteRange],
        part: &Part,
    ) -> Vec<Option<SiteSyntax>> {
        tagged(WORKER.with(|cell| match cell.try_borrow_mut() {
            Ok(mut slot) => scopes::sites_syntax(
                &self.grammar,
                slot.get_or_insert_with(Worker::new),
                text,
                names,
                part,
            ),
            Err(_) => scopes::sites_syntax(&self.grammar, &mut Worker::new(), text, names, part),
        }))
    }
}

impl<P: BlockingPool> SyntaxIndexer for JavaIndexer<P> {
    fn language(&self) -> Language {
        Language::Java
    }

    fn grammar(&self) -> GrammarId {
        self.grammar.id()
    }

    fn summariser_version(&self) -> RaisedBy {
        SUMMARISER_VERSION
    }

    fn index(
        &self,
        bytes: Vec<u8>,
    ) -> impl Future<Output = Result<Indexed, SyntaxIndexError>> + Send {
        let grammar = Arc::clone(&self.grammar);
        let job = self
            .pool
            .run(move || summarise_on_thread(&grammar, &bytes).0);
        async move { job.await.unwrap_or(Err(SyntaxIndexError::Interrupted)) }
    }

    fn site_syntax(
        &self,
        text: Arc<FileText>,
        name: ByteRange,
        part: Part,
    ) -> impl Future<Output = Option<SiteSyntax>> + Send {
        let grammar = Arc::clone(&self.grammar);
        let trees = Arc::clone(&self.trees);
        let job = self.pool.run(move || {
            sites_kept(&grammar, &trees, &text, &[name], &part)
                .pop()
                .flatten()
        });
        async move { job.await.ok().flatten() }
    }

    fn sites_syntax(
        &self,
        text: Arc<FileText>,
        names: Vec<ByteRange>,
        part: Part,
    ) -> impl Future<Output = Vec<Option<SiteSyntax>>> + Send {
        let grammar = Arc::clone(&self.grammar);
        let trees = Arc::clone(&self.trees);
        let count = names.len();
        let job = self
            .pool
            .run(move || sites_kept(&grammar, &trees, &text, &names, &part));
        async move { job.await.unwrap_or_else(|_| vec![None; count]) }
    }

    fn read_off_runtime<T, F>(&self, job: F) -> impl Future<Output = Option<T>> + Send
    where
        T: Send + 'static,
        F: FnOnce() -> T + Send + 'static,
    {
        let job = self.pool.run(job);
        async move { job.await.ok() }
    }
}

#[cfg(test)]
mod tests {
    use super::SUMMARISER_VERSION;
    use crate::grammar::{ORCHARD_LOCALS, ORCHARD_TAGS};

    /// FNV-1a over a query's lines, without its comments and blank lines.
    fn digest(query: &str) -> u64 {
        query
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with(';'))
            .flat_map(|line| line.bytes().chain(*b"\n"))
            .fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
                (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3)
            })
    }

    #[test]
    fn should_ask_for_a_raise_when_a_query_changes() {
        // given: the queries as they were at the last raise. Those of the switch-back grammar are read by no build.
        let pinned = [
            ("tags.scm", 0x7d28_fc34_3ed0_fcb3_u64),
            ("locals.scm", 0x3ae3_38da_fef4_0b63),
        ];
        // when
        let now = [
            ("tags.scm", digest(ORCHARD_TAGS)),
            ("locals.scm", digest(ORCHARD_LOCALS)),
        ];
        // then
        assert_eq!(
            now,
            pinned,
            "a query changed: what is stored of the same bytes may be another. Raise SUMMARISER_VERSION (now {}) to your \
             card and move the pin; move the pin alone only when no summary can differ, and say why in the commit",
            SUMMARISER_VERSION.as_str()
        );
    }

    #[test]
    fn should_tell_queries_apart_only_when_a_pattern_differs() {
        // given
        let query = "; a comment\n(identifier) @a\n\n(block) @b\n";
        // when
        let same = digest("(identifier) @a\n  ; another\n(block) @b");
        let other = digest("(identifier) @a\n(block) @c");
        let turned = digest("(block) @b\n(identifier) @a");
        // then
        assert_eq!(digest(query), same);
        assert_ne!(digest(query), other);
        assert_ne!(digest(query), turned);
    }
}
