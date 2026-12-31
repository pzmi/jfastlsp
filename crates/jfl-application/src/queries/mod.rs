//! The navigation queries over a pinned generation (IDX-10; plan §2.1, §2.2, §2.7; ADR 0014):
//! definition, hover, document symbols and workspace symbols.
//!
//! **One generation per answer.** Every query reads only the generation its request pinned
//! ([`crate::Answer`]): the summaries in it, and the text of a file only while its bytes are the
//! ones the generation's key names ([`Sources::text`]), since positions in the carrier's encoding
//! and Javadoc come from the text, never from a newer file. A file whose bytes moved on since is
//! left out of the answer, which says so (`ModuleStale`).
//!
//! **Completeness starts from the pin** (the request's own view: `Pending` files, gaps, an
//! unwatched view, pending changes) and each query only adds to it:
//! - `OtherLanguageSources` when files of other JVM languages, which are not indexed (plan §1.4),
//!   can see the target's file and could name it (references and implementations:
//!   [`mentioning_languages`], IDX-34), or see the request's file when its definition is not
//!   proved exact or an AspectJ file can see it (definition and hover:
//!   [`definition_others`]), and for any of them in the view (workspace symbols: they may
//!   declare the symbol) (IDX-16);
//! - `TargetUnresolved` when syntax could not prove the binding (resolution rules: the file's
//!   language's [`crate::resolver::NameResolver`]), `TargetUnconfirmed` when it is bound given a premise about the
//!   build (ADR 0049), `TargetNotIndexed` when every place the name could be declared in the view was
//!   searched and none declares it, `ResultsCapped` when more matched than the answer lists;
//! - `Deadline` (plan §2.7) when the internal deadline passed: the answer holds what was found by
//!   then (pinned by `jfl-lang-java`'s `tests/queries.rs::should_answer_incomplete_with_deadline_when_the_clock_passes_it`);
//! - an answer with no hit is never complete: a definition always exists somewhere, so an empty
//!   one says why (pinned by
//!   `jfl-lang-java`'s `tests/queries.rs::should_say_why_when_a_definition_finds_nothing`).
//!
//! **`exact` only on the allowlist** (`admit`): the cursor on a declaration's own name, which
//! needs no name resolution, and a site the syntax-tree resolver proves ([`NameResolver::prove`](crate::resolver::NameResolver::prove), IDX-10's
//! second slice): the indexer's parse of the request's file ([`Sources::site_syntax`]) places the
//! site on an explicit allowlist of constructs and frames, and the JLS rules it implements bind it
//! to one declaration; javac's recorded bindings check every such answer over the fixture
//! projects (`jfl-composition`'s `tests/definitions/main.rs`). A name the scope rules of the language
//! bind without that proof is answered `possible` (its candidate kept, with the reason the
//! binding is not proved) and incomplete: two adversarial reviews with javac as the oracle found
//! the rules, read from summary ranges and a text scanner, binding wrong declarations, so they
//! rank candidates and prove nothing. Bounded ambiguity (plan §2.2) lists the overloads of the
//! owner the rules found, never a same-name member of another type. A target is named only with
//! its location.

mod accessor_calls;
mod generators;
mod implementations;
mod name_table;
mod others;
mod references;
pub mod snapshot;
mod symbols;

use core::future::Future;
use core::time::Duration;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, PoisonError, Weak};

use jfl_domain::{
    ByteRange, Completeness, DeclKind, Declaration, Envelope, EnvelopeParts, Evidence, FileSummary,
    FileUri, Freshness, Import, IncompleteReason, Language, LineIndex, Location, Modifiers,
    ModuleName, ObjectId, Position, PositionEncoding, PositionError, PossibleHit, Premise, Range,
    Reason, ReferenceSite, RelPath, SymbolId, SyntaxKey, Target, TargetStatus, View, Why,
};

use crate::clock::{WallClock, elapsed};
use crate::languages::Reading;
use crate::library_names::LibraryNames;
use crate::other_names::NamedTarget;
use crate::part::Part;
use crate::resolver::{Accessed, NameResolver, NameResolvers, OfValue, Proof};
use crate::scope_facts::SiteSyntax;
use crate::source_tree::{MTime, OtherSources};
use crate::view_service::{self, Answer, GitObserved, Summary};
use crate::views::{FileSeen, Published};

use name_table::Bases;
use snapshot::{Cursor, FileEntry, Hit, Lookup, Outcome, Snapshot, Unproved};

pub use implementations::{implementations, implementations_listed};
pub use references::{
    CountsReason, ListName, Listed, Missed, ReferenceCounts, ReferencesQuery, references,
    references_listed, references_name,
};
pub use symbols::{
    DocumentSymbol, DocumentSymbols, MAX_QUERY_BYTES, SymbolFilter, SymbolQuery, Symbols,
    WorkspaceSymbol, document_symbols, workspace_symbols,
};

/// The queries' settings; composition chooses them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryConfig {
    /// Definition's and hover's internal deadline (plan §2.7: 300 ms).
    pub definition_budget: Duration,
    /// Workspace symbols' internal deadline (plan §2.7: 2 s).
    pub symbols_budget: Duration,
    /// The most candidates a receiver of unknown type lists.
    pub candidates: usize,
    /// The most workspace symbols listed when the query names no limit.
    pub symbols_limit: usize,
    /// References' internal deadline (plan §2.7: 2 s).
    pub references_budget: Duration,
    /// The most reference sites a references answer lists; past it the answer says
    /// `ResultsCapped`.
    pub references_limit: usize,
    /// How much of the candidates' files one references answer parses for its proofs, in bytes, each file
    /// counted as [`PROOFS_FILE`] bytes more (plan §2.7): the nearest files first, and none begun once it is
    /// spent.
    pub proofs_allowance: usize,
}

/// What a file costs of [`QueryConfig::proofs_allowance`] beside its bytes.
pub const PROOFS_FILE: usize = 4 * 1024;

impl Default for QueryConfig {
    /// Plan §2.7's deadlines, 64 candidates, 100 symbols, 20,000 references and 4 MiB parsed for proofs.
    fn default() -> Self {
        Self {
            definition_budget: Duration::from_millis(300),
            symbols_budget: Duration::from_secs(2),
            candidates: 64,
            symbols_limit: 100,
            references_budget: Duration::from_secs(2),
            references_limit: 20_000,
            proofs_allowance: 4 * 1024 * 1024,
        }
    }
}

/// An internal deadline (plan §2.7): read between units of work, never waited on.
pub trait Deadline: Sync {
    /// Whether it has passed.
    fn passed(&self) -> bool;
}

/// A deadline `budget` after it was made, on a [`WallClock`].
#[derive(Debug)]
pub struct ClockDeadline<'c, C> {
    clock: &'c C,
    start: MTime,
    budget: Duration,
}

impl<'c, C: WallClock> ClockDeadline<'c, C> {
    /// Passes `budget` from now.
    pub fn new(clock: &'c C, budget: Duration) -> Self {
        Self {
            clock,
            start: clock.now(),
            budget,
        }
    }
}

impl<C: WallClock> Deadline for ClockDeadline<'_, C> {
    fn passed(&self) -> bool {
        elapsed(self.start, self.clock.now()) >= self.budget
    }
}

/// A file's text and its line index, read for one key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileText {
    /// The file's language (IDX-17): whose indexer reads scope facts from it.
    pub language: Language,
    /// The text, after a dropped byte-order mark (the offsets of a summary count from there).
    pub text: String,
    /// Its lines.
    pub lines: LineIndex,
}

impl FileText {
    /// `text`, a file in `language`, and its line index; `None` for a text over 4 GiB.
    #[must_use]
    pub fn new(language: Language, text: String) -> Option<Self> {
        let lines = LineIndex::new(&text).ok()?;
        Some(Self {
            language,
            text,
            lines,
        })
    }
}

/// The text of a file of another language, read for one key.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OtherText {
    /// The text, after a dropped byte-order mark.
    pub text: String,
    /// Its lines.
    pub lines: LineIndex,
}

impl OtherText {
    /// `text` and its line index; `None` for a text over 4 GiB.
    #[must_use]
    pub fn new(text: String) -> Option<Self> {
        let lines = LineIndex::new(&text).ok()?;
        Some(Self { text, lines })
    }
}

/// Where the queries read a file's text from.
pub trait Sources: Sync {
    /// The text of `root/path`, only if its bytes are the ones `key` names; `None` otherwise (the
    /// file changed since, or could not be read).
    fn text(
        &self,
        root: &FileUri,
        path: &RelPath,
        key: &SyntaxKey,
    ) -> impl Future<Output = Option<Arc<FileText>>> + Send;

    /// The text of `root/path`, a file read as `reading` for its names, only if its bytes are the ones
    /// `key` names, as [`Sources::text`].
    fn other_text(
        &self,
        root: &FileUri,
        path: &RelPath,
        reading: Reading,
        key: &SyntaxKey,
    ) -> impl Future<Output = Option<OtherText>> + Send;

    /// The syntax tree's facts about the reference site named at `name` of `text` (the request's
    /// file, as [`Sources::text`] read it): what [`crate::SyntaxIndexer::site_syntax`] gives.
    /// `None` proves nothing, so every resolved name stays `possible`. `part` is what [`Part::of`] gives for it.
    fn site_syntax(
        &self,
        _text: &Arc<FileText>,
        _name: ByteRange,
        _part: Part,
    ) -> impl Future<Output = Option<SiteSyntax>> + Send {
        core::future::ready(None)
    }

    /// [`Sources::site_syntax`] for each of `names` of `text`, in their order, over one parse:
    /// what [`crate::SyntaxIndexer::sites_syntax`] gives. `None` proves nothing.
    fn sites_syntax(
        &self,
        _text: &Arc<FileText>,
        names: Vec<ByteRange>,
        _part: Part,
    ) -> impl Future<Output = Vec<Option<SiteSyntax>>> + Send {
        core::future::ready(vec![None; names.len()])
    }
}

/// A pinned request as the queries read it: the answer, and what the caller knows beside it.
#[derive(Debug, Clone, Copy)]
pub struct Pinned<'a> {
    /// The pinned request.
    pub answer: &'a Answer,
    /// The view's `HEAD` commit, as the caller resolved it (`None` on an unborn branch).
    pub head: Option<ObjectId>,
    /// How current the view was.
    pub freshness: Freshness,
}

impl Pinned<'_> {
    fn view(&self) -> View {
        View {
            worktree: self.answer.view.clone(),
            head: self.head,
            generation: self.answer.generation.generation,
        }
    }
}

/// Why a query gave no answer at all. Anything it could still answer around is an incomplete
/// answer instead.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum QueryError {
    /// No name is at the position (`jfl` exits 1, plan §2.4).
    #[error("no symbol at the position")]
    NoSymbol,
    /// The position is not in the file (plan §2.3: refused, never clamped).
    #[error("position refused: {0}")]
    Position(#[from] PositionError),
    /// The request's file is not in the pinned generation: deleted, or of a language not indexed.
    #[error("the file is not in the pinned generation")]
    NotInGeneration,
    /// The request's file changed between the pin and the read: ask again with a new request.
    #[error("the file changed after the request pinned it")]
    Changed,
}

/// What a definition found, before it is an envelope: shared with hover.
struct Found {
    envelope: Envelope,
    /// The hovered name's range in the request's file.
    range: Option<Range>,
    /// The declarations hover describes: the exact one, a proved owner's overloads, or what a generated member is made from.
    described: Vec<HoverDeclaration>,
}

/// The generation a request pinned.
type Pinnable = Published<FileSeen, GitObserved, Summary>;

/// A view's last queried generation (held weakly: the cache keeps no generation alive) and its
/// snapshot.
type Cached = (Weak<Pinnable>, Arc<Snapshot>);

/// Each view's last queried generation and its [`Snapshot`]: the name tables are made once per
/// generation (by the first query after a publish), not once per query, and over tables that the views of
/// nearly the same files share ([`name_table`]): only the files that differ from those are read, so an edit or
/// another worktree costs its own files, not the view. Held by the daemon beside the view service; a generation
/// no request holds any more is let go with the next one's snapshot.
///
/// The cache holds the languages' resolvers too ([`NameResolvers`]): the tables are built with
/// what each file's language decides about it, and every query resolves through them, so no
/// query's signature names a language.
///
/// Pinned by: `jfl-lang-java`'s `tests/queries.rs::should_build_the_name_tables_once_when_a_generation_is_queried_again`
/// and `jfl-lang-java`'s `tests/queries.rs::should_answer_as_a_fresh_cache_when_the_tables_are_made_from_the_previous_generation`.
#[derive(Debug)]
pub struct QueryCache {
    resolvers: Arc<dyn NameResolvers>,
    views: Mutex<BTreeMap<FileUri, Cached>>,
    /// What the views' tables are over, shared by those of nearly the same files.
    bases: Bases,
    libraries: Mutex<Arc<LibraryNames>>,
    builds: AtomicUsize,
    updates: AtomicUsize,
}

impl QueryCache {
    /// An empty cache whose queries resolve names with `resolvers`.
    #[must_use]
    pub fn new(resolvers: Arc<dyn NameResolvers>) -> Self {
        Self {
            resolvers,
            views: Mutex::default(),
            bases: Bases::default(),
            libraries: Mutex::default(),
            builds: AtomicUsize::new(0),
            updates: AtomicUsize::new(0),
        }
    }

    /// The resolvers its queries use.
    #[must_use]
    pub fn resolvers(&self) -> &Arc<dyn NameResolvers> {
        &self.resolvers
    }

    /// What the cached JARs say, for the definitions asked from now on: one table for every view.
    /// Gives back the one before.
    pub fn set_libraries(&self, names: Arc<LibraryNames>) -> Arc<LibraryNames> {
        let mut held = self
            .libraries
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        std::mem::replace(&mut *held, names)
    }

    /// What was last [set](QueryCache::set_libraries); empty before.
    #[must_use]
    pub fn libraries(&self) -> Arc<LibraryNames> {
        let held = self.libraries.lock();
        Arc::clone(&held.unwrap_or_else(PoisonError::into_inner))
    }

    /// How many snapshots it made, over a base that was there or a new one.
    #[must_use]
    pub fn builds(&self) -> usize {
        self.builds.load(Ordering::Relaxed)
    }

    /// How many of [`QueryCache::builds`] are over a base that was there: the view's own before, or another view's.
    #[must_use]
    pub fn updates(&self) -> usize {
        self.updates.load(Ordering::Relaxed)
    }

    /// How many views it holds a snapshot of.
    #[must_use]
    pub fn views(&self) -> usize {
        self.views
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .len()
    }

    /// Lets go of what it holds for the view of `root`, which is closed: its snapshot, and the
    /// summaries that holds.
    ///
    /// Pinned by: `jfl-lang-java`'s `tests/queries.rs::should_free_a_view_s_summaries_when_it_is_forgotten`.
    pub fn forget(&self, root: &FileUri) {
        let gone = self
            .views
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(root);
        drop(gone);
    }

    /// The snapshot of `answer`'s pinned generation; `None` when `deadline` passed while the
    /// files of a view that had none before were gathered. A view that had one reads no deadline: it costs the walk over its
    /// files and those that differ from its base, and a base of its own, once it needs one, is the same uninterruptible
    /// build that a fresh cache makes once its files are gathered. `None` too for more files or names than the tables can
    /// count.
    ///
    /// The tables say of the source sets what the build says for `answer`: another answer still working on them would see
    /// that change, so then it gets a snapshot of its own.
    fn snapshot<D: Deadline>(&self, answer: &Answer, deadline: &D) -> Option<Arc<Snapshot>> {
        let generation = Arc::downgrade(&answer.generation);
        let previous = {
            let mut views = self.views.lock().unwrap_or_else(PoisonError::into_inner);
            let mut previous = views.remove(&answer.view);
            if let Some((held, snapshot)) = &mut previous
                && held.ptr_eq(&generation)
            {
                let same = answer.source_sets.is_none() && !snapshot.has_source_sets();
                let alone = if same { None } else { Arc::get_mut(snapshot) };
                if same || alone.is_some() {
                    if let Some(tables) = alone {
                        tables.set_source_sets(answer.source_sets.clone());
                    }
                    snapshot.set_libraries(self.libraries());
                    let snapshot = Arc::clone(snapshot);
                    views.extend(previous.map(|kept| (answer.view.clone(), kept)));
                    return Some(snapshot);
                }
            }
            previous
        };
        // The base alone is held on to: the rest of the previous snapshot is freed before this one is made.
        let held = previous.map(|(_, snapshot)| Arc::clone(snapshot.base()));
        let indexed =
            answer
                .generation
                .index
                .iter()
                .filter_map(|(path, entry)| match &entry.summary {
                    Some(Summary::Indexed { key, summary }) => Some((path, key, summary)),
                    _ => None,
                });
        let files = Self::files(
            indexed,
            held.is_none().then_some(deadline),
            answer.generation.index.len(),
        )?;
        let facts = |summary: &FileSummary| self.resolvers.facts(summary);
        let (snapshot, found) = Snapshot::over(&self.bases, held.as_ref(), files, &facts).ok()?;
        let mut snapshot = snapshot
            .with_others(answer.other_sources(), self.resolvers.generators())
            .with_settings(answer.settings());
        snapshot.set_source_sets(answer.source_sets.clone());
        let snapshot = Arc::new(snapshot);
        snapshot.set_libraries(self.libraries());
        self.builds.fetch_add(1, Ordering::Relaxed);
        if found {
            self.updates.fetch_add(1, Ordering::Relaxed);
        }
        self.views
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(answer.view.clone(), (generation, Arc::clone(&snapshot)));
        Some(snapshot)
    }

    /// The files of `indexed`, `most` at most; `None` once `deadline` passes (read every 1,024 files).
    fn files<'e, D: Deadline>(
        indexed: impl Iterator<Item = (&'e RelPath, &'e SyntaxKey, &'e Arc<FileSummary>)>,
        deadline: Option<&D>,
        most: usize,
    ) -> Option<Vec<FileEntry>> {
        // At its size from the start: a grown one would keep its room for as long as the snapshot lives.
        let mut files = Vec::with_capacity(most);
        for (i, (path, key, summary)) in indexed.enumerate() {
            if i % 1024 == 1023 && deadline.is_some_and(Deadline::passed) {
                return None;
            }
            files.push(FileEntry {
                path: path.clone(),
                key: *key,
                summary: Arc::clone(summary),
            });
        }
        Some(files)
    }
}

/// `completeness`, withdrawn when a file of the view had a syntax error: the parser's error
/// recovery may have lost its declarations and sites, which every answer of the queries reads
/// (before M3 the view is the target's one module).
///
/// Pinned by: `jfl-composition`'s `tests/definitions/references.rs::should_say_syntax_errors_when_a_file_of_the_view_does_not_parse`.
fn syntax_errors(completeness: Completeness, snapshot: &Snapshot) -> Completeness {
    match snapshot.syntax_error_files() {
        0 => completeness,
        files => completeness.and(IncompleteReason::SyntaxErrors { files }),
    }
}

/// `completeness` of a list, withdrawn when a tool may change classes of the view while they are compiled
/// ([`Snapshot::is_altered`]): a class may then have a supertype that no file shows, and a member may be used where its name is
/// not written.
///
/// Pinned by: `jfl-composition`'s `tests/definitions/class_tools.rs`.
fn class_tools(completeness: Completeness, snapshot: &Snapshot) -> Completeness {
    match snapshot.altered_files() {
        0 => completeness,
        files => completeness.and(IncompleteReason::ClassesMayBeChanged { files }),
    }
}

/// `completeness`, withdrawn when files of other JVM languages (Kotlin, Groovy, Scala, …), which
/// the syntax index does not read (plan §1.4), can see `path`: the request's file for a
/// definition not proved exact ([`definition_others`]: one of them may declare what its name
/// binds to), the target's for references (one of them may use it). Build scripts and `buildSrc`'s sources count only for a path in build
/// logic ([`OtherSources::seen_from`]).
///
/// Pinned by: `jfl-lang-java`'s `tests/queries.rs::should_answer_incomplete_when_a_kotlin_file_of_the_view_may_use_the_target`
/// and `jfl-composition`'s `tests/definitions/references.rs::should_count_build_scripts_and_build_src_only_for_build_logic_when_a_view_has_them`.
fn other_languages(
    completeness: Completeness,
    others: &OtherSources,
    path: &RelPath,
) -> Completeness {
    with_others(completeness, others.seen_from(path))
}

fn with_others(completeness: Completeness, files: u32) -> Completeness {
    match files {
        0 => completeness,
        files => completeness.and(IncompleteReason::OtherLanguageSources { files }),
    }
}

/// The declaration `d` of `summary`, as a file of another language could name it.
fn named_target<'a>(summary: &'a FileSummary, d: &Declaration) -> NamedTarget<'a> {
    NamedTarget {
        name: summary.str(d.name),
        kind: d.kind,
        private: d.modifiers.contains(Modifiers::PRIVATE),
    }
}

/// [`other_languages`] for a definition or hover from `path`, whose outcome is `proved` exact or
/// not. A proved binding needs no file of another language to hold: the prover binds only
/// through the file's own and enclosing types, supertypes resolved from them, single-type
/// imports, a single static import of a member (its owner a type of the view) or a type of the package beside the
/// file (none, when a file of another language beside it may declare the name), and a supertype outside the
/// index ends the proof; no import is proved whose type a Kotlin, Groovy, Scala, … file is seen to declare
/// too, in the directory such a type is a duplicate class, and none of them adds a member
/// to a Java class (Kotlin's extension functions compile to static methods of another class).
/// AspectJ does (inter-type declarations, `declare parents`), so an aspect that can see `path`
/// withdraws `complete` from a proved binding too; every outcome that is not proved withdraws it
/// for every file that can see `path` (a type of another language in the package may be the one
/// meant).
///
/// Pinned by: `jfl-lang-java`'s `tests/queries.rs::should_keep_a_proved_definition_complete_when_only_kotlin_can_see_it`
/// and `jfl-lang-java`'s `tests/queries.rs::should_withdraw_complete_from_a_proved_definition_when_an_aspect_can_see_it`.
fn definition_others(
    completeness: Completeness,
    others: &OtherSources,
    path: &RelPath,
    proved: bool,
) -> Completeness {
    if !proved {
        return other_languages(completeness, others, path);
    }
    match others.aspects_seen_from(path) {
        0 => completeness,
        _ => other_languages(completeness, others, path),
    }
}

/// The most names of a member that are asked for at once in a file with a syntax error: the deadline is read between, and each time the member's
/// variables are read anew.
const NAMES_AT_ONCE: usize = 256;

/// What came of asking for the facts of a name.
#[derive(Debug, Clone, PartialEq)]
enum Facts {
    /// They were read; `None` where the text gives none.
    Read(Option<SiteSyntax>),
    /// The deadline passed before.
    Late,
}

/// The facts of each of `names` of `text`, whose summary is `summary`, over one parse of the part that holds them. In a file with a syntax
/// error each member has a part of its own, so that the one with the error takes the facts of its own names alone; its names are asked for
/// together, for what a walk reads of the member it reads once for all of them. There `deadline` is read before each.
///
/// Pinned by: `queries::tests::should_ask_once_for_a_member_when_a_broken_file_has_many_names_in_it` and
/// `should_ask_for_no_more_members_when_the_deadline_has_passed`.
async fn facts_of<S: Sources, D: Deadline>(
    sources: &S,
    summary: &FileSummary,
    text: &Arc<FileText>,
    names: Vec<ByteRange>,
    deadline: &D,
) -> Vec<Facts> {
    if let Some(part) = Part::of(summary, &text.text, &names) {
        let facts = sources.sites_syntax(text, names, part).await;
        return facts.into_iter().map(Facts::Read).collect();
    }
    let mut facts = vec![Facts::Read(None); names.len()];
    for (part, places) in Part::of_members(summary, &text.text, &names) {
        for places in places.chunks(NAMES_AT_ONCE) {
            let late = deadline.passed();
            let read = if late {
                Vec::new()
            } else {
                let of = |&at: &usize| names.get(at).copied();
                let names = places.iter().filter_map(of).collect();
                sources.sites_syntax(text, names, part.clone()).await
            };
            let mut read = read.into_iter();
            for &at in places {
                if let Some(slot) = facts.get_mut(at) {
                    *slot = if late {
                        Facts::Late
                    } else {
                        Facts::Read(read.next().flatten())
                    };
                }
            }
        }
    }
    facts
}

/// The facts of `name`, as [`facts_of`] has them.
async fn fact_of<S: Sources>(
    sources: &S,
    summary: &FileSummary,
    text: &Arc<FileText>,
    name: ByteRange,
) -> Option<SiteSyntax> {
    let part = Part::of(summary, &text.text, &[name])
        .or_else(|| Part::of_member(summary, &text.text, name))?;
    sources.site_syntax(text, name, part).await
}

/// The location of `range` in a file's text, in `encoding`.
fn convert(text: &FileText, range: ByteRange, encoding: PositionEncoding) -> Option<Range> {
    text.lines.range(range, encoding).ok()
}

/// How many files' text a query reads at once: each read is a hand-off to the ports' pool.
const READS_IN_FLIGHT: usize = 16;

/// Reads the text of each of `wanted` (an index, its path, its key), [`READS_IN_FLIGHT`] at a
/// time; once `deadline` passes, the rest are skipped. The texts read, how many files had moved
/// on since their key, and whether the deadline cut the reads.
async fn read_texts<'w, S: Sources, D: Deadline>(
    root: &FileUri,
    wanted: Vec<(usize, &'w RelPath, &'w SyntaxKey)>,
    sources: &S,
    deadline: &D,
) -> (BTreeMap<usize, Arc<FileText>>, u32, bool) {
    let read = view_service::bounded(READS_IN_FLIGHT, wanted, |(at, path, key)| async move {
        if deadline.passed() {
            return (at, None);
        }
        (at, Some(sources.text(root, path, key).await))
    })
    .await;
    let mut out = BTreeMap::new();
    let mut stale = 0_u32;
    let mut cut = false;
    for (at, text) in read {
        match text {
            None => cut = true,
            Some(None) => stale = stale.saturating_add(1),
            Some(Some(text)) => {
                out.insert(at, text);
            }
        }
    }
    (out, stale, cut)
}

/// Reads the text of every file among `hits` but the request's own (`known`).
async fn texts<S: Sources, D: Deadline>(
    root: &FileUri,
    snapshot: &Snapshot,
    hits: &[Hit],
    known: (u32, &Arc<FileText>),
    sources: &S,
    deadline: &D,
) -> (BTreeMap<u32, Arc<FileText>>, u32, bool) {
    let mut files: Vec<u32> = hits
        .iter()
        .map(|h| h.file)
        .filter(|&f| f != known.0)
        .collect();
    files.sort_unstable();
    files.dedup();
    let wanted = files
        .iter()
        .filter_map(|&file| {
            let f = snapshot.file(file)?;
            Some((usize::try_from(file).ok()?, &f.path, &f.key))
        })
        .collect();
    let (read, stale, cut) = read_texts(root, wanted, sources, deadline).await;
    let mut out: BTreeMap<u32, Arc<FileText>> = read
        .into_iter()
        .filter_map(|(at, text)| Some((u32::try_from(at).ok()?, text)))
        .collect();
    out.insert(known.0, Arc::clone(known.1));
    (out, stale, cut)
}

/// `jfl def` (plan §2.2): the declaration the name at `position` of the request's file binds to.
///
/// Pinned by `jfl-lang-java`'s `tests/queries.rs`.
pub async fn definition<S: Sources, D: Deadline>(
    pinned: &Pinned<'_>,
    sources: &S,
    position: Position,
    encoding: PositionEncoding,
    config: &QueryConfig,
    deadline: &D,
    cache: &QueryCache,
) -> Result<Envelope, QueryError> {
    Ok(
        define(pinned, sources, position, encoding, config, deadline, cache)
            .await?
            .envelope,
    )
}

/// What the name at a position binds to, before an envelope is made of it: shared by definition,
/// hover and references.
#[derive(Debug, Clone)]
struct Bound {
    /// The languages' resolvers, the query cache's.
    resolvers: Arc<dyn NameResolvers>,
    snapshot: Arc<Snapshot>,
    /// The request's file in the snapshot.
    request_file: u32,
    /// Its text, read for the pinned key.
    own: Arc<FileText>,
    cursor: Cursor,
    /// The hovered name's range in the request's file.
    hovered: Option<Range>,
    /// What it binds to, as [`admit`] lets it through.
    outcome: Outcome,
    /// What about the build its proof has from the build's model ([`Evidence::Model`]).
    by_model: Option<Premise>,
    /// Where nothing is proved, what the generated member that the site calls is made from. Definition and hover alone lead
    /// there: it is no declaration of the name, so nothing that lists the name's uses asks for it.
    accessed: Option<Accessed>,
    /// Whether what the outcome offers cannot be meant ([`NameResolver::may_fit`](crate::resolver::NameResolver::may_fit)).
    /// Definition and hover alone withhold it, for the same reason.
    misfit: bool,
    /// What is offered in the outcome's place where nothing is proved, and why: the members that a static import names
    /// ([`imported_members`]), or those of the type of the value before the name ([`of_value`]). Definition and hover alone
    /// offer it.
    offered: Option<(Vec<Hit>, Why)>,
}

impl Bound {
    /// The declaration that the name is bound to given a premise about the build, and the premise (ADR 0049). A list of
    /// what uses or implements it is of that one: the likely target, so nothing in it is `exact` and it is never whole.
    ///
    /// Pinned by: `jfl-composition`'s
    /// `tests/definitions/layout.rs::should_prove_nothing_of_a_list_when_the_layout_alone_names_its_target`.
    fn unconfirmed(&self) -> Option<(Hit, Premise)> {
        match (self.cursor, &self.outcome) {
            (Cursor::Site(_), Outcome::Unproved(hits, Unproved::Unconfirmed(premise))) => {
                Some((*hits.first()?, *premise))
            }
            _ => None,
        }
    }

    /// `completeness` for such a list, and for one whose target is known by the build's model.
    fn of_a_list(&self, completeness: Completeness) -> Completeness {
        match (self.unconfirmed(), self.by_model) {
            (Some((_, premise)), _) => {
                completeness.and(IncompleteReason::TargetUnconfirmed(premise))
            }
            (None, by_model) => known_by(completeness, by_model),
        }
    }
}

/// `completeness` of an answer whose target is known by what the build's model says, if it is: `complete` rests on no model.
///
/// Pinned by: `jfl-composition`'s `tests/definitions/source_sets.rs`.
fn known_by(completeness: Completeness, by_model: Option<Premise>) -> Completeness {
    match by_model {
        Some(premise) => completeness.and(IncompleteReason::TargetByModel(premise)),
        None => completeness,
    }
}

/// [`bind`]'s answer: the binding, or no binding, how complete that is and why, with the hovered range
/// when one was found.
enum Bind {
    Bound(Bound),
    Early(Completeness, Option<Range>, Unbound),
}

/// Why the name at a position was not bound: nothing at all was looked for, so an empty list made of it
/// says nothing (LSP-09).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unbound {
    /// The deadline passed first.
    Deadline,
    /// The request's file is not read yet.
    Unread,
    /// The request's file cannot be indexed: not UTF-8, too large, unreadable.
    NotIndexable,
    /// The request's file is in a language no resolver is wired for.
    NoResolver,
}

/// Binds the name at `position` of the request's file over the pinned generation.
async fn bind<S: Sources, D: Deadline>(
    pinned: &Pinned<'_>,
    sources: &S,
    position: Position,
    encoding: PositionEncoding,
    config: &QueryConfig,
    deadline: &D,
    cache: &QueryCache,
) -> Result<Bind, QueryError> {
    let answer = pinned.answer;
    let completeness = answer.completeness.clone();
    let entry = answer
        .generation
        .index
        .get(&answer.path)
        .ok_or(QueryError::NotInGeneration)?;
    let (key, summary) = match &entry.summary {
        Some(Summary::Indexed { key, summary }) => (key, summary),
        Some(Summary::Absent | Summary::Other { .. } | Summary::Settings(_)) => {
            return Err(QueryError::NotInGeneration);
        }
        // Not read yet, or not indexable: nothing proves what is at the position.
        gap @ (Some(Summary::Gap | Summary::Pending) | None) => {
            return Ok(Bind::Early(
                completeness.and(IncompleteReason::TargetUnresolved),
                None,
                match gap {
                    Some(Summary::Gap) => Unbound::NotIndexable,
                    _ => Unbound::Unread,
                },
            ));
        }
    };
    let own = sources
        .text(&answer.view, &answer.path, key)
        .await
        .ok_or(QueryError::Changed)?;
    let offset = own.lines.offset(position, encoding)?;
    let cursor = snapshot::cursor(summary, offset.get()).ok_or(QueryError::NoSymbol)?;
    let hovered = match cursor {
        Cursor::Declaration(id) => summary.declaration(id).map(|d| d.name_range),
        Cursor::Site(site) => Some(site.range),
    }
    .and_then(|r| convert(&own, r, encoding));
    // The request's file's language resolves its names; a language with none wired proves and
    // ranks nothing (composition wires one for every indexed language).
    let Some(rules) = cache.resolvers.resolver(own.language) else {
        return Ok(Bind::Early(
            completeness.and(IncompleteReason::TargetUnresolved),
            hovered,
            Unbound::NoResolver,
        ));
    };
    let late = |completeness: Completeness| {
        Ok(Bind::Early(
            completeness.deadline(),
            hovered,
            Unbound::Deadline,
        ))
    };
    let Some(snapshot) = cache.snapshot(answer, deadline) else {
        return late(completeness);
    };
    let request_file = snapshot
        .file_at(&answer.path)
        .ok_or(QueryError::NotInGeneration)?;
    let lookup = Lookup::new(&snapshot, Some(deadline));
    // The syntax tree around a site, read only while the deadline allows (its parse is bounded
    // by the indexer's work budget, not by the deadline) and only for a site the allowlist could
    // prove: the parse is most of a definition's time. The tables are asked with a budget of their own.
    let may_prove = |site: &ReferenceSite| {
        let lookup = Lookup::new(&snapshot, Some(deadline));
        let sites = std::slice::from_ref(site);
        let provable = provable(rules, &lookup, request_file, sites, &own.text, None);
        provable.contains(&true) && !lookup.cut()
    };
    let syntax = match cursor {
        Cursor::Site(site) if !deadline.passed() && may_prove(&site) => {
            fact_of(sources, summary, &own, site.range).await
        }
        _ => None,
    };
    let (outcome, proved) = match cursor {
        Cursor::Declaration(decl) => (
            Outcome::Exact(Hit {
                file: request_file,
                decl,
            }),
            None,
        ),
        Cursor::Site(site) => (
            resolve(
                rules,
                &lookup,
                (request_file, &own.text),
                &site,
                config.candidates,
            ),
            syntax
                .as_ref()
                .and_then(|syntax| prove(rules, &lookup, request_file, &site, syntax)),
        ),
    };
    let accessed = match (cursor, &syntax, proved) {
        (Cursor::Site(site), Some(syntax), None) => {
            accessed(rules, &lookup, request_file, &site, syntax)
        }
        _ => None,
    };
    let offered = match (cursor, proved, &accessed) {
        (Cursor::Site(site), None, None) => match (&outcome, &syntax) {
            (Outcome::Receiver { .. }, Some(syntax)) => {
                let (libraries, at) = (cache.libraries(), (request_file, own.text.as_str()));
                of_value(rules, &lookup, &libraries, at, &site, syntax)
            }
            _ => imported_members(summary, &site, &outcome),
        },
        _ => None,
    };
    let misfit = match cursor {
        Cursor::Site(site) => {
            let (libraries, at) = (cache.libraries(), (request_file, own.text.as_str()));
            !rules.may_fit(&lookup, &libraries, at, &site, &outcome)
        }
        Cursor::Declaration(_) => false,
    };
    if lookup.cut() {
        // Every lookup after the deadline answered "outside": the outcome is no answer.
        return late(completeness);
    }
    let outcome = admit(&snapshot, request_file, cursor, outcome, proved);
    let by_model = match (cursor, &outcome, proved.map(|proof| proof.evidence)) {
        (Cursor::Site(_), Outcome::Exact(_), Some(Evidence::Model(premise))) => Some(premise),
        _ => None,
    };
    Ok(Bind::Bound(Bound {
        resolvers: Arc::clone(&cache.resolvers),
        snapshot,
        request_file,
        own,
        cursor,
        hovered,
        outcome,
        by_model,
        accessed,
        misfit,
        offered,
    }))
}

/// The shared core of definition and hover.
async fn define<S: Sources, D: Deadline>(
    pinned: &Pinned<'_>,
    sources: &S,
    position: Position,
    encoding: PositionEncoding,
    config: &QueryConfig,
    deadline: &D,
    cache: &QueryCache,
) -> Result<Found, QueryError> {
    let bound = bind(pinned, sources, position, encoding, config, deadline, cache).await?;
    Ok(found(pinned, sources, encoding, config, deadline, bound).await)
}

/// The definition's envelope of what [`bind`] found.
async fn found<S: Sources, D: Deadline>(
    pinned: &Pinned<'_>,
    sources: &S,
    encoding: PositionEncoding,
    config: &QueryConfig,
    deadline: &D,
    bound: Bind,
) -> Found {
    let answer = pinned.answer;
    let parts = |completeness: Completeness| EnvelopeParts {
        view: pinned.view(),
        target: None,
        exact: Vec::new(),
        possible: Vec::new(),
        completeness,
        freshness: pinned.freshness,
        position_encoding: encoding,
    };
    let Bound {
        resolvers,
        snapshot,
        request_file,
        own,
        cursor: _,
        hovered,
        outcome,
        by_model,
        accessed,
        misfit,
        offered,
    } = match bound {
        Bind::Bound(bound) => bound,
        Bind::Early(completeness, range, _) => {
            return Found {
                envelope: Envelope::new(parts(completeness)),
                range,
                described: Vec::new(),
            };
        }
    };
    // What cannot be meant is not offered: the use is of a member that a type outside the index holds, so nothing is
    // known of it. A proof stands, and what the resolver binds given the build: no such type is in its way.
    let outcome = match outcome {
        Outcome::Unproved(_, Unproved::Unconfirmed(_)) => outcome,
        Outcome::Unproved(..) if misfit => Outcome::Unknown,
        other => other,
    };
    let mut completeness = syntax_errors(answer.completeness.clone(), &snapshot);
    completeness = known_by(completeness, by_model);
    // A proved binding keeps `complete` beside other languages' files, but not beside an aspect's
    // (`definition_others`).
    completeness = definition_others(
        completeness,
        snapshot.others(),
        &answer.path,
        matches!(outcome, Outcome::Exact(_)),
    );
    // What the outcome lists, and how it is read.
    let mut target: Option<(Hit, TargetStatus)> = None;
    let mut exact: Vec<Hit> = Vec::new();
    let mut possible: Vec<(Hit, Why)> = Vec::new();
    let mut described: Vec<Hit> = Vec::new();
    match (outcome, accessed) {
        _ if let Some((hits, why)) = &offered => {
            possible.extend(hits.iter().map(|h| (*h, why.clone())));
            completeness = completeness.and(IncompleteReason::TargetUnresolved);
        }
        // In place of what only shares the name.
        (_, Some(led)) => {
            let field = led.field;
            let how = how_led(&snapshot, led);
            possible.push((field, Why::with_detail(Reason::GeneratedMember, &how)));
            described.push(field);
            completeness = completeness.and(IncompleteReason::TargetUnresolved);
        }
        (Outcome::Exact(hit), None) => {
            target = Some((hit, TargetStatus::Exact));
            exact.push(hit);
            described.push(hit);
        }
        (
            Outcome::Overloads {
                all,
                applicable,
                outside,
            },
            None,
        ) => {
            let overloads = u32::try_from(all.len()).unwrap_or(u32::MAX);
            if let Some(&first) = applicable.first().or_else(|| all.first()) {
                target = Some((first, TargetStatus::Ambiguous { overloads }));
            }
            let why = if outside {
                Why::with_detail(
                    Reason::OverloadNotProved,
                    Reason::SupertypeNotIndexed.text(),
                )
            } else {
                Why::new(Reason::OverloadNotProved)
            };
            possible.extend(all.iter().map(|&h| (h, why.clone())));
            described.extend(all);
            if outside {
                completeness = completeness.and(IncompleteReason::TargetUnresolved);
            }
        }
        (Outcome::Unproved(hits, unproved), None) => {
            let why = match unproved {
                Unproved::Supertype => Why::new(Reason::SupertypeNotIndexed),
                Unproved::Import => Why::with_detail(Reason::ImportUnresolved, "on-demand import"),
                Unproved::Ambiguous => {
                    Why::with_detail(Reason::NameAndArity, "declared more than once")
                }
                Unproved::Local => Why::with_detail(
                    Reason::NameAndArity,
                    "a type variable, local class or local variable may be meant",
                ),
                Unproved::SamePackage => Why::with_detail(
                    Reason::NameAndArity,
                    "same package: source sets and generated sources are not known yet",
                ),
                Unproved::ScopeRules => Why::with_detail(
                    Reason::NameAndArity,
                    "bound by scope rules read from syntax, not proved",
                ),
                Unproved::Overloads => Why::with_detail(
                    Reason::OverloadNotProved,
                    "owner bound by scope rules read from syntax, not proved",
                ),
                Unproved::Unconfirmed(premise) => {
                    described.extend(&hits);
                    premise.why()
                }
            };
            possible.extend(hits.into_iter().map(|h| (h, why.clone())));
            completeness = completeness.and(match unproved {
                Unproved::Unconfirmed(premise) => IncompleteReason::TargetUnconfirmed(premise),
                _ => IncompleteReason::TargetUnresolved,
            });
        }
        (
            Outcome::Receiver {
                hits,
                capped,
                method_ref,
            },
            None,
        ) => {
            let why = if method_ref {
                Why::new(Reason::MethodReference)
            } else {
                Why::new(Reason::ReceiverTypeUnknown)
            };
            possible.extend(hits.into_iter().map(|h| (h, why.clone())));
            completeness = completeness.and(IncompleteReason::TargetUnresolved);
            if capped {
                completeness = completeness.and(IncompleteReason::ResultsCapped {
                    limit: u32::try_from(config.candidates).unwrap_or(u32::MAX),
                });
            }
        }
        (Outcome::Outside, None) => {
            completeness = completeness.and(IncompleteReason::TargetNotIndexed);
        }
        (Outcome::Unknown, None) => {
            completeness = completeness.and(IncompleteReason::TargetUnresolved);
        }
    }
    let mut all_hits: Vec<Hit> = exact.clone();
    all_hits.extend(possible.iter().map(|(h, _)| *h));
    let (read, stale, cut) = texts(
        &answer.view,
        &snapshot,
        &all_hits,
        (request_file, &own),
        sources,
        deadline,
    )
    .await;
    if cut {
        completeness = completeness.deadline();
    }
    if stale > 0 {
        completeness = completeness.and(IncompleteReason::ModuleStale {
            module: ModuleName::worktree(),
            stale,
        });
    }
    let locate = |hit: Hit| -> Option<Location> {
        let f = snapshot.file(hit.file)?;
        let text = read.get(&hit.file)?;
        let d = snapshot.decl(hit)?;
        Some(Location {
            uri: answer.view.join(&f.path).ok()?,
            range: convert(text, d.name_range, encoding)?,
        })
    };
    let exact: Vec<Location> = exact.into_iter().filter_map(locate).collect();
    let possible: Vec<PossibleHit> = possible
        .into_iter()
        .filter_map(|(h, why)| {
            Some(PossibleHit {
                location: locate(h)?,
                why,
                proximity: None,
            })
        })
        .collect();
    // A target is named only with its location: a stale file or a cut read leaves it out.
    let target = target.and_then(|(hit, status)| {
        locate(hit)?;
        let symbol: SymbolId = snapshot.file(hit.file)?.summary.symbol_id(hit.decl).ok()?;
        Some(Target { symbol, status })
    });
    if exact.is_empty() && possible.is_empty() && completeness.is_complete() {
        // A definition always exists somewhere: an empty answer is never complete.
        completeness = completeness.and(IncompleteReason::TargetUnresolved);
    }
    let described = describe(&*resolvers, &snapshot, &described, &read);
    Found {
        envelope: Envelope::new(EnvelopeParts {
            target,
            exact,
            possible,
            ..parts(completeness)
        }),
        range: hovered,
        described,
    }
}

/// **The allowlist of `exact`: the one place a definition may say `exact`.** A site is `exact`
/// only when its binding needs no name resolution, or when the syntax-tree resolver proved it:
///
/// - the cursor on a declaration's own name ([`Cursor::Declaration`]);
/// - a site whose construct and every node around it are on the resolver's allowlist and whose
///   binding follows from the JLS rules it implements (`proved`, from
///   [`crate::resolver::NameResolver::prove`]; Java's constructs are listed in one place,
///   `jfl-lang-java`'s `resolve/prove.rs`), by the language's rules alone. A binding that rests on a premise about
///   the build is `possible`, and likely, until the build's model confirms it ([`Snapshot::unconfirmed`], ADR 0049).
///
/// Everything the scope rules of [`crate::resolver::NameResolver::resolve_site`] bind without that proof is admitted only as
/// `possible` (its candidates kept, the owner of overloads no longer claimed): the rules read
/// Java's structure from summary ranges and a text scanner, and two adversarial reviews found
/// false `exact`s there (anonymous classes behind nested arguments, comments before keys and
/// labels, class headers resolved in the body's scope, member types against a type's own name,
/// annotations before type parameters).
///
/// A proof is trusted, not re-derived: the queries cannot check a language's rules, so `exact`
/// is as sound as its resolver's `prove` (`crate::resolver`'s documentation names what checks
/// each trusted method). What they can check they do: a proof of a declaration that is not in
/// the tables, or that declares another name than the site's, is dropped, and the site is
/// admitted as if nothing proved it.
///
/// Pinned by: `jfl-lang-java`'s `tests/queries.rs::should_answer_exact_only_on_a_declaration_s_own_name_when_any_name_is_asked`
/// (no tree: nothing proved), `jfl-composition`'s
/// `tests/definitions/main.rs::should_match_javac_or_stay_possible_when_any_site_is_asked` (the tree,
/// against javac's bindings), and
/// `queries::tests::should_not_answer_exact_when_a_resolver_proves_a_declaration_of_another_name`
/// (the dropped proof).
fn admit(
    snapshot: &Snapshot,
    file: u32,
    cursor: Cursor,
    outcome: Outcome,
    proved: Option<Proof>,
) -> Outcome {
    let proved = proved.filter(|proof| match cursor {
        Cursor::Site(site) => names_the_site(snapshot, file, &site, proof.hit),
        Cursor::Declaration(_) => true,
    });
    match (cursor, outcome, proved) {
        (Cursor::Declaration(_), outcome, _) => outcome,
        (Cursor::Site(_), _, Some(Proof { hit, evidence })) => {
            match snapshot.unconfirmed(evidence) {
                None => Outcome::Exact(hit),
                Some(premise) => Outcome::Unproved(vec![hit], Unproved::Unconfirmed(premise)),
            }
        }
        (Cursor::Site(_), Outcome::Exact(hit), None) => {
            Outcome::Unproved(vec![hit], Unproved::ScopeRules)
        }
        (Cursor::Site(_), Outcome::Overloads { all, .. }, None) => {
            Outcome::Unproved(all, Unproved::Overloads)
        }
        (Cursor::Site(_), other, None) => other,
    }
}

/// Where the cursor is on the name of members in an import and the scope rules know which it can name: those, and why each is
/// offered. The name means every one of them and not one that is still to be proved, as a call's does.
///
/// Pinned by: `jfl-composition`'s `tests/definitions/imported.rs`.
fn imported_members(
    summary: &FileSummary,
    site: &ReferenceSite,
    outcome: &Outcome,
) -> Option<(Vec<Hit>, Why)> {
    let Outcome::Overloads {
        applicable,
        outside,
        ..
    } = outcome
    else {
        return None;
    };
    let within = |import: &Import| {
        import.range.start() <= site.range.start() && site.range.end() <= import.range.end()
    };
    if applicable.is_empty() || !summary.imports().iter().any(within) {
        return None;
    }
    let why = match (applicable.len(), outside) {
        (1, _) => Why::new(Reason::ImportedByName),
        (count, false) => Why::with_detail(Reason::ImportedByName, &format!("one of {count}")),
        (count, true) => {
            Why::with_detail(Reason::ImportedByName, &format!("one of {count} or more"))
        }
    };
    Some((applicable.clone(), why))
}

/// What the scope rules bind `site` to ([`NameResolver::resolve_site`]), given the premises about the build too that they asked
/// for: without them a name may be bound past the type that has it, to a declaration further out. [`admit`] takes none of it for
/// a proof. It is asked once: a lookup that asks for no premise finds the same with them, and of one that does this is the answer.
///
/// Pinned by: `jfl-composition`'s
/// `tests/definitions/builds.rs::should_offer_the_same_place_when_a_name_leads_into_another_build` and
/// `should_offer_what_the_inner_class_inherits_when_the_outer_one_has_the_name_too` there.
fn resolve(
    rules: &dyn NameResolver,
    lookup: &Lookup<'_>,
    (file, text): (u32, &str),
    site: &ReferenceSite,
    cap: usize,
) -> Outcome {
    lookup.granting(|given| rules.resolve_site(given, file, text, site, cap))
}

/// Which of `sites` of `file` [`prove`] is worth asking for ([`NameResolver::provable`]), given each premise about the build
/// that it asks for: one that is refused only takes a proof away. It decides nothing itself, for [`prove`] asks without them
/// first.
///
/// Pinned by: `jfl-composition`'s
/// `tests/definitions/copies.rs::should_know_a_name_as_likely_when_a_later_enum_or_record_may_have_it`.
fn provable(
    rules: &dyn NameResolver,
    lookup: &Lookup<'_>,
    file: u32,
    sites: &[ReferenceSite],
    text: &str,
    target: Option<Hit>,
) -> Vec<bool> {
    lookup.granting(|given| rules.provable(given, file, sites, text, target))
}

/// What `site` of `file` is proved bound to ([`NameResolver::prove`]). **Every query asks for a proof here.** Where a tool may
/// change the classes that the proof goes by ([`Premise::WrittenClasses`]), or it goes from one build of the worktree into
/// another ([`Premise::OneBuild`]), nothing is proved, and what is found given that premise rests on it.
///
/// Pinned by: `jfl-composition`'s
/// `tests/definitions/class_tools.rs::should_prove_nothing_by_a_class_when_a_tool_of_the_build_may_change_it` and
/// `tests/definitions/builds.rs`.
fn prove(
    rules: &dyn NameResolver,
    lookup: &Lookup<'_>,
    file: u32,
    site: &ReferenceSite,
    syntax: &SiteSyntax,
) -> Option<Proof> {
    let proof = rules.prove(lookup, file, site, syntax);
    if proof.is_some() || lookup.cut() || lookup.leans_on().is_none() {
        return proof;
    }
    let (proof, premise) = lookup.granted(|given| rules.prove(given, file, site, syntax))?;
    Some(Proof {
        evidence: proof.evidence.max(Evidence::Build(premise)),
        ..proof
    })
}

/// What the call `site` of `file` leads to ([`NameResolver::accessed`]), as [`prove`] asks for a proof: what is found given a
/// premise about the build rests on it. So a field stays in the answer where its class is only likely.
///
/// Pinned by: `jfl-composition`'s
/// `tests/definitions/copies.rs::should_lead_to_the_field_when_the_class_of_a_generated_accessor_is_likely`.
fn accessed(
    rules: &dyn NameResolver,
    lookup: &Lookup<'_>,
    file: u32,
    site: &ReferenceSite,
    syntax: &SiteSyntax,
) -> Option<Accessed> {
    led(lookup, |lookup| rules.accessed(lookup, file, site, syntax))
}

/// What the name at `site` of `file` may be of the type of the value before it ([`NameResolver::of_value`]), asked as
/// [`prove`] asks for a proof, and why each is offered.
///
/// Pinned by: `jfl-composition`'s `tests/definitions/of_value.rs`.
fn of_value(
    rules: &dyn NameResolver,
    lookup: &Lookup<'_>,
    libraries: &LibraryNames,
    at: (u32, &str),
    site: &ReferenceSite,
    syntax: &SiteSyntax,
) -> Option<(Vec<Hit>, Why)> {
    let ask = |lookup: &Lookup<'_>| rules.of_value(lookup, libraries, at, site, syntax);
    let mut found = ask(lookup);
    if found.is_none() && !lookup.cut() && lookup.leans_on().is_some() {
        let (given, premise) = lookup.granted(ask)?;
        found = Some(OfValue {
            evidence: given.evidence.max(Evidence::Build(premise)),
            ..given
        });
    }
    let found = found?;
    let (reason, of) = if found.outside {
        (Reason::SupertypeNotIndexed, "or a generator may add it")
    } else {
        (Reason::OverloadNotProved, "of the type before it")
    };
    let why = match lookup.unconfirmed(found.evidence) {
        None => Why::with_detail(reason, of),
        Some(premise) => Why::with_detail(
            reason,
            &format!(
                "{of}; that type is not confirmed by the build ({})",
                premise.text()
            ),
        ),
    };
    Some((found.hits, why))
}

/// What `ask` finds, or finds given a premise about the build, which it then rests on.
fn led(lookup: &Lookup<'_>, ask: impl Fn(&Lookup<'_>) -> Option<Accessed>) -> Option<Accessed> {
    let led = ask(lookup);
    if led.is_some() || lookup.cut() || lookup.leans_on().is_none() {
        return led;
    }
    let (led, premise) = lookup.granted(ask)?;
    Some(Accessed {
        evidence: led.evidence.max(Evidence::Build(premise)),
        ..led
    })
}

/// How a call leads to `led`, in words, with the premise that the type of the value before it rests on.
///
/// Pinned by: `jfl-composition`'s
/// `tests/definitions/layout.rs::should_name_the_layout_when_a_generated_accessor_is_called_on_a_value_that_rests_on_it`.
fn how_led(snapshot: &Snapshot, led: Accessed) -> String {
    let Some(premise) = snapshot.unconfirmed(led.evidence) else {
        return led.how;
    };
    if premise == Premise::BrokenFile {
        return format!("{}, by the {}", led.how, premise.text());
    }
    let (how, premise) = (led.how, premise.text());
    format!("{how}, its class not confirmed by the build ({premise})")
}

/// Whether `hit` is a declaration of the tables that declares the name `site` of `file` uses.
fn names_the_site(snapshot: &Snapshot, file: u32, site: &ReferenceSite, hit: Hit) -> bool {
    let used = snapshot.file(file).map(|f| f.summary.str(site.name));
    let declared = snapshot
        .file(hit.file)
        .zip(snapshot.decl(hit))
        .map(|(f, d)| f.summary.str(d.name));
    used.is_some() && used == declared
}

/// A declaration hover describes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HoverDeclaration {
    /// Its symbol, when it has one.
    pub symbol: Option<SymbolId>,
    /// Its kind.
    pub kind: DeclKind,
    /// Its signature as written (annotations included, body and Javadoc left out).
    pub signature: String,
    /// Its Javadoc's words, when it has Javadoc and its file's text was read.
    pub documentation: Option<String>,
}

/// `jfl hover` (plan §2.2): the definition's envelope, the hovered name's range, the
/// declarations it binds to (one, or a proved owner's overloads), and the module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hover {
    /// The definition's envelope: target, locations and completeness.
    pub envelope: Envelope,
    /// The hovered name's range in the request's file.
    pub range: Option<Range>,
    /// The declarations described: empty when the target is unresolved, but for what a generated member is made from
    /// and what only the build has to confirm.
    pub declarations: Vec<HoverDeclaration>,
    /// The module of the declarations (before M3, the worktree, `:`).
    pub module: ModuleName,
    /// For a declaration under the cursor, its reference summary (plan §2.2: `12 exact, 3
    /// possible, complete`), counted within the hover's deadline; `None` at a use.
    pub references: Option<ReferenceCounts>,
}

impl Hover {
    /// Why the target is unresolved, in words; `None` when it is resolved.
    #[must_use]
    pub fn unresolved(&self) -> Option<String> {
        self.envelope
            .target()
            .is_none()
            .then(|| self.reasons(|_| true))
    }

    /// Why the answer is not complete, in words: the reasons `keep` keeps.
    fn reasons(&self, keep: impl Fn(&IncompleteReason) -> bool) -> String {
        self.envelope
            .incomplete_because()
            .iter()
            .filter(|reason| keep(reason))
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join("; ")
    }

    /// The status line (plan §2.2): `exact`, `ambiguous (3 overloads)`, `likely, not proved: <why>`
    /// where the definition has a likely one ([`Envelope::likely_definition`], ADR 0045: what `jfl lsp`
    /// sends then) or `unresolved: <reasons>`; ` (incomplete: …)` follows when the answer is not
    /// complete for a reason not said yet.
    ///
    /// Pinned by: `jfl-lang-java`'s `tests/queries.rs::should_say_exact_likely_or_unresolved_when_a_name_is_hovered`.
    #[must_use]
    pub fn status_line(&self) -> String {
        let reasons = || self.reasons(|_| true);
        match self.envelope.target().map(|t| t.status) {
            None => match self.envelope.likely_definition() {
                [] => format!("unresolved: {}", reasons()),
                [first, ..] => {
                    // "Not proved" is what an unresolved target means here: only the rest is news.
                    let rest = self.reasons(|reason| {
                        !matches!(
                            reason,
                            IncompleteReason::TargetUnresolved
                                | IncompleteReason::TargetUnconfirmed(_)
                        )
                    });
                    let head = format!("likely, not proved: {}", first.why);
                    if rest.is_empty() {
                        head
                    } else {
                        format!("{head} (incomplete: {rest})")
                    }
                }
            },
            Some(status) => {
                let head = match status {
                    TargetStatus::Exact => "exact".to_owned(),
                    TargetStatus::Ambiguous { overloads } => {
                        format!("ambiguous ({overloads} overloads)")
                    }
                };
                if self.envelope.complete() {
                    head
                } else {
                    format!("{head} (incomplete: {})", reasons())
                }
            }
        }
    }
}

/// `jfl hover`: what [`definition`] finds, described.
///
/// Pinned by `jfl-lang-java`'s `tests/queries.rs`.
pub async fn hover<S: Sources, D: Deadline>(
    pinned: &Pinned<'_>,
    sources: &S,
    position: Position,
    encoding: PositionEncoding,
    config: &QueryConfig,
    deadline: &D,
    cache: &QueryCache,
) -> Result<Hover, QueryError> {
    let bound = bind(pinned, sources, position, encoding, config, deadline, cache).await?;
    // A declaration's reference summary (plan §2.2), within the hover's own deadline.
    let references = match &bound {
        Bind::Bound(bound) if matches!(bound.cursor, Cursor::Declaration(_)) => {
            // Counted from the scan, with only the declaration's own file read and proved: a
            // hover must not read every file a widely used name appears in (plan §1.7's hover
            // row; `just bench-queries`).
            let collected = references::collect(
                pinned,
                sources,
                encoding,
                config,
                references::Asked {
                    query: ReferencesQuery {
                        position,
                        ..ReferencesQuery::default()
                    },
                    counts_only: true,
                },
                deadline,
                bound,
            )
            .await;
            let counts = ReferenceCounts::of_collected(&collected, pinned.answer.progress);
            // An agent that has asked for the list reads its numbers here, for the list does not say what is proved.
            let list = match bound.cursor {
                Cursor::Declaration(decl) => bound.snapshot.listed(Hit {
                    file: bound.request_file,
                    decl,
                }),
                Cursor::Site(_) => None,
            };
            Some(match list {
                Some(list) => counts.listed(list),
                None => counts,
            })
        }
        _ => None,
    };
    let found = found(pinned, sources, encoding, config, deadline, bound).await;
    Ok(Hover {
        envelope: found.envelope,
        range: found.range,
        declarations: found.described,
        module: ModuleName::worktree(),
        references,
    })
}

/// The hover description of each hit; Javadoc only from a file whose text was read.
fn describe(
    resolvers: &dyn NameResolvers,
    snapshot: &Snapshot,
    hits: &[Hit],
    read: &BTreeMap<u32, Arc<FileText>>,
) -> Vec<HoverDeclaration> {
    hits.iter()
        .filter_map(|&hit| {
            let f = snapshot.file(hit.file)?;
            let d = snapshot.decl(hit)?;
            let documentation = d.javadoc.and_then(|javadoc| {
                let text = read.get(&hit.file)?;
                let start = usize::try_from(javadoc.start().get()).ok()?;
                let end = usize::try_from(javadoc.end().get()).ok()?;
                let rules = resolvers.resolver(f.summary.language())?;
                Some(rules.documentation(text.text.get(start..end)?))
            });
            Some(HoverDeclaration {
                symbol: f.summary.symbol_id(hit.decl).ok(),
                kind: d.kind,
                signature: f.summary.str(d.signature).to_owned(),
                documentation,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::AtomicU32;

    use super::*;
    use crate::resolver::{
        Clause, FileFacts, Generator, NameResolver, NameResolvers, Proof, Reach, TypeUses,
    };
    use jfl_domain::{
        Arity, ByteOffset, DeclId, DeclarationInput, Digest, Evidence, KeyHasher, Modifiers,
        RefShape, ReferenceSite, SummaryBuilder, SyntaxInputs,
    };

    struct Zero;

    impl KeyHasher for Zero {
        fn update(&mut self, _: &[u8]) {}

        fn finish(self) -> Digest {
            Digest::from_bytes([0; 32])
        }
    }

    fn range(start: u32, end: u32) -> ByteRange {
        ByteRange::new(ByteOffset::new(start), ByteOffset::new(end)).unwrap()
    }

    /// A resolver whose `prove` claims `claim` for every site, as a language adapter with a
    /// wrong proof would; otherwise it knows nothing (every site a receiver of unknown type).
    /// Local rather than the testkit's `ByNameResolver`: the testkit links its own copy of
    /// this crate, whose trait is not this one.
    #[derive(Debug)]
    struct Lying {
        claim: Hit,
        evidence: Evidence,
        /// What it does with a lookup before it says what it proves.
        first: fn(&Lookup<'_>),
        /// Whether it proves anything.
        proves: bool,
        /// How often it was asked for a proof.
        asked: AtomicU32,
    }

    /// One that proves it by the language's rules.
    const fn lying(claim: Hit) -> Lying {
        Lying {
            claim,
            evidence: Evidence::Language,
            first: |_| {},
            proves: true,
            asked: AtomicU32::new(0),
        }
    }

    impl NameResolver for Lying {
        fn language(&self) -> Language {
            Language::Java
        }

        fn facts(&self, _: &FileSummary) -> FileFacts {
            FileFacts::UNKNOWN
        }

        fn generators(&self) -> &'static [(&'static str, Generator)] {
            &[]
        }

        fn pass_on_none(&self) -> &'static [&'static str] {
            &[]
        }

        fn provable(
            &self,
            _: &Lookup<'_>,
            _: u32,
            sites: &[ReferenceSite],
            _: &str,
            _: Option<Hit>,
        ) -> Vec<bool> {
            vec![true; sites.len()]
        }

        fn resolve_site(
            &self,
            lookup: &Lookup<'_>,
            file: u32,
            _: &str,
            site: &ReferenceSite,
            _: usize,
        ) -> Outcome {
            let hits = lookup
                .file(file)
                .map(|f| lookup.declarations_named(f.summary.str(site.name)).to_vec())
                .unwrap_or_default();
            Outcome::Receiver {
                hits,
                capped: false,
                method_ref: false,
            }
        }

        fn prove(
            &self,
            lookup: &Lookup<'_>,
            _: u32,
            _: &ReferenceSite,
            _: &SiteSyntax,
        ) -> Option<Proof> {
            self.asked.fetch_add(1, Ordering::Relaxed);
            (self.first)(lookup);
            self.proves.then_some(Proof {
                hit: self.claim,
                evidence: self.evidence,
            })
        }

        fn reach(&self, _: &Lookup<'_>, _: Hit) -> Reach {
            Reach::View
        }

        fn may_use(&self, _: &Lookup<'_>, _: Hit, _: &ReferenceSite) -> bool {
            true
        }

        fn implicit_uses(&self, _: &Lookup<'_>, _: Hit) -> bool {
            true
        }

        fn heirs(&self, _: &Lookup<'_>, _: Hit) -> Option<crate::resolver::Heirs> {
            None
        }

        fn names_a_known_type(&self, _: &Lookup<'_>, _: snapshot::Subtype, _: &str) -> bool {
            false
        }

        fn receiver_is_this(&self, _: &str, _: usize) -> bool {
            false
        }

        fn identifiers(&self, _: &str, _: ByteRange, _: &str) -> Vec<ByteRange> {
            Vec::new()
        }

        fn documentation(&self, comment: &str) -> String {
            comment.to_owned()
        }

        fn opens_class_body(&self, _: &str, _: usize) -> Option<bool> {
            None
        }

        fn type_uses(&self, _: &str) -> Box<dyn TypeUses> {
            Box::new(Unplain)
        }

        fn same_parameters(&self, _: &Lookup<'_>, _: Hit, _: Hit) -> bool {
            false
        }

        fn in_type_header(&self, _: &SiteSyntax, _: ByteRange) -> bool {
            true
        }

        fn imports_naming(&self, _: &FileSummary, _: &str) -> Vec<ByteRange> {
            Vec::new()
        }

        fn imports_type(&self, _: &FileSummary, _: &[String], _: &str) -> bool {
            false
        }
    }

    /// [`Lying`]'s reading of a file's code: nothing in it is plain.
    struct Unplain;

    impl TypeUses for Unplain {
        fn supertype_clause(&self, _: usize) -> Clause {
            Clause::Unsure
        }

        fn declared_names(&self) -> Option<Vec<ByteRange>> {
            None
        }

        fn opens_brace(&self, _: usize, _: usize) -> bool {
            true
        }
    }

    /// One file declaring classes `A` and `B`, with a type use of `A` at 40.
    fn tables() -> (Snapshot, ReferenceSite) {
        let mut builder = SummaryBuilder::new(Language::Java);
        for (at, name) in [(0, "A"), (20, "B")] {
            builder
                .declaration(&DeclarationInput {
                    kind: DeclKind::Class,
                    modifiers: Modifiers::PUBLIC,
                    parent: None,
                    name,
                    name_range: range(at, at.saturating_add(1)),
                    range: range(at, at.saturating_add(10)),
                    signature: name,
                    params: &[],
                    supertypes: &[],
                    permits: &[],
                    annotations: &[],
                    javadoc: None,
                })
                .unwrap();
        }
        builder
            .reference("A", range(40, 41), RefShape::TypeUse, Arity(0))
            .unwrap();
        let summary = builder.finish();
        let site = summary.references()[0];
        let key = SyntaxKey::derive(
            &SyntaxInputs {
                file: Digest::from_bytes([0; 32]),
                grammar: "g",
                grammar_version: "1",
                summariser_version: jfl_domain::RaisedBy::card("T-1"),
            },
            Zero,
        );
        let file = FileEntry {
            path: RelPath::new("p/A.java").unwrap(),
            key,
            summary: Arc::new(summary),
        };
        (Snapshot::new(vec![file], &|_| FileFacts::UNKNOWN), site)
    }

    #[test]
    fn should_not_answer_exact_when_a_resolver_proves_a_declaration_of_another_name() {
        // given: a site of `A`, and a resolver that proves it to `B` (the second declaration),
        // then to a declaration that is not in the tables at all
        let (snapshot, site) = tables();
        let syntax = SiteSyntax::Java(crate::scope_facts::java::JavaSiteSyntax {
            form: crate::scope_facts::java::SiteForm::Type,
            around: vec![crate::scope_facts::java::Around::Unit],
            shadowed: false,
            qualifier: None,
            chain: None,
        });
        let claims = [
            Hit {
                file: 0,
                decl: DeclId(1),
            },
            Hit {
                file: 7,
                decl: DeclId(0),
            },
        ];
        for claim in claims {
            let lying = lying(claim);
            let lookup = Lookup::new(&snapshot, None);
            let outcome = lying.resolve_site(&lookup, 0, "", &site, 64);
            let proved = lying.prove(&lookup, 0, &site, &syntax);
            // when
            let admitted = admit(&snapshot, 0, Cursor::Site(site), outcome, proved);
            // then
            assert!(
                !matches!(admitted, Outcome::Exact(_)),
                "{claim:?} admitted: {admitted:?}"
            );
        }
    }

    #[test]
    fn should_drop_a_header_proof_when_it_names_a_declaration_of_another_name() {
        // given: a header site of `A`, and a resolver that proves it to `B`, then to `A`
        let (snapshot, site) = tables();
        let syntax = SiteSyntax::Java(crate::scope_facts::java::JavaSiteSyntax {
            form: crate::scope_facts::java::SiteForm::Type,
            around: vec![crate::scope_facts::java::Around::Unit],
            shadowed: false,
            qualifier: None,
            chain: None,
        });
        let lookup = Lookup::new(&snapshot, None);
        let other = Hit {
            file: 0,
            decl: DeclId(1),
        };
        let named = Hit {
            file: 0,
            decl: DeclId(0),
        };
        // when
        let lied = implementations::header_proof(&lying(other), &lookup, 0, &site, &syntax);
        let proved = implementations::header_proof(&lying(named), &lookup, 0, &site, &syntax);
        // then
        assert_eq!((lied, proved), (None, Some((named, None))));
    }

    #[test]
    fn should_take_a_premise_for_a_proof_everywhere_when_the_build_confirms_it() {
        // given: a site of `A`, bound to `A` given a premise about the build, and by what its model says of it
        let premise = Premise::StandardLayout;
        let claim = Hit {
            file: 0,
            decl: DeclId(0),
        };
        let syntax = SiteSyntax::Java(crate::scope_facts::java::JavaSiteSyntax {
            form: crate::scope_facts::java::SiteForm::Type,
            around: vec![crate::scope_facts::java::Around::Unit],
            shadowed: false,
            qualifier: None,
            chain: None,
        });
        // when: a definition, a list of uses and an edge of a hierarchy take it
        let (snapshot, site) = tables();
        let taken = |evidence: Evidence| {
            let (cursor, lookup) = (Cursor::Site(site), Lookup::new(&snapshot, None));
            let proof = Proof {
                hit: claim,
                evidence,
            };
            let laid_out = Lying {
                evidence,
                ..lying(claim)
            };
            (
                admit(&snapshot, 0, cursor, Outcome::Unknown, Some(proof)),
                references::why_possible(&snapshot, proof, claim, None),
                implementations::header_proof(&laid_out, &lookup, 0, &site, &syntax),
            )
        };
        let waiting = taken(Evidence::Build(premise));
        let confirmed = taken(Evidence::Model(premise));
        // one step by the model, another by a premise that it says nothing of
        let both = Evidence::Model(premise).max(Evidence::Build(Premise::WrittenClasses));
        // then
        assert_eq!(
            waiting,
            (
                Outcome::Unproved(vec![claim], Unproved::Unconfirmed(premise)),
                Some(premise.why()),
                Some((claim, Some(premise))),
            )
        );
        assert_eq!(
            confirmed,
            (Outcome::Exact(claim), None, Some((claim, None)))
        );
        assert_eq!(snapshot.unconfirmed(both), Some(Premise::WrittenClasses));
    }

    /// A deadline that has passed.
    struct Passed;

    impl Deadline for Passed {
        fn passed(&self) -> bool {
            true
        }
    }

    /// Texts that give no facts, and how many names each call asks for.
    #[derive(Default)]
    struct Counting(std::sync::Mutex<Vec<usize>>);

    impl Sources for Counting {
        async fn text(&self, _: &FileUri, _: &RelPath, _: &SyntaxKey) -> Option<Arc<FileText>> {
            None
        }

        async fn other_text(
            &self,
            _: &FileUri,
            _: &RelPath,
            _: Reading,
            _: &SyntaxKey,
        ) -> Option<OtherText> {
            None
        }

        async fn sites_syntax(
            &self,
            _: &Arc<FileText>,
            names: Vec<ByteRange>,
            _: Part,
        ) -> Vec<Option<SiteSyntax>> {
            self.0.lock().unwrap().push(names.len());
            vec![None; names.len()]
        }
    }

    /// A deadline that passes at the reading after these.
    struct PassesAfter(AtomicU32);

    impl Deadline for PassesAfter {
        fn passed(&self) -> bool {
            let left = self.0.load(std::sync::atomic::Ordering::Relaxed);
            self.0
                .store(left.saturating_sub(1), std::sync::atomic::Ordering::Relaxed);
            left == 0
        }
    }

    /// How many names each call asks for, and how many names are late, in a file with a syntax error that has two methods: 600 names in the first
    /// and one in the second, and one between them.
    fn asked_in_a_broken_file(readings: u32) -> (Vec<usize>, usize) {
        let mut builder = SummaryBuilder::new(Language::Java);
        let mut declare = |kind, parent, range| {
            let input = DeclarationInput {
                kind,
                modifiers: Modifiers::default(),
                parent,
                name: "n",
                name_range: range,
                range,
                signature: "n",
                params: &[],
                supertypes: &[],
                permits: &[],
                annotations: &[],
                javadoc: None,
            };
            builder.declaration(&input).unwrap()
        };
        let class = declare(DeclKind::Class, None, range(0, 3000));
        declare(DeclKind::Method, Some(class), range(100, 2000));
        declare(DeclKind::Method, Some(class), range(2100, 2200));
        let summary = builder.finish().with_syntax_errors(true);
        let text = Arc::new(FileText::new(Language::Java, " ".repeat(3000)).unwrap());
        let mut names: Vec<ByteRange> = (0..600)
            .map(|at| range(200_u32.saturating_add(at), 201_u32.saturating_add(at)))
            .collect();
        names.push(range(2150, 2151));
        names.push(range(2050, 2051));
        let (sources, deadline) = (Counting::default(), PassesAfter(AtomicU32::new(readings)));
        let mut facts = Box::pin(facts_of(&sources, &summary, &text, names, &deadline));
        let mut context = core::task::Context::from_waker(core::task::Waker::noop());
        let core::task::Poll::Ready(facts) = facts.as_mut().poll(&mut context) else {
            panic!("nothing here waits");
        };
        assert_eq!(facts.len(), 602);
        let late = facts.iter().filter(|facts| **facts == Facts::Late).count();
        let asked = sources.0.lock().unwrap().clone();
        (asked, late)
    }

    #[test]
    fn should_ask_once_for_a_member_when_a_broken_file_has_many_names_in_it() {
        // given: time for all
        // when
        let (calls, late) = asked_in_a_broken_file(u32::MAX);
        // then: each call reads its member once. The name between the methods is of the class, whose head is a part of its own
        assert_eq!(calls, [1, 256, 256, 88, 1]);
        assert_eq!(late, 0);
    }

    #[test]
    fn should_ask_for_no_more_members_when_the_deadline_has_passed() {
        // given: a deadline that passes in the midst of the first method
        // when
        let (calls, late) = asked_in_a_broken_file(2);
        // then
        assert_eq!(calls, [1, 256]);
        assert_eq!(late, 345);
    }

    /// How often [`prove`] asks the rules of a site of `A`, and by what it is proved.
    fn asked_for_a_proof(
        first: fn(&Lookup<'_>),
        proves: bool,
        deadline: Option<&dyn Deadline>,
    ) -> (u32, Option<Evidence>) {
        let (snapshot, site) = tables();
        let claim = Hit {
            file: 0,
            decl: DeclId(0),
        };
        let syntax = SiteSyntax::Java(crate::scope_facts::java::JavaSiteSyntax {
            form: crate::scope_facts::java::SiteForm::Type,
            around: vec![crate::scope_facts::java::Around::Unit],
            shadowed: false,
            qualifier: None,
            chain: None,
        });
        let rules = Lying {
            first,
            proves,
            ..lying(claim)
        };
        let lookup = Lookup::new(&snapshot, deadline);
        let proof = prove(&rules, &lookup, 0, &site, &syntax);
        let evidence = proof.map(|proof| proof.evidence);
        (rules.asked.into_inner(), evidence)
    }

    /// Asks whether two files are of one build, which is a premise as long as nothing says so.
    fn asks_a_premise(lookup: &Lookup<'_>) {
        let _ = lookup.may_be_of_another_build(0, 7);
    }

    #[test]
    fn should_keep_the_proof_as_it_is_when_it_stands_without_the_premise_that_was_asked_about() {
        // given: rules that prove the site by the language and ask about a premise on the way
        // when
        let proved = asked_for_a_proof(asks_a_premise, true, None);
        // then: the proof is not made one that waits for the build
        assert_eq!(proved, (1, Some(Evidence::Language)));
    }

    #[test]
    fn should_ask_the_rules_again_only_when_a_premise_was_asked_about_and_there_is_time() {
        // given: rules that prove nothing
        let late = |lookup: &Lookup<'_>| {
            asks_a_premise(lookup);
            assert!(!lookup.step());
        };
        // when
        let asked = [
            asked_for_a_proof(asks_a_premise, false, None),
            asked_for_a_proof(|_| {}, false, None),
            asked_for_a_proof(late, false, Some(&Passed)),
        ];
        // then
        assert_eq!(asked, [(2, None), (1, None), (1, None)]);
    }

    /// A set of resolvers with none wired.
    #[derive(Debug)]
    struct NoResolvers;

    impl NameResolvers for NoResolvers {
        fn resolver(&self, _: Language) -> Option<&dyn NameResolver> {
            None
        }
    }

    #[test]
    fn should_read_nothing_plainly_when_a_file_s_language_has_no_resolver() {
        // given: a local class whose clause any Java reading shows plainly
        let source = "class H {\n  void m() {\n    class L extends B implements S {}\n  }\n}\n";
        let text = FileText::new(Language::Java, source.to_owned()).unwrap();
        let uses = source
            .match_indices(['B', 'S'])
            .map(|(at, _)| at)
            .collect::<Vec<_>>();
        // when
        let (rules, code) = implementations::reading(&NoResolvers, &text);
        // then: no proof, every use a candidate, and the file's local classes unfollowed
        assert!(rules.is_none());
        assert!(
            uses.iter()
                .all(|&at| code.supertype_clause(at) == Clause::Unsure)
        );
        assert_eq!(code.declared_names(), None);
        assert!(code.opens_brace(0, source.len()));
    }

    #[test]
    fn should_withhold_complete_from_every_answer_when_a_file_s_language_has_no_resolver() {
        // given: a file whose language no resolver is wired for (the references scan then reads
        // none of its imports)
        let (tables, _) = tables();
        let files = tables.files().to_vec();
        // when
        let facts = NameResolvers::facts(&NoResolvers, &files[0].summary);
        let snapshot = Snapshot::new(files, &|summary| NoResolvers.facts(summary));
        let whole = jfl_domain::completeness(
            &[jfl_domain::ModuleName::worktree()],
            &jfl_domain::IndexState::new(
                jfl_domain::Generation(1),
                vec![jfl_domain::ModuleIndex::empty(
                    jfl_domain::ModuleName::worktree(),
                    jfl_domain::Generation(1),
                    0,
                )],
            )
            .unwrap(),
        );
        let (answer, beside) = generators::account(&snapshot, whole.clone(), false);
        // then: its facts are unknown, so an answer that generated code would leave alone is
        // incomplete all the same
        assert!(whole.is_complete());
        assert_eq!(facts, FileFacts::UNKNOWN);
        assert_eq!(snapshot.unread_files(), 1);
        assert!(!answer.is_complete());
        assert_eq!(beside, None);
    }

    #[test]
    fn should_answer_exact_only_by_the_language_when_a_resolver_binds_a_declaration_of_the_site_s_name()
     {
        // given: a site of `A`, proved to `A`
        let (snapshot, site) = tables();
        let claim = Hit {
            file: 0,
            decl: DeclId(0),
        };
        let lookup = Lookup::new(&snapshot, None);
        let lying = lying(claim);
        let outcome = lying.resolve_site(&lookup, 0, "", &site, 64);
        let by = |evidence| {
            let proof = Some(Proof {
                hit: claim,
                evidence,
            });
            admit(&snapshot, 0, Cursor::Site(site), outcome.clone(), proof)
        };
        // when
        let by_language = by(Evidence::Language);
        let by_a_premise = by(Evidence::Build(Premise::StandardLayout));
        // then: by the language's rules alone; given a premise about the build it is no more than a candidate
        assert_eq!(by_language, Outcome::Exact(claim));
        assert_eq!(
            by_a_premise,
            Outcome::Unproved(vec![claim], Unproved::Unconfirmed(Premise::StandardLayout))
        );
    }
}
