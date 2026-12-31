//! The daemon's service (LSP-02): the view service over the real adapters (the fs tree, the git
//! probe, the Java indexer, the summary store under the state directory), one [`QueryCache`]
//! beside it, and the navigation methods answered over a pinned generation (IDX-09, IDX-10's
//! wiring notes): `jfl/definition` and `jfl/hover` (LSP-02), `jfl/references`,
//! `jfl/implementations`, `jfl/documentSymbols` and `jfl/symbols` (LSP-03). Hover carries its
//! declaration's reference counts and a status line, the one `jfl lsp` shows (pinned by
//! `tests/daemon.rs::should_carry_the_protocol_s_status_line_when_hover_is_asked_over_lsp`);
//! `jfl/symbols` binds the worktree it names through [`WORKSPACE_PROBE`].
//!
//! - **A request** binds its file to its view (opening it on first use), pins a generation, runs
//!   the query under its internal deadline (plan §2.7: 300 ms; at the deadline the answer is
//!   partial and says `deadline`), and lets the pin go. Pinned by
//!   `tests/daemon.rs::should_answer_a_definition_from_the_views_with_an_honest_envelope_when_a_client_asks`. The request's own stats run inline on the
//!   loop, the reads and parses on the blocking pool (IDX-09's decision). A file spelled through
//!   a link is bound by its canonical path and answered in the request's spelling of the root
//!   ([`super::spelling`]); pinned by
//!   `tests/daemon.rs::should_answer_in_the_request_s_spelling_when_the_worktree_is_reached_through_a_link`.
//! - **Between requests** ([`Service::background`]): `settle` once a request opened a view, in
//!   slices of [`SETTLE_SLICE`] files (the rest of the view read and published a slice at a time,
//!   IDX-09d), then `write_back` in slices of [`WRITE_SLICE`] summaries, each step run to its
//!   end, so a frame, a signal or a tick waits at most one slice. A rescan due during the settle
//!   (a file created during it, a linked worktree's `git add` or commit seen by a request's
//!   stat, a lost watch, an overflow, a `.git` hint) leaves the deferred files to the slices
//!   (IDX-09e): it lists and stats the view and reads what changed elsewhere, in the settle's
//!   step or in the request that finds it due, never the rest of the view in one build. Pinned by
//!   `tests/daemon.rs::should_answer_a_request_between_the_slices_of_a_settle_when_the_view_is_large`
//!   and, for the rescans, `jfl-application`'s
//!   `tests/view_service.rs::should_leave_the_deferred_files_to_the_settle_when_a_request_finds_a_commit`.
//! - **A deleted worktree** (IDX-30) is let go of on the run loop's tick, asked about or not:
//!   [`ViewService::close_gone`] sends one job to look at every open view's root (an `lstat` or two
//!   each) and a later tick closes the views whose directory went: within about 4 s, or two whole
//!   looks when a slow filesystem among the views makes each longer than a tick. The loop never
//!   waits for that job and no second one starts while it is out, so a filesystem that hangs keeps
//!   one of [`super::ports::BLOCKING_THREADS`] and no request, tick or SIGTERM waits for it.
//!   A request looks at its own view's root too, so a worktree made again at the path is never
//!   answered from the old one's view. A closed view's name tables, its place among
//!   the settled and its warning go with it, and one opened at the path again is settled again.
//!   Views that still exist are never closed, idle or many as they may be: each costs about 21 MiB
//!   on medium (IDX-29), and closing one in use again would cost its next request the reopening.
//!   Pinned by `views::tests::should_keep_nothing_of_a_view_when_its_worktree_is_deleted_and_the_tick_comes`,
//!   `tests/daemon.rs::should_free_a_deleted_worktree_when_no_request_follows` and
//!   `tests/daemon.rs::should_answer_each_worktree_from_its_own_content_when_they_come_and_go_at_one_path`.
//! - **An open document that differs from the disk** is answered `ContentModified` rather than
//!   from the disk, whether it is the document asked about or one any hit (`exact` or `possible`)
//!   lands in: the index holds the disk's text, so a position in the client's buffer, or a hit's
//!   range shown in it, would belong to another text, and a wrong `exact` is the worst answer
//!   there is (ADR 0014). Plan §4.4's rule decides which text is current: an overlay whose file
//!   was written after the overlay arrived is replaced by the disk (the disk is answered);
//!   otherwise the overlay is the client's current text, which the index does not hold yet.
//!   Indexing overlays is a later step (plan §4.4). Pinned by `fixtures/lsp/document-sync.jsonl`
//!   and `crates/jfl-cli/tests/lsp_daemon.rs::should_answer_from_the_disk_when_it_was_written_after_the_open_document`.
//! - **A column past its line's end** is moved to the end when the request asks for it
//!   (`PositionParams::clamp`, which `jfl lsp` sets: LSP 3.17), on the request file's text the
//!   pinned generation holds, through `jfl-domain`'s `LineIndex::clamp`; otherwise refused
//!   (`PositionOutOfRange`, the CLI's rule). Pinned by
//!   `fixtures/lsp/position-encoding-utf16-astral.jsonl` (ids 5 and 7).
//! - **The view's `HEAD`** is read from its files after the pin (`jfl_adapter_git`'s
//!   `head_commit`, no spawn): the commit the worktree names then, which the pin's stat of
//!   `HEAD` and its ref has just checked.
//! - **The cached JARs** ([`super::libraries`], PROJ-11) are read by one job beside the loop, once a view is settled.
//! - **The Gradle models** ([`super::models`], PROJ-01) are looked at by another. `jfl/status` tells of them, and an answer rests on
//!   one only while nothing that it rests on has changed ([`GradleModels::still_hold`], PROJ-02).
//! - Every other method is answered as the host's [`super::service::Unwired`] would: `jfl/status`
//!   with the daemon (its views arrive with IDX-13), the rest with an error, never a claim.

use std::collections::BTreeSet;
use std::fs::File;
use std::io::{Read, Write as _};
use std::path::{Path, PathBuf};
use std::sync::Arc;

use jfl_adapter_fs::{FsConfig, FsSourceTree};
use jfl_adapter_git::{GitConfig, GitRepoProbe};
use jfl_adapter_ipc::Call;
use jfl_adapter_store::{Blake3, DiskSummaryStore};
use jfl_application::Sources as _;
use jfl_application::library_report::printable;
use jfl_application::queries::{
    ListName, Listed, MAX_QUERY_BYTES, Missed, Unbound, definition, document_symbols, hover,
    implementations_listed, references_listed, references_name, workspace_symbols,
};
use jfl_application::syntax_indexer::{MAX_SOURCE_BYTES, strip_bom};
use jfl_application::{
    Broken, ClockDeadline, CountingClock, DocumentSymbols, Hover, Pinned, QueryCache, QueryConfig,
    QueryError, ReferencesQuery, ServiceConfig, ServiceError, Standing, Summary, SymbolFilter,
    SymbolQuery, Symbols, ViewService, WorkspaceSymbol,
};
use jfl_domain::{
    Envelope, FileUri, Freshness, IncompleteReason, Location, ObjectId, Position, PositionEncoding,
    PossibleHit, Premise, RelPath, SYMBOLS_UNADDRESSED, View,
};
use jfl_protocol::codec;
use jfl_protocol::envelope::{
    ClaimedCompleteness, Operation, Query, WireLocation, WireRange, WireTarget, WireView,
};
use jfl_protocol::messages::{
    self, DocumentSymbolsParams, DocumentSymbolsResult, HoverResult, Method, NamedPath, NamedPaths,
    PositionParams, ReferenceSummary, ReferencesParams, StatusParams, SymbolKind, SymbolsParams,
    SymbolsResult, ViewStatus, WireCountsReason, WireDocumentSymbol, WireSymbol,
};
use jfl_protocol::rpc::ErrorCode;
use jfl_protocol::{DocumentUri, SCHEMA_VERSION, WireEnvelope};

use super::disk;
use super::libraries::Libraries;
use super::models::GradleModels;
use super::ports::{SystemClock, TokioPool};
use super::service::{
    Beside, Context, Overlay, Service, Working, error_body, result_body, unwired,
};
use super::spelling::OpenDocuments;
use crate::languages::{self, Indexers};

/// The summary store's cap on disk: 2 GiB, about four times the large corpus's summaries.
pub const STORE_CAP: u64 = 2 << 30;

/// The deferred files one background step of a settle reads and publishes (IDX-09d): about
/// 100 ms of reads and parses on the bench VM's four threads (`doc/bench/README.md`), so a frame,
/// SIGTERM or a tick waits at most about that long behind one (a rescan during the settle leaves
/// the deferred files to the slices, IDX-09e). A publish
/// shares the untouched entries with the generation before, so a slice costs what it reads,
/// whatever the view's size.
pub const SETTLE_SLICE: usize = 512;

/// How long one request looks through the files not indexed yet for the name it is about (LSP-09): about as
/// long as a slice, which the others wait for too (`doc/bench/README.md`, "The first references of a new
/// worktree").
pub const SEARCH_SLICE: std::time::Duration = std::time::Duration::from_millis(100);

/// The summaries one background step writes to the store: about 10 to 60 ms of writes on the
/// bench VM (30 to 250 µs each, IDX-09), so a request waits at most that long behind one.
pub const WRITE_SLICE: usize = 256;

/// Where the summary store lives under the state directory.
pub const STORE_DIR: &str = "summaries";

pub(super) type Engine = ViewService<
    FsSourceTree<TokioPool>,
    GitRepoProbe<TokioPool>,
    Indexers<TokioPool>,
    DiskSummaryStore<TokioPool>,
    SystemClock,
    Blake3,
>;

/// The views and their queries, as the daemon serves them.
pub struct Views {
    engine: Engine,
    cache: QueryCache,
    queries: QueryConfig,
    clock: SystemClock,
    /// The views a request has opened: a new one is settled after its first answer.
    opened: BTreeSet<FileUri>,
    /// The views [`Views::warn_once_over_limit`] has warned of.
    over_limit: BTreeSet<FileUri>,
    /// The views [`Views::warn_once_of_unknown_ignores`] has warned of.
    unknown_ignores: BTreeSet<FileUri>,
    settle: bool,
    write_back: bool,
    libraries: Libraries,
    models: GradleModels,
}

impl std::fmt::Debug for Views {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Views")
            .field("opened", &self.opened)
            .field("settle", &self.settle)
            .field("write_back", &self.write_back)
            .finish_non_exhaustive()
    }
}

/// What a request asks, its params read.
enum Asked {
    /// `jfl/definition`, `jfl/hover` or `jfl/implementations`.
    Position(Operation, PositionParams),
    /// `jfl/references`.
    References(ReferencesParams),
    /// `jfl/documentSymbols`.
    DocumentSymbols(DocumentSymbolsParams),
    /// `jfl/symbols`.
    Symbols(SymbolsParams),
}

impl Asked {
    /// The method's params, or the error its call is answered with; `None` for a method these
    /// views do not serve.
    fn read(call: &Call) -> Option<Result<Self, String>> {
        let position = |op| {
            codec::payload_from_value::<PositionParams>(call.params.clone())
                .map(|p| Self::Position(op, p))
                .map_err(|e| e.to_string())
        };
        Some(match call.method.as_str() {
            messages::Definition::NAME => position(Operation::Def),
            messages::Hover::NAME => position(Operation::Hover),
            messages::Implementations::NAME => position(Operation::Impls),
            messages::References::NAME => {
                codec::payload_from_value::<ReferencesParams>(call.params.clone())
                    .map(Self::References)
                    .map_err(|e| e.to_string())
            }
            messages::DocumentSymbols::NAME => {
                codec::payload_from_value::<DocumentSymbolsParams>(call.params.clone())
                    .map(Self::DocumentSymbols)
                    .map_err(|e| e.to_string())
            }
            messages::Symbols::NAME => {
                codec::payload_from_value::<SymbolsParams>(call.params.clone())
                    .map(Self::Symbols)
                    .map_err(|e| e.to_string())
            }
            _ => return None,
        })
    }

    /// The file the request binds to its view, as the client spelled it: the document, or for
    /// workspace symbols a name under the worktree ([`WORKSPACE_PROBE`]).
    fn file(&self) -> Option<FileUri> {
        match self {
            Self::Position(_, p) => Some(p.uri.file().clone()),
            Self::References(p) => Some(p.at.uri.file().clone()),
            Self::DocumentSymbols(p) => Some(p.uri.file().clone()),
            Self::Symbols(p) => {
                let probe = RelPath::new(WORKSPACE_PROBE).ok()?;
                p.worktree.file().join(&probe).ok()
            }
        }
    }

    /// The position asked about, with its encoding and whether to clamp it.
    fn position(&self) -> Option<&PositionParams> {
        match self {
            Self::Position(_, p) => Some(p),
            Self::References(p) => Some(&p.at),
            Self::DocumentSymbols(_) | Self::Symbols(_) => None,
        }
    }

    /// Whether an answer that may be short is refused ([`PositionParams::whole`]).
    fn whole(&self) -> bool {
        match self {
            Self::Position(_, p) => p.whole,
            Self::References(p) => p.at.whole,
            Self::DocumentSymbols(p) => p.whole,
            Self::Symbols(p) => p.whole,
        }
    }

    fn encoding(&self) -> PositionEncoding {
        match self {
            Self::Position(_, p) => p.position_encoding,
            Self::References(p) => p.at.position_encoding,
            Self::DocumentSymbols(p) => p.position_encoding,
            Self::Symbols(p) => p.position_encoding,
        }
    }
}

/// The name under a worktree that `jfl/symbols` binds to the worktree's view: a request binds a
/// file, and the worktree's root is none (its relative path is empty). Never a Java source, so
/// it is no file of the view, and it is not stat'ed: the request names no file
/// ([`ViewService::request_on_view`], LSP-10).
///
/// Pinned by: `tests/daemon.rs::should_bind_the_worktree_s_view_through_the_probe_name_when_its_symbols_are_asked`
/// and `fixtures/lsp/workspace-symbol.jsonl`.
pub const WORKSPACE_PROBE: &str = ".jfl-workspace-symbols";

/// What one query found.
enum Found {
    /// Definition, references or implementations.
    Envelope(Envelope),
    /// With what the user can do for a likely one to be proved ([`HoverResult::to_confirm`]).
    Hover(Hover, Option<String>),
    DocumentSymbols(DocumentSymbols, View),
    Symbols(Symbols),
}

impl Found {
    /// Every URI at or below `from` spelled below `to` ([`Envelope::respelled`]); kept in `from`'s
    /// spelling whole when one cannot be (too long).
    fn respelled(self, from: &FileUri, to: &FileUri) -> Self {
        let spell = |uri: &FileUri| {
            if uri == from || uri.relative_to(from).is_some() {
                uri.respelled(from, to)
            } else {
                Some(uri.clone())
            }
        };
        match self {
            Self::Envelope(envelope) => {
                Self::Envelope(envelope.respelled(from, to).unwrap_or(envelope))
            }
            Self::Hover(hover, to_confirm) => Self::Hover(
                Hover {
                    envelope: hover
                        .envelope
                        .respelled(from, to)
                        .unwrap_or_else(|| hover.envelope.clone()),
                    ..hover
                },
                to_confirm,
            ),
            Self::DocumentSymbols(symbols, view) => {
                let worktree = spell(&view.worktree).unwrap_or_else(|| view.worktree.clone());
                Self::DocumentSymbols(symbols, View { worktree, ..view })
            }
            Self::Symbols(symbols) => {
                let spelled: Option<Vec<WorkspaceSymbol>> = symbols
                    .symbols
                    .iter()
                    .map(|s| {
                        Some(WorkspaceSymbol {
                            location: Location {
                                uri: spell(&s.location.uri)?,
                                range: s.location.range,
                            },
                            ..s.clone()
                        })
                    })
                    .collect();
                match (spelled, spell(&symbols.view.worktree)) {
                    (Some(spelled), Some(worktree)) => Self::Symbols(Symbols {
                        view: View {
                            worktree,
                            ..symbols.view.clone()
                        },
                        symbols: spelled,
                        ..symbols
                    }),
                    _ => Self::Symbols(symbols),
                }
            }
        }
    }

    /// Every location the answer points into: its hits, or its symbols'.
    fn files(&self) -> BTreeSet<&FileUri> {
        match self {
            Self::Envelope(envelope) => hit_files(envelope),
            Self::Hover(hover, _) => hit_files(&hover.envelope),
            Self::DocumentSymbols(..) => BTreeSet::new(),
            Self::Symbols(symbols) => symbols.symbols.iter().map(|s| &s.location.uri).collect(),
        }
    }
}

impl Views {
    /// The views of a daemon whose state directory is `state` (the store under
    /// `state/summaries`, created `0700` by the store), its blocking jobs on `pool`; `owner` names
    /// its cookies (ASCII letters and digits); `libraries` are the caches whose JARs are asked about library types
    /// ([`super::library_roots`]).
    pub fn open(
        state: &Path,
        pool: &TokioPool,
        owner: &str,
        libraries: &[PathBuf],
    ) -> Result<Self, String> {
        let (store, _opened) = DiskSummaryStore::open(
            &state.join(STORE_DIR),
            STORE_CAP,
            Arc::new(CountingClock::default()),
            pool.clone(),
        )
        .map_err(|e| format!("cannot open the summary store: {e}"))?;
        let engine = ViewService::new(
            (
                FsSourceTree::new(pool.clone(), FsConfig::default()),
                GitRepoProbe::new(pool.clone(), GitConfig::default()),
                languages::indexers(pool.clone())?,
                store,
            ),
            SystemClock,
            Blake3::default(),
            ServiceConfig::new(owner),
        );
        let (models, error) = GradleModels::new(pool.clone(), state);
        if let Some(error) = error {
            warn(format_args!(
                "model_script_not_written kind={:?}",
                error.kind()
            ));
        }
        let cache = QueryCache::new(languages::resolvers());
        let libraries = Libraries::new(pool.clone(), libraries);
        libraries.await_in(&cache);
        Ok(Self {
            engine,
            cache,
            queries: QueryConfig::default(),
            clock: SystemClock,
            opened: BTreeSet::new(),
            over_limit: BTreeSet::new(),
            unknown_ignores: BTreeSet::new(),
            settle: false,
            write_back: false,
            libraries,
            models,
        })
    }

    async fn answer_call(&mut self, call: &Call, context: &Context<'_>) -> Vec<u8> {
        let id = call.id.clone();
        self.libraries.take(&self.cache);
        self.take_models();
        let asked = match Asked::read(call) {
            None => return unwired(call, context, |params| self.beside(params)),
            Some(Err(e)) => return error_body(Some(id), ErrorCode::InvalidParams, &e),
            Some(Ok(asked)) => asked,
        };
        let modified = |id| {
            error_body(
                Some(id),
                ErrorCode::ContentModified,
                "an open document differs from the file on disk, which is what is indexed: \
                 save it, or ask again once the disk holds it (plan §4.4)",
            )
        };
        // Open documents by spelling or canonical path (FND-17): whatever the spellings, a
        // modified one is found.
        let open = OpenDocuments::new(context.overlays);
        let Some(file) = asked.file() else {
            return error_body(
                Some(id),
                ErrorCode::InvalidParams,
                "the worktree's path is too long",
            );
        };
        if !matches!(asked, Asked::Symbols(_)) && overlay_differs(&open, &file) {
            return modified(id);
        }
        let found = self.query(&asked, &file).await;
        self.write_back = true;
        // A hit in an open document the disk does not hold would be placed by the disk's
        // positions in a text the client does not have: refused like the request's own file.
        if let Ok(found) = &found
            && !open.is_empty()
            && found.files().into_iter().any(|f| overlay_differs(&open, f))
        {
            return modified(id);
        }
        match (found, &asked) {
            (Ok(Found::Envelope(envelope)), _) => {
                let query = match &asked {
                    Asked::Position(op, p) => Some(Query {
                        op: *op,
                        uri: p.uri.clone(),
                        line: p.line,
                        col: p.col,
                    }),
                    Asked::References(p) => Some(Query {
                        op: Operation::Refs,
                        uri: p.at.uri.clone(),
                        line: p.at.line,
                        col: p.at.col,
                    }),
                    Asked::DocumentSymbols(_) | Asked::Symbols(_) => None,
                };
                result_body(
                    id,
                    &WireEnvelope::from_domain(&envelope, query).for_peer(context.peer),
                )
            }
            (Ok(Found::Hover(found, to_confirm)), _) => {
                let mut result = hover_result(&found);
                result.to_confirm = to_confirm;
                result.references = result.references.map(|r| r.for_peer(context.peer));
                result_body(id, &result)
            }
            (Ok(Found::DocumentSymbols(symbols, view)), Asked::DocumentSymbols(p)) => {
                result_body(id, &document_symbols_result(&symbols, &view, &p.uri))
            }
            (Ok(Found::Symbols(symbols)), _) => result_body(id, &symbols_result(&symbols)),
            (Ok(Found::DocumentSymbols(..)), _) => error_body(
                Some(id),
                ErrorCode::InternalError,
                "an answer of another method",
            ),
            (Err((code, message)), _) => error_body(Some(id), code, &message),
        }
    }

    async fn query(
        &mut self,
        asked: &Asked,
        asked_file: &FileUri,
    ) -> Result<Found, (ErrorCode, String)> {
        // Bound by its canonical path, answered in the request's spelling of the root (FND-17).
        let file = super::spelling::canonical(asked_file).unwrap_or_else(|| asked_file.clone());
        let answer = match asked {
            Asked::Symbols(_) => self.engine.request_on_view(&file).await,
            _ => self.engine.request(&file).await,
        };
        self.let_go();
        let mut answer = answer.map_err(|e| match e {
            ServiceError::NotInWorktree => (ErrorCode::NotInWorktree, e.to_string()),
            other => (ErrorCode::InternalError, other.to_string()),
        })?;
        // Again when a slice failed and stopped the settle: one try per question, never a loop.
        if self.opened.insert(answer.view.clone()) || self.engine.unread(&answer.view) > 0 {
            self.settle = true;
        }
        self.warn_once_over_limit(&answer);
        self.warn_once_of_unknown_ignores(&answer.view);
        if let Some(why) = self.engine.take_unwatched(&answer.view) {
            warn(format_args!("{} reason={}", why.event, why.reason));
        }
        let head = self.head_of(&file);
        self.libraries.asked(&answer.view, head);
        self.models.asked(&answer.view);
        answer.source_sets = answer
            .look
            .and_then(|look| self.models.source_sets(&answer.view, look));
        let pending = self
            .engine
            .registry()
            .view(&answer.view)
            .map_or(0, |v| u32::try_from(v.dirty.len()).unwrap_or(u32::MAX));
        // When the generation was reconciled is not recorded yet: `None`, never a guess.
        let freshness = Freshness {
            synced_at: None,
            pending_events: pending,
        };
        let encoding = asked.encoding();
        let mut position = asked
            .position()
            .map_or(Position::new(0, 0), |p| Position::new(p.line, p.col));
        if asked.position().is_some_and(|p| p.clamp)
            && let Some(clamped) = self.clamped(&answer, position, encoding).await
        {
            position = clamped;
        }
        let whole = asked.whole();
        let pinned = Pinned {
            answer: &answer,
            head,
            freshness,
        };
        let unindexed = if whole {
            self.unindexed(&pinned, asked, position).await
        } else {
            None
        };
        if unindexed.is_none()
            && let Some(reason) = self.unindexable(&pinned, asked, position).await
        {
            answer.completeness = answer.completeness.clone().and(reason);
        }
        let pinned = Pinned {
            answer: &answer,
            head,
            freshness,
        };
        // Not asked: `unindexed` is the answer.
        let (mut found, mut missed) = if unindexed.is_some() {
            (Err(QueryError::NotInGeneration), Missed::Nothing)
        } else {
            self.find(asked, &pinned, position).await
        };
        let mut rests = answer.source_sets.is_some();
        if let Some(sets) = answer.source_sets.take_if(|sets| sets.said())
            && !self.models.still_hold(&answer.view, &sets).await
        {
            rests = false;
            self.libraries.again(&answer.view);
            // Something that the build's model rests on changed where nothing tells of it.
            let pinned = Pinned {
                answer: &answer,
                head,
                freshness,
            };
            if unindexed.is_none() {
                (found, missed) = self.find(asked, &pinned, position).await;
            }
        }
        if let Ok(Found::Hover(hover, to_confirm)) = &mut found {
            let waits = |hit: &PossibleHit| hit.why == Premise::StandardLayout.why();
            let asks_the_build = hover.envelope.likely_definition().iter().any(waits);
            *to_confirm = asks_the_build
                .then(|| {
                    self.models.to_confirm(
                        &answer.view,
                        &answer.path,
                        rests && !self.libraries.is_reading(),
                    )
                })
                .flatten();
        }
        let missed = match (&mut found, asked) {
            (Ok(Found::Symbols(symbols)), Asked::Symbols(p)) if whole => {
                self.unfound(&answer, symbols, &p.query).await
            }
            (Ok(Found::DocumentSymbols(symbols, _)), _) => symbols.missed,
            _ => missed,
        };
        let id = answer.id;
        let unread = self.engine.unread(&answer.view);
        let respell = super::spelling::client_root(asked_file, &answer.view)
            .map(|to| (answer.view.clone(), to));
        drop(answer);
        // The pin is let go whatever the query found; a registry that refuses is this service's
        // defect, and the answer stands.
        let _released = self.engine.finish(id);
        if let Some(message) = unindexed {
            return Err((ErrorCode::Indexing, message));
        }
        if whole && let Some((code, mut why)) = refused(missed, unread) {
            if missed == Missed::Unindexed
                && let Ok(Found::Symbols(symbols)) = &found
            {
                why.push_str(&like_it(symbols));
            }
            return Err((code, why));
        }
        let found = match respell {
            Some((from, to)) => found.map(|found| found.respelled(&from, &to)),
            None => found,
        };
        found.map_err(|e| {
            if whole
                && matches!(asked, Asked::DocumentSymbols(_))
                && matches!(e, QueryError::NotInGeneration)
            {
                let why = "the file asked about is not one that jfl indexes, or is deleted";
                return (ErrorCode::NoList, why.to_owned());
            }
            let code = match e {
                QueryError::NoSymbol => ErrorCode::NoSymbol,
                QueryError::Position(_) => ErrorCode::PositionOutOfRange,
                QueryError::NotInGeneration | QueryError::Changed => ErrorCode::ContentModified,
            };
            (code, e.to_string())
        })
    }

    /// What `asked` finds in `pinned`, and what it missed.
    async fn find(
        &self,
        asked: &Asked,
        pinned: &Pinned<'_>,
        position: Position,
    ) -> (Result<Found, QueryError>, Missed) {
        let (answer, encoding) = (pinned.answer, asked.encoding());
        let sources = self.engine.sources();
        let (queries, cache, clock) = (&self.queries, &self.cache, &self.clock);
        let budget = match asked {
            Asked::Position(Operation::Def | Operation::Hover, _) => queries.definition_budget,
            Asked::Symbols(_) => queries.symbols_budget,
            _ => queries.references_budget,
        };
        let deadline = ClockDeadline::new(clock, budget);
        let mut missed = Missed::Nothing;
        let mut listed = |listed: Listed| {
            missed = listed.missed;
            Found::Envelope(listed.envelope)
        };
        let found = match asked {
            Asked::Position(Operation::Hover, _) => hover(
                pinned, &sources, position, encoding, queries, &deadline, cache,
            )
            .await
            .map(|hover| Found::Hover(hover, None)),
            Asked::Position(Operation::Impls, _) => implementations_listed(
                pinned, &sources, position, encoding, queries, &deadline, cache,
            )
            .await
            .map(&mut listed),
            Asked::Position(..) => definition(
                pinned, &sources, position, encoding, queries, &deadline, cache,
            )
            .await
            .map(Found::Envelope),
            Asked::References(p) => {
                let query = ReferencesQuery {
                    position,
                    exact_only: p.exact_only,
                    include_declaration: p.include_declaration,
                    proximity: p.proximity,
                };
                references_listed(pinned, &sources, query, encoding, queries, &deadline, cache)
                    .await
                    .map(&mut listed)
            }
            Asked::DocumentSymbols(_) => {
                let view = View {
                    worktree: answer.view.clone(),
                    head: pinned.head,
                    generation: answer.generation.generation,
                };
                document_symbols(pinned, &sources, encoding)
                    .await
                    .map(|symbols| Found::DocumentSymbols(symbols, view))
            }
            Asked::Symbols(p) => {
                let query = SymbolQuery {
                    text: &p.query,
                    filter: p.kind.map(|k| match k {
                        messages::SymbolFilter::Type => SymbolFilter::Type,
                        messages::SymbolFilter::Method => SymbolFilter::Method,
                        messages::SymbolFilter::Field => SymbolFilter::Field,
                    }),
                    limit: p.limit.and_then(|l| usize::try_from(l).ok()),
                };
                Ok(Found::Symbols(
                    workspace_symbols(pinned, &sources, query, encoding, queries, &deadline, cache)
                        .await,
                ))
            }
        };
        (found, missed)
    }
}

impl Views {
    /// Why the list `asked` for cannot be whole yet, for [`PositionParams::whole`]; `None` when no file
    /// that may hold a hit is left to index. References wait for the files that may write the target's name,
    /// which the settle then reads first ([`ViewService::unread_naming`]). Those of a field that may have generated
    /// accessors ([`ListName::Accessed`]) and implementations wait for every
    /// file: a subtype of a subtype writes neither the target's name nor one known before it is read. A
    /// symbol search waits for the files called by the name, which are read next, and what else it waits for
    /// depends on what it finds ([`Views::unfound`]).
    ///
    /// A name that could not be looked up in time is not known, never "nothing left": every file then may
    /// hold a hit.
    ///
    /// Pinned by: `tests/daemon.rs::should_refuse_a_list_as_indexing_until_every_file_that_names_the_target_is_read_when_whole_is_asked`,
    /// `views::tests::should_wait_for_every_file_when_the_references_of_a_field_with_accessors_are_asked`,
    /// `views::tests::should_send_no_short_list_when_every_lookup_runs_out_of_time` and
    /// `views::tests::should_wait_for_each_file_called_by_the_name_when_one_of_them_was_read`.
    async fn unindexed(
        &mut self,
        pinned: &Pinned<'_>,
        asked: &Asked,
        position: Position,
    ) -> Option<String> {
        let view = &pinned.answer.view;
        let waits_for = match asked {
            _ if self.engine.unread(view) == 0 => return None,
            Asked::Position(Operation::Impls, _) => self.engine.unread(view),
            Asked::Symbols(p) => self.engine.unread_called(view, &p.query),
            Asked::References(p) => {
                let deadline = ClockDeadline::new(&self.clock, self.queries.definition_budget);
                let sources = self.engine.sources();
                let name = references_name(
                    pinned,
                    &sources,
                    position,
                    asked.encoding(),
                    &self.queries,
                    &deadline,
                    &self.cache,
                );
                let name = name.await;
                let name = if p.exact_only {
                    name.map(ListName::of_exact)
                } else {
                    name
                };
                match name {
                    Ok(ListName::Name(name)) => {
                        let deadline = ClockDeadline::new(&self.clock, SEARCH_SLICE);
                        self.engine.unread_naming(view, &name, &deadline).await
                    }
                    Ok(ListName::FileOnly) => return None,
                    Ok(
                        ListName::Accessed { .. }
                        | ListName::Unknown(Unbound::Deadline | Unbound::Unread),
                    )
                    | Err(QueryError::Changed) => self.engine.unread(view),
                    // The query itself refuses these, however much is indexed.
                    Ok(ListName::Unknown(Unbound::NotIndexable | Unbound::NoResolver))
                    | Err(
                        QueryError::NoSymbol
                        | QueryError::Position(_)
                        | QueryError::NotInGeneration,
                    ) => return None,
                }
            }
            // An outline is of a file the request itself reads; the others are not lists.
            Asked::Position(
                Operation::Def
                | Operation::Refs
                | Operation::Hover
                | Operation::Calls
                | Operation::Other,
                _,
            )
            | Asked::DocumentSymbols(_) => return None,
        };
        (waits_for > 0).then(|| {
            format!(
                "the worktree is still being indexed: {waits_for} files that may hold a hit are not read yet"
            )
        })
    }
}

impl Views {
    /// What a search for `query` missed that found `symbols`, for [`SymbolsParams::whole`]. An agent reads
    /// "nothing found" as "does not exist", and a list without the name it asked for the same way. So while
    /// files are not read yet:
    ///
    /// - the very name found: sent, with [`IncompleteReason::NotSearchedYet`]. The question is answered; another
    ///   declaration of the same name may be missing. Refused, it would send the agent to a text search for
    ///   what is already found, for as long as the worktree is being indexed.
    /// - otherwise not sent: the files that may write the name are read first. The refusal names some of the
    ///   names like it that were found ([`like_it`]).
    /// - an empty query asks for no name, and is sent whatever was found, with the same reason. It waits only
    ///   while nothing was.
    ///
    /// With every file read, a list with a symbol is sent. For an empty one the files that are not searched are
    /// looked through for the name, so that "nothing" is refused only when one of them may declare it, and not at
    /// every miss in a repository that has such files.
    ///
    /// Pinned by: `views::tests::should_never_send_an_empty_search_of_a_view_not_wholly_read_when_whole_is_asked`
    /// and `views::tests::should_refuse_an_empty_search_only_when_a_file_not_searched_writes_the_name`.
    async fn unfound(
        &mut self,
        answer: &jfl_application::Answer,
        symbols: &mut Symbols,
        query: &str,
    ) -> Missed {
        if symbols.missed != Missed::Nothing {
            return symbols.missed;
        }
        let deadline = ClockDeadline::new(&self.clock, SEARCH_SLICE);
        let count = |files: usize| u32::try_from(files).unwrap_or(u32::MAX);
        let mut listed = symbols.symbols.iter().filter(|s| s.symbol.is_some());
        let unread = self.engine.unread(&answer.view);
        if unread > 0 {
            if listed.any(|s| query.is_empty() || s.name == query) {
                let reason = IncompleteReason::NotSearchedYet {
                    files: count(unread),
                };
                symbols.completeness = symbols.completeness.clone().and(reason);
                return Missed::Nothing;
            }
            if !query.is_empty() {
                // Only so that they are read next: this answer waits for every file.
                let look = self.engine.unread_naming(&answer.view, query, &deadline);
                let _left = look.await;
            }
            return Missed::Unindexed;
        }
        if listed.next().is_some() {
            return Missed::Nothing;
        }
        if !symbols.symbols.is_empty() {
            return Missed::Unaddressed(count(symbols.symbols.len()));
        }
        if query.is_empty() {
            return Missed::Nothing;
        }
        let files = self.engine.unsearched_naming(answer, query, &deadline);
        match files.await {
            0 => Missed::Nothing,
            files => Missed::Unsearched(count(files)),
        }
    }
}

impl Views {
    /// That files which may write the name `asked` about cannot be indexed, for references; `None` when there
    /// are none, or while the view is still being indexed (its files may yet turn out to be).
    ///
    /// Pinned by: `tests/daemon.rs::should_say_so_when_a_file_that_uses_the_target_cannot_be_indexed`.
    async fn unindexable(
        &self,
        pinned: &Pinned<'_>,
        asked: &Asked,
        position: Position,
    ) -> Option<IncompleteReason> {
        let answer = pinned.answer;
        let partly =
            |r: &IncompleteReason| matches!(r, IncompleteReason::ModulePartlyIndexed { .. });
        if !matches!(asked, Asked::References(_))
            || self.engine.unread(&answer.view) > 0
            || !answer.completeness.reasons().iter().any(partly)
        {
            return None;
        }
        let deadline = ClockDeadline::new(&self.clock, self.queries.definition_budget);
        let sources = self.engine.sources();
        let (queries, cache) = (&self.queries, &self.cache);
        let encoding = asked.encoding();
        let name = references_name(
            pinned, &sources, position, encoding, queries, &deadline, cache,
        );
        // With no name, the view's own reason stands: some of its files are not indexed.
        let names = match name.await {
            Ok(ListName::Name(name)) => vec![name],
            Ok(ListName::Accessed { field, accessors }) => {
                field.into_iter().chain(accessors).collect()
            }
            _ => return None,
        };
        let deadline = ClockDeadline::new(&self.clock, SEARCH_SLICE);
        let files = self.engine.unindexable_naming(answer, &names, &deadline);
        let files = u32::try_from(files.await).unwrap_or(u32::MAX);
        (files > 0).then_some(IncompleteReason::NamedInUnindexable { files })
    }
}

/// Why a list that `missed` hits is not sent when a whole one was asked for, `unread` files of its view not
/// indexed yet; `None` when it missed none. [`ErrorCode::Indexing`] only where asking again helps: the index
/// has something left to catch up with, so such refusals end. The words say what is missing; the carrier adds
/// what to do instead.
///
/// Pinned by: `views::tests::should_ask_again_only_while_the_index_catches_up_when_a_list_missed_hits`.
pub(super) fn refused(missed: Missed, unread: usize) -> Option<(ErrorCode, String)> {
    let lasting = |why: &str| Some((ErrorCode::NoList, why.to_owned()));
    match missed {
        Missed::Nothing => None,
        Missed::Stale(files) => Some((
            ErrorCode::Indexing,
            format!("{files} of the files that hold a hit changed while the list was made"),
        )),
        Missed::Deadline | Missed::Unbound(Unbound::Deadline) if unread > 0 => Some((
            ErrorCode::Indexing,
            format!(
                "the worktree is still being indexed ({unread} files are not read yet), and the list was not made in time"
            ),
        )),
        Missed::Deadline => lasting(
            "not every file that may hold a hit was read in time, so the list would be short",
        ),
        Missed::Unbound(Unbound::Deadline) => {
            lasting("what the name at the position is was not found in time")
        }
        Missed::Unbound(Unbound::Unread) => Some((
            ErrorCode::Indexing,
            "the file asked about is not read yet".to_owned(),
        )),
        Missed::Unbound(Unbound::NotIndexable) => lasting(
            "the file asked about cannot be indexed (not UTF-8, too large or unreadable), so nothing was looked for",
        ),
        Missed::Unbound(Unbound::NoResolver) => {
            lasting("no names are resolved in the language of the file asked about")
        }
        Missed::NotDeclared => lasting(
            "the name at the position is not declared in the indexed sources, and no implementation was found by its name",
        ),
        Missed::OtherLanguages(files) => Some((
            ErrorCode::NoList,
            format!(
                "no implementation was found in Java, but {files} files in other languages (Kotlin, Groovy) seem to extend the type or a subtype of it"
            ),
        )),
        Missed::Unindexed => Some((
            ErrorCode::Indexing,
            format!(
                "the worktree is still being indexed ({unread} files are not read yet), and no declaration of exactly that name was found yet"
            ),
        )),
        Missed::Unsearched(files) => Some((
            ErrorCode::NoList,
            format!(
                "nothing by that name is declared in the Java files searched, but files that are not searched, or not in full, may write it: {files} (another language, syntax errors, not UTF-8 or too large)"
            ),
        )),
        Missed::Unaddressed(count) => {
            Some((ErrorCode::NoList, format!("{count} {SYMBOLS_UNADDRESSED}")))
        }
        Missed::QueryTooLong => Some((
            ErrorCode::NoList,
            format!(
                "the query is longer than {MAX_QUERY_BYTES} bytes, and nothing was searched for it"
            ),
        )),
    }
}

/// The most names like the one searched for that a refusal has, and the most characters of each name and path:
/// an agent pays for them in tokens, and both are the repository's text.
const LIKE_IT: usize = 5;
const LIKE_IT_CHARS: usize = 200;

/// What a refused search says of the names it did find, so that one for a prefix is no dead end: the best of
/// them, each with its file and line. Empty when it found none.
///
/// Pinned by: `views::tests::should_name_five_at_most_of_the_names_found_when_the_very_name_was_not`.
fn like_it(symbols: &Symbols) -> String {
    let cut = |text: &str| -> String {
        let mut cut: String = text.chars().take(LIKE_IT_CHARS).collect();
        if cut.len() < text.len() {
            cut.push('…');
        }
        cut
    };
    let named = symbols.symbols.iter().take(LIKE_IT).map(|s| {
        let (uri, line) = (&s.location.uri, s.location.range.start().line());
        let path = uri.relative_to(&symbols.view.worktree);
        let path = path.as_ref().map_or(uri.path(), RelPath::as_str);
        format!(
            "{} ({}:{})",
            cut(&s.name),
            cut(path),
            line.saturating_add(1)
        )
    });
    let named: Vec<String> = named.collect();
    let more = symbols.symbols.len().saturating_sub(named.len());
    match (named.is_empty(), more) {
        (true, _) => String::new(),
        (false, 0) => format!("; names like it so far: {}", named.join(", ")),
        (false, more) => format!(
            "; names like it so far: {} and {more} more",
            named.join(", ")
        ),
    }
}

/// Writes a warning to the daemon's log. One that cannot be written (a full disk) is lost, where
/// `eprintln!` would panic and take the answer with it.
fn warn(event: core::fmt::Arguments<'_>) {
    let _lost = writeln!(std::io::stderr(), "jfl daemon: WARN {event}");
}

/// The view in `jfl/status`, of a worktree at `head`.
///
/// Pinned by: `views::tests::should_say_how_much_of_each_view_is_read_and_never_complete_when_the_status_is_asked_for`.
fn view_status(standing: Standing, head: Option<ObjectId>) -> ViewStatus {
    let because = standing.because.iter().map(ToString::to_string);
    ViewStatus {
        view: WireView {
            head,
            generation: standing.generation.0,
            worktree: standing.root.into(),
        },
        files: standing.files,
        indexed: standing.indexed,
        stale: standing.stale,
        pending_events: standing.pending,
        completeness: ClaimedCompleteness::incomplete(super::status::NOT_ASKED, because),
        syntax_errors: (standing.broken.files > 0).then(|| named_broken(&standing.broken)),
    }
}

/// The files with a syntax error in `jfl/status`, each with where to look for the error (PREC-25).
///
/// Pinned by: `views::tests::should_name_the_files_with_a_syntax_error_until_they_are_mended_when_the_status_is_asked_for`.
fn named_broken(broken: &Broken) -> NamedPaths {
    let named = broken.first.iter().map(|(path, line)| NamedPath {
        path: printable(path.as_str()),
        because: match line {
            Some(line) => format!(
                "it has no diagnostic: what starts on line {} may not stand there, as after a misplaced brace",
                line.saturating_add(1)
            ),
            None => "it has a diagnostic".to_owned(),
        },
    });
    let first: Vec<NamedPath> = named.collect();
    let named = u32::try_from(first.len()).unwrap_or(u32::MAX);
    NamedPaths {
        more: broken.files.saturating_sub(named),
        first,
    }
}

impl Views {
    /// What `jfl/status` says beside the daemon itself. The models are looked at again after it.
    fn beside(&mut self, asked: &StatusParams) -> Beside {
        self.models.all_asked();
        let one = asked.worktree.as_ref().map(DocumentUri::file);
        let views = self.engine.standing().into_iter();
        let views = views.filter(|view| one.is_none_or(|root| *root == view.root));
        let views = views.map(|view| {
            let head = self.head_of(&view.root);
            view_status(view, head)
        });
        Beside {
            views: views.collect(),
            libraries: self.libraries.status(),
            models: Some(self.models.status(asked.worktree.as_ref())),
        }
    }

    /// The commit that the worktree of `file` names now, read from its files.
    fn head_of(&self, file: &FileUri) -> Option<ObjectId> {
        let worktree = self.engine.ports().1.resolve_blocking(file).ok()??;
        let id = jfl_adapter_git::snapshot::head_commit(&worktree).ok()??;
        ObjectId::parse(id.as_str()).ok()
    }

    /// Looks at the models of the views that were asked about, if it is time.
    fn look_at_models(&mut self) {
        let engine = &mut self.engine;
        self.models.start(|root| engine.look_start(root));
    }

    /// Takes what a look found, before the request or the tick at hand.
    fn take_models(&mut self) {
        let engine = &mut self.engine;
        let mut looked = Vec::new();
        self.models.take(|root, mark, looked_at| {
            looked.push(root.clone());
            engine.look_end(root, mark, looked_at)
        });
        for view in looked {
            if let Some(jars) = self.models.jars(&view) {
                self.libraries.named(&view, jars);
            }
        }
    }

    /// Drops what is kept here for the views closed since the last call: before a view opened again
    /// at the same path is taken for one already settled.
    fn let_go(&mut self) {
        for root in self.engine.take_closed() {
            self.opened.remove(&root);
            self.over_limit.remove(&root);
            self.unknown_ignores.remove(&root);
            self.cache.forget(&root);
            self.libraries.forget(&root);
            self.models.forget(&root);
        }
    }

    /// Writes to the daemon's log (its stderr, fnd §5; no tracing subscriber is installed yet) that
    /// more of a view can change unheard than a pin checks: once per view for as long as it is
    /// open, never once per request.
    fn warn_once_over_limit(&mut self, answer: &jfl_application::Answer) {
        for reason in answer.completeness.reasons() {
            if let IncompleteReason::UnheardPathsOverLimit {
                paths,
                largest,
                of_largest,
                limit,
            } = reason
                && self.over_limit.insert(answer.view.clone())
            {
                warn(format_args!(
                    "unheard_paths_over_limit paths={paths} limit={limit} largest={largest:?} \
                     of_largest={of_largest}"
                ));
            }
        }
    }

    /// Writes to the daemon's log that rules of a view's ignore files are not known, so that what they
    /// hide is listed: once per view, however often it is listed.
    ///
    /// Pinned by: `tests/daemon.rs::should_warn_once_and_answer_when_a_gitignore_is_too_long`.
    fn warn_once_of_unknown_ignores(&mut self, view: &FileUri) {
        let files = self.engine.unknown_ignores(view);
        if files > 0 && self.unknown_ignores.insert(view.clone()) {
            warn(format_args!("ignore_rules_unknown files={files}"));
        }
    }

    /// `position` with a column past its line's end moved to the end (`PositionParams::clamp`,
    /// LSP 3.17), on the text of the request's file the pinned generation holds; `None` when that
    /// text cannot be read (the query then refuses or finds the file changed).
    async fn clamped(
        &self,
        answer: &jfl_application::Answer,
        position: Position,
        encoding: jfl_domain::PositionEncoding,
    ) -> Option<Position> {
        let entry = answer.generation.index.get(&answer.path)?;
        let Some(Summary::Indexed { key, .. }) = &entry.summary else {
            return None;
        };
        let text = self
            .engine
            .sources()
            .text(&answer.view, &answer.path, key)
            .await?;
        text.lines.clamp(position, encoding).ok()
    }
}

impl Service for Views {
    fn answer<'a>(&'a mut self, call: &'a Call, context: &'a Context<'a>) -> Working<'a, Vec<u8>> {
        Box::pin(self.answer_call(call, context))
    }

    fn tick(&mut self) {
        // It fails only if the registry refuses what it allowed: a defect, and the views are looked at
        // again on the next tick.
        let _closed = self.engine.close_gone();
        self.let_go();
        self.libraries.take(&self.cache);
        self.take_models();
        if !self.settle && !self.write_back {
            self.look_at_models();
        }
    }

    fn background(&mut self) -> Option<Working<'_, ()>> {
        if self.settle {
            return Some(Box::pin(async move {
                // One slice per step; a slice that fails stops the settle, and its view stays
                // partly indexed and says so.
                let more = self.engine.settle(SETTLE_SLICE).await;
                self.settle = matches!(more, Ok(true));
                self.write_back = true;
            }));
        }
        if self.write_back {
            return Some(Box::pin(async move {
                let waiting = self.engine.write_back(WRITE_SLICE).await;
                self.write_back = waiting > 0;
            }));
        }
        self.libraries.start(&self.engine, self.cache.resolvers());
        self.look_at_models();
        None
    }
}

/// `jfl/hover`'s result for what [`hover`] found: the first declaration described, and the
/// status line's reasons when the target is unresolved. The reference summary arrives with
/// IDX-11.
pub(super) fn hover_result(found: &Hover) -> HoverResult {
    let envelope = &found.envelope;
    let first = found.declarations.first();
    let target = envelope.target().map(WireTarget::from);
    HoverResult {
        schema_version: SCHEMA_VERSION,
        position_encoding: envelope.position_encoding(),
        view: WireView::from(envelope.view()),
        range: found.range.map(WireRange),
        signature: first.map(|d| d.signature.clone()),
        documentation: first.and_then(|d| d.documentation.clone()),
        to_confirm: None,
        module: Some(found.module.to_string()),
        references: found.references.as_ref().map(|r| ReferenceSummary {
            exact: r.exact,
            possible: r.possible,
            unread: (r.unread > 0).then_some(r.unread),
            unconfirmed: (r.unconfirmed > 0).then_some(r.unconfirmed),
            complete: r.complete,
            reasons: r
                .reasons
                .iter()
                .map(|r| WireCountsReason {
                    why: r.reason.to_string(),
                    passing: r.passing,
                })
                .collect(),
            not_covered: r.not_covered.iter().map(ToString::to_string).collect(),
        }),
        unresolved: found.unresolved(),
        target,
        status: Some(found.status_line()),
    }
}

/// `jfl/documentSymbols`' result: the declarations of `uri` in source order, each after its
/// parent (by index).
pub(super) fn document_symbols_result(
    symbols: &DocumentSymbols,
    view: &View,
    uri: &DocumentUri,
) -> DocumentSymbolsResult {
    DocumentSymbolsResult {
        schema_version: SCHEMA_VERSION,
        position_encoding: symbols.position_encoding,
        view: WireView::from(view),
        uri: uri.clone(),
        symbols: symbols
            .symbols
            .iter()
            .map(|s| WireDocumentSymbol {
                name: s.name.clone(),
                kind: SymbolKind::from(s.kind),
                symbol: s.symbol.as_ref().map(ToString::to_string),
                detail: s.detail.clone(),
                range: WireRange(s.range),
                selection_range: WireRange(s.selection),
                parent: s.parent.and_then(|p| u32::try_from(p).ok()),
            })
            .collect(),
        completeness: ClaimedCompleteness::from(&symbols.completeness),
    }
}

/// `jfl/symbols`' result. A declaration with no `SymbolId` (one the summary cannot address) has
/// no wire form: it is left out, and the answer says how many (`SymbolsUnaddressed`, a reason
/// string on the wire, additive like every reason), never that a cap cut them.
///
/// Pinned by: `views::tests::should_say_unaddressed_not_capped_when_a_symbol_has_no_id`.
pub(super) fn symbols_result(symbols: &Symbols) -> SymbolsResult {
    let listed: Vec<WireSymbol> = symbols
        .symbols
        .iter()
        .filter_map(|s| {
            Some(WireSymbol {
                symbol: s.symbol.as_ref()?.to_string(),
                kind: SymbolKind::from(s.kind),
                location: WireLocation::from(&s.location),
            })
        })
        .collect();
    let mut completeness = symbols.completeness.clone();
    let left_out = symbols.symbols.len().saturating_sub(listed.len());
    if left_out > 0 {
        completeness = completeness.and(IncompleteReason::SymbolsUnaddressed {
            count: u32::try_from(left_out).unwrap_or(u32::MAX),
        });
    }
    SymbolsResult {
        schema_version: SCHEMA_VERSION,
        position_encoding: symbols.position_encoding,
        view: WireView::from(&symbols.view),
        symbols: listed,
        completeness: ClaimedCompleteness::from(&completeness),
    }
}

/// The files of every hit of `envelope`, `exact` and `possible`, each once.
///
/// Pinned by: `fixtures/lsp/document-sync.jsonl` (Greeter.java open with lines inserted, a
/// definition from Main.java) and, whatever the spellings,
/// `tests/daemon.rs::should_refuse_a_hit_in_a_modified_document_when_it_was_opened_through_a_link`,
/// `tests/daemon.rs::should_refuse_a_hit_in_a_modified_document_when_the_request_goes_through_a_link_inside_the_worktree`
/// and `tests/daemon.rs::should_refuse_a_hit_in_a_modified_document_when_a_link_leads_from_another_worktree`.
fn hit_files(envelope: &Envelope) -> BTreeSet<&FileUri> {
    envelope
        .exact()
        .iter()
        .map(|l| &l.uri)
        .chain(envelope.possible().iter().map(|p| &p.location.uri))
        .collect()
}

/// Whether the client's open document `file` holds another text than the file on disk, and the
/// disk was not written since the client said that text (plan §4.4: then the disk wins).
fn overlay_differs(open: &OpenDocuments<'_, Overlay>, file: &FileUri) -> bool {
    let Some(overlay) = open.get(file) else {
        return false;
    };
    let path = Path::new(file.path());
    let Ok(meta) = std::fs::metadata(path) else {
        // No file: the buffer is the only text, and the index holds none of it.
        return true;
    };
    if disk::of(&meta) != overlay.disk {
        return false;
    }
    let limit = u64::try_from(MAX_SOURCE_BYTES.saturating_add(4)).unwrap_or(u64::MAX);
    let mut bytes = Vec::new();
    let read = File::open(path).and_then(|file| file.take(limit).read_to_end(&mut bytes));
    read.is_err() || strip_bom(&bytes) != overlay.text.as_bytes()
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use jfl_protocol::messages::ServerInfo;
    use jfl_protocol::rpc::RequestId;

    use super::*;
    use jfl_application::WorkspaceSymbol;
    use jfl_domain::{
        Completeness, DeclKind, FileUri, Generation, Location, Position, Range, View,
    };
    use jfl_testkit::contracts::library_indexer::{ClassFile, Member};
    use jfl_testkit::fixtures::jar;

    /// How long the look a tick sends may take to come back.
    const LET_GO: std::time::Duration = std::time::Duration::from_secs(30);

    #[test]
    fn should_keep_nothing_of_a_view_when_its_worktree_is_deleted_and_the_tick_comes() {
        // given: a checkout and a nested worktree, each asked about
        let scratch = jfl_testkit::fixtures::ScratchDir::new(&std::env::temp_dir(), "jfl-views");
        let scratch = scratch.unwrap();
        let root = std::fs::canonicalize(scratch.path()).unwrap().join("wt");
        let main = b"package a;\nclass Main {}\n".as_slice();
        let files = [("a/Main.java", main)];
        let repo = jfl_testkit::fixtures::git::Repo::init(&root, &files).unwrap();
        let agent = repo.add_agent_worktree("one").unwrap();
        let runtime = super::super::ports::runtime().unwrap();
        let entered = runtime.enter();
        let pool = TokioPool::current().unwrap();
        let mut views = Views::open(scratch.path(), &pool, "t30", &[]).unwrap();
        drop(entered);
        let server = ServerInfo {
            version: "0.1.0".to_owned(),
            pid: 1,
        };
        let overlays = BTreeMap::new();
        let context = Context {
            server: &server,
            overlays: &overlays,
            peer: jfl_protocol::PROTOCOL_VERSION,
        };
        for root in [root.as_path(), agent.root()] {
            let uri = format!("file://{}/a/Main.java", root.display());
            let call = Call {
                id: RequestId::Number(1),
                method: messages::Definition::NAME.to_owned(),
                params: serde_json::json!({"uri": uri, "line": 1, "col": 6,
                    "position_encoding": "utf-16"}),
            };
            let answer = runtime.block_on(views.answer(&call, &context));
            let answer = String::from_utf8(answer).unwrap();
            assert!(answer.contains("a.Main"), "{answer}");
        }
        views.over_limit.extend(views.opened.clone());
        views.unknown_ignores.extend(views.opened.clone());
        let kept = |views: &Views| {
            let warned = (views.over_limit.len(), views.unknown_ignores.len());
            (views.opened.len(), warned, views.cache.views())
        };
        let before = kept(&views);

        // when: ticks, none of which waits for the look it sends
        std::fs::remove_dir_all(agent.root()).unwrap();
        let let_go = jfl_testkit::poll::wait_until(LET_GO, "the view let go", || {
            views.tick();
            kept(&views) != before
        });

        // then
        let_go.unwrap();
        assert_eq!((before, kept(&views)), ((2, (2, 2), 2), (1, (1, 1), 1)));
    }

    #[test]
    fn should_ask_again_only_while_the_index_catches_up_when_a_list_missed_hits() {
        // given: everything a list can miss, and what is right to say of it while files are not read yet and
        // once all are
        let again = Some(ErrorCode::Indexing);
        let never = Some(ErrorCode::NoList);
        let cases = [
            (Missed::Nothing, [None, None]),
            (Missed::Stale(1), [again, again]),
            (Missed::Deadline, [again, never]),
            (Missed::Unbound(Unbound::Deadline), [again, never]),
            (Missed::Unbound(Unbound::Unread), [again, again]),
            (Missed::Unbound(Unbound::NotIndexable), [never, never]),
            (Missed::Unbound(Unbound::NoResolver), [never, never]),
            (Missed::NotDeclared, [never, never]),
            (Missed::OtherLanguages(1), [never, never]),
            (Missed::Unindexed, [again, again]),
            (Missed::Unsearched(1), [never, never]),
            (Missed::Unaddressed(1), [never, never]),
            (Missed::QueryTooLong, [never, never]),
        ];

        // when
        let said = cases
            .map(|(missed, _)| [9, 0].map(|unread| refused(missed, unread).map(|(code, _)| code)));

        // then
        assert_eq!(said, cases.map(|(_, codes)| codes));
    }

    /// The answer of `views` to a whole list asked for at a use of `Other`, on `a/Main.java` of `root`: the
    /// files of its hits, or its error's code.
    fn list(
        runtime: &tokio::runtime::Runtime,
        views: &mut Views,
        root: &Path,
        method: &str,
    ) -> Result<BTreeSet<String>, i64> {
        let params = serde_json::json!({"uri": format!("file://{}/a/Main.java", root.display()),
            "line": 1, "col": 13, "position_encoding": "utf-16", "whole": true});
        let answer = answered(runtime, views, method, params);
        if let Some(code) = answer["error"]["code"].as_i64() {
            return Err(code);
        }
        let hits = ["exact", "possible"].map(|list| answer["result"][list].as_array().unwrap());
        let file = |hit: &serde_json::Value| {
            let uri = hit["uri"].as_str().unwrap();
            uri.rsplit('/').next().unwrap().to_owned()
        };
        Ok(hits.into_iter().flatten().map(file).collect())
    }

    /// The answer of `views` to `method`.
    fn answered(
        runtime: &tokio::runtime::Runtime,
        views: &mut Views,
        method: &str,
        params: serde_json::Value,
    ) -> serde_json::Value {
        let call = Call {
            id: RequestId::Number(1),
            method: method.to_owned(),
            params,
        };
        let server = ServerInfo {
            version: "0.1.0".to_owned(),
            pid: 1,
        };
        let overlays = BTreeMap::new();
        let context = Context {
            server: &server,
            overlays: &overlays,
            peer: jfl_protocol::PROTOCOL_VERSION,
        };
        let answer = runtime.block_on(views.answer(&call, &context));
        serde_json::from_slice(&answer).unwrap()
    }

    /// The views of a daemon that was asked nothing yet, over a worktree of `files`: where that is, and the
    /// directory to keep while they are used.
    fn over(
        runtime: &tokio::runtime::Runtime,
        files: &[(&str, &[u8])],
    ) -> (Views, std::path::PathBuf, jfl_testkit::fixtures::ScratchDir) {
        let scratch = jfl_testkit::fixtures::ScratchDir::new(&std::env::temp_dir(), "jfl-search");
        let scratch = scratch.unwrap();
        let root = std::fs::canonicalize(scratch.path()).unwrap().join("wt");
        let _repo = jfl_testkit::fixtures::git::Repo::init(&root, files).unwrap();
        let entered = runtime.enter();
        let pool = TokioPool::current().unwrap();
        let views = Views::open(scratch.path(), &pool, "t9", &[]).unwrap();
        drop(entered);
        (views, root, scratch)
    }

    #[test]
    fn should_read_the_cached_jars_again_when_the_view_is_at_another_commit() {
        // given
        let library = ("a.jar", None);
        // when
        let imports = read_the_cached_libraries_again(library.0, library.1);
        // then: an import is proved while each JAR is known to have no class of the name
        assert_eq!(imports, [[0, 1], [1, 0], [0, 1]]);
    }

    #[test]
    fn should_prove_an_import_only_while_no_android_archive_has_the_class_when_the_caches_are_read()
    {
        // given: Android's has its classes in a JAR; one of another tool's has them in itself, and javac reads those
        let archives = [Some("classes.jar"), None];
        // when
        let imports = archives.map(|inner| read_the_cached_libraries_again("a.aar", inner));
        // then
        assert_eq!(imports, [[[0, 1], [1, 0], [0, 1]]; 2]);
    }

    /// How an import is known, its proved places and the others: before the caches are read, with a library called `file` that
    /// lacks the class, and with one that has it. Their classes lie in the JAR `inner` where one is named.
    fn read_the_cached_libraries_again(file: &str, inner: Option<&str>) -> Vec<[usize; 2]> {
        const CHECK: &[Member] = &[Member {
            name: "check",
            private: false,
        }];
        let write = |version: &str, cache: &Path, classes: &[ClassFile]| {
            let entry = |class: &ClassFile| jar::Entry::new(class.entry, jar::class(class));
            let mut entries: Vec<jar::Entry> = classes.iter().map(entry).collect();
            if let Some(inner) = inner {
                entries = vec![jar::Entry::new(inner, jar::jar(&entries))];
            }
            let dir = cache.join(version);
            std::fs::create_dir_all(&dir).unwrap();
            std::fs::write(dir.join(file), jar::jar(&entries)).unwrap();
        };
        // a class below a library type, a type that another module imports, and a cache with a version that has no `check`
        let version = |methods| ClassFile {
            entry: "lib/Kept.class",
            name: "lib/Kept",
            supertypes: &["java/lang/Object"],
            fields: &[],
            methods,
            types: &[],
        };
        let text = "package a;\nclass Main extends lib.Kept { void check(Main m) {} void use() { check(this); } }\n";
        let scratch = jfl_testkit::fixtures::ScratchDir::new(&std::env::temp_dir(), "jfl-views");
        let scratch = scratch.unwrap();
        let base = std::fs::canonicalize(scratch.path()).unwrap();
        let (root, cache) = (base.join("wt"), base.join("cache"));
        let files: [(&str, &[u8]); 3] = [
            ("a/Main.java", text.as_bytes()),
            ("m/src/p/T.java", b"package p;\npublic class T {}\n"),
            ("n/src/q/U.java", b"package q;\nimport p.T;\nclass U {}\n"),
        ];
        let copy = ClassFile {
            entry: "p/T.class",
            name: "p/T",
            ..version(&[])
        };
        let repo = jfl_testkit::fixtures::git::Repo::init(&root, &files).unwrap();
        write("1", &cache, &[version(&[])]);
        let runtime = super::super::ports::runtime().unwrap();
        let entered = runtime.enter();
        let pool = TokioPool::current().unwrap();
        let caches = [cache.clone(), base.join("none")];
        let mut views = Views::open(scratch.path(), &pool, "t11", &caches).unwrap();
        drop(entered);
        let ask = |views: &mut Views| {
            let params = serde_json::json!({"uri": format!("file://{}/a/Main.java", root.display()),
                "line": 1, "col": 66, "position_encoding": "utf-16"});
            let answer = answered(&runtime, views, messages::Definition::NAME, params);
            while let Some(step) = views.background() {
                runtime.block_on(step);
            }
            answer["result"]["possible"].as_array().unwrap().len()
        };
        // How the import is known: its proved places, and the others.
        let import = |views: &mut Views| {
            let params = serde_json::json!({"uri": format!("file://{}/n/src/q/U.java", root.display()),
                "line": 1, "col": 9, "position_encoding": "utf-16"});
            let answer = answered(&runtime, views, messages::Definition::NAME, params);
            ["exact", "possible"].map(|of| answer["result"][of].as_array().unwrap().len())
        };
        let status = |views: &mut Views| {
            let params = serde_json::json!({"worktree": null});
            let answer = answered(&runtime, views, messages::Status::NAME, params);
            answer["result"]["libraries"]["jars"].as_u64()
        };
        // Until the status has `jars` of them: the run is a task of the runtime, which only runs in a `block_on`.
        let until = |views: &mut Views, jars: u64| {
            jfl_testkit::poll::wait_until(LET_GO, "the JARs read", || {
                runtime.block_on(tokio::task::yield_now());
                status(views) == Some(jars)
            })
        };

        // another version is fetched, and then a commit is made
        let mut imports = vec![import(&mut views)];
        let unread = (status(&mut views), ask(&mut views));
        until(&mut views, 1).unwrap();
        let first = ask(&mut views);
        imports.push(import(&mut views));
        write("2", &cache, &[version(CHECK), copy]);
        let fetched = (ask(&mut views), status(&mut views));
        repo.git(&["commit", "--quiet", "--allow-empty", "--message", "another"])
            .unwrap();
        ask(&mut views);
        until(&mut views, 2).unwrap();
        let second = ask(&mut views);
        imports.push(import(&mut views));
        let params = serde_json::json!({"worktree": null});
        let named = answered(&runtime, &mut views, messages::Status::NAME, params);
        let named = &named["result"]["libraries"]["named"];

        // the status names the JAR that made the import likely
        let copy = cache.join("2").join(file);
        assert_eq!(named["copies"]["first"][0]["path"], copy.to_str().unwrap());
        assert_eq!(named["imports"], jfl_application::library_report::IMPORTS);
        assert_eq!(named["unread"]["first"], serde_json::json!([]));
        assert_eq!(unread, (None, 1));
        assert_eq!((first, fetched, second), (1, (1, Some(1)), 0));
        imports
    }

    #[test]
    fn should_say_how_much_of_each_view_is_read_and_never_complete_when_the_status_is_asked_for() {
        // given: a worktree that nobody asked about yet
        let scratch = jfl_testkit::fixtures::ScratchDir::new(&std::env::temp_dir(), "jfl-views");
        let scratch = scratch.unwrap();
        let root = std::fs::canonicalize(scratch.path()).unwrap().join("wt");
        let files: [(&str, &[u8]); 2] =
            [("A.java", b"class A {}\n"), ("p/B.java", b"class B {}\n")];
        let repo = jfl_testkit::fixtures::git::Repo::init(&root, &files).unwrap();
        let runtime = super::super::ports::runtime().unwrap();
        let entered = runtime.enter();
        let pool = TokioPool::current().unwrap();
        let mut views = Views::open(scratch.path(), &pool, "o", &[]).unwrap();
        drop(entered);
        let status = |views: &mut Views, worktree: serde_json::Value| {
            let params = serde_json::json!({"worktree": worktree});
            let answer = answered(&runtime, views, messages::Status::NAME, params);
            answer["result"]["views"].clone()
        };
        // when
        let before = status(&mut views, serde_json::Value::Null);
        let at = format!("file://{}", root.display());
        let params = serde_json::json!({"uri": format!("{at}/A.java"), "line": 0, "col": 6, "position_encoding": "utf-16"});
        answered(&runtime, &mut views, messages::Definition::NAME, params);
        while let Some(step) = views.background() {
            runtime.block_on(step);
        }
        let all = status(&mut views, serde_json::Value::Null);
        let one = status(&mut views, at.as_str().into());
        let other = status(&mut views, "file:///other".into());
        // then
        assert_eq!((&before, &other), (&serde_json::json!([]), &before));
        assert_eq!((all.as_array().unwrap().len(), &one), (1, &all));
        let view = &all[0];
        assert_eq!(view["view"]["worktree"], at);
        assert_eq!(
            view["view"]["head"],
            repo.git(&["rev-parse", "HEAD"]).unwrap().trim()
        );
        assert_eq!((&view["files"], &view["indexed"]), (&2.into(), &2.into()));
        assert_eq!(view["complete"], false);
        let because = serde_json::json!([super::super::status::NOT_ASKED]);
        assert_eq!(view["incomplete_because"], because);
        assert_eq!(view["syntax_errors"], serde_json::Value::Null);
    }

    #[test]
    fn should_name_the_files_with_a_syntax_error_until_they_are_mended_when_the_status_is_asked_for()
     {
        // given: one that the parser reports, and one with a statement behind its class
        let scratch = jfl_testkit::fixtures::ScratchDir::new(&std::env::temp_dir(), "jfl-views");
        let scratch = scratch.unwrap();
        let root = std::fs::canonicalize(scratch.path()).unwrap().join("wt");
        let files: [(&str, &[u8]); 3] = [
            ("A.java", b"class A {}\n"),
            ("p/Lost.java", b"class Lost {\n}\nreturn 1;\n"),
            ("p/Cut.java", b"class Cut { void f( { }\n"),
        ];
        let _repo = jfl_testkit::fixtures::git::Repo::init(&root, &files).unwrap();
        let runtime = super::super::ports::runtime().unwrap();
        let entered = runtime.enter();
        let pool = TokioPool::current().unwrap();
        let mut views = Views::open(scratch.path(), &pool, "o", &[]).unwrap();
        drop(entered);
        let at = format!("file://{}/A.java", root.display());
        let mut status = || {
            let params =
                serde_json::json!({"uri": at, "line": 0, "col": 6, "position_encoding": "utf-16"});
            answered(&runtime, &mut views, messages::Definition::NAME, params);
            while let Some(step) = views.background() {
                runtime.block_on(step);
            }
            let params = serde_json::json!({"worktree": null});
            let answer = answered(&runtime, &mut views, messages::Status::NAME, params);
            answer["result"]["views"][0].clone()
        };
        // when
        let broken = status();
        for (path, text) in [
            ("p/Lost.java", "class Lost {}\n"),
            ("p/Cut.java", "class Cut {}\n"),
        ] {
            std::fs::write(root.join(path), text).unwrap();
        }
        let mended = status();
        // then
        let named = serde_json::json!({
            "first": [
                {
                    "path": "p/Lost.java",
                    "because": "it has no diagnostic: what starts on line 3 may not stand there, as after a misplaced brace",
                },
                {"path": "p/Cut.java", "because": "it has a diagnostic"},
            ],
            "more": 0,
        });
        assert_eq!(broken["syntax_errors"], named);
        assert_eq!(
            broken["incomplete_because"][1],
            "2 files have syntax errors"
        );
        assert_eq!(mended["syntax_errors"], serde_json::Value::Null);
    }

    /// The model that the script writes for a build at `root` with these files and no task.
    fn gradle_model(root: &Path, files: &[(&str, &str)]) -> serde_json::Value {
        let inputs = files.iter().map(|(path, text)| {
            let digest = jfl_adapter_gradle::digest(text.as_bytes()).0;
            let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
            serde_json::json!({"path": path, "sha256": hex})
        });
        serde_json::json!({
            "format": 2, "script": 3, "gradle": "9.9.1", "root": root, "made": 7, "home": "/none",
            "builds": [], "projects": [], "why": [], "inputs": inputs.collect::<Vec<_>>(), "unlisted": [], "user": [],
            "changed": [], "files": [], "compiles": [],
        })
    }

    #[test]
    fn should_say_how_a_model_stands_and_make_none_when_the_status_is_asked_for() {
        // given
        let scratch = jfl_testkit::fixtures::ScratchDir::new(&std::env::temp_dir(), "jfl-views");
        let scratch = scratch.unwrap();
        let base = std::fs::canonicalize(scratch.path()).unwrap();
        let (state, root) = (base.join("it's"), base.join("wt"));
        std::fs::create_dir(&state).unwrap();
        let files: [(&str, &[u8]); 3] = [
            ("A.java", b"class A {}\n"),
            ("B.java", b"class B { A one; A two; }\n"),
            ("settings.gradle", b""),
        ];
        let _repo = jfl_testkit::fixtures::git::Repo::init(&root, &files).unwrap();
        // The wrapper that the command names, which only the user starts.
        let wrapper = format!("#!/bin/sh\n: > '{}'\n", base.join("ran").display());
        jfl_testkit::fixtures::executable(&root.join("gradlew"), &wrapper).unwrap();
        let runtime = super::super::ports::runtime().unwrap();
        let entered = runtime.enter();
        let pool = TokioPool::current().unwrap();
        let mut views = Views::open(&state, &pool, "t1", &[]).unwrap();
        let kept = jfl_adapter_gradle::DiskModels::new(&state, pool.clone());
        drop(entered);
        let status = |views: &mut Views| {
            let params = serde_json::json!({"worktree": null});
            let answer = answered(&runtime, views, messages::Status::NAME, params);
            answer["result"]["models"].clone()
        };
        // Until its only build stands so: a look is a task of the runtime, which only runs in a `block_on`. The rest
        // between two looks is not waited for.
        let until = |views: &mut Views, state: &str| {
            jfl_testkit::poll::wait_until(LET_GO, state, || {
                views.models.wake();
                while let Some(step) = views.background() {
                    runtime.block_on(step);
                }
                runtime.block_on(tokio::task::yield_now());
                status(views)["worktrees"][0]["builds"][0]["state"] == state
            })
        };

        // when
        let before = status(&mut views);
        let uri = format!("file://{}/A.java", root.display());
        let params =
            serde_json::json!({"uri": uri, "line": 0, "col": 6, "position_encoding": "utf-16"});
        let uses = |views: &mut Views| {
            answered(&runtime, views, messages::References::NAME, params.clone())
        };
        uses(&mut views);
        until(&mut views, "missing").unwrap();
        let without = uses(&mut views);
        let file = kept.path_of(&FileUri::from_path(root.to_str().unwrap()).unwrap());
        let model = gradle_model(&root, &[("gradlew", &wrapper), ("settings.gradle", "")]);
        std::fs::create_dir(file.parent().unwrap()).unwrap();
        std::fs::write(&file, model.to_string()).unwrap();
        until(&mut views, "current").unwrap();
        let current = status(&mut views);
        let with = uses(&mut views);
        std::fs::write(root.join("settings.gradle"), "x").unwrap();
        until(&mut views, "not_current").unwrap();
        let changed = status(&mut views);
        let other = serde_json::json!({"worktree": "file:///other"});
        let other = answered(&runtime, &mut views, messages::Status::NAME, other);

        // then: the command is a whole one, whatever the state directory is called
        let command = before["command"].as_str().unwrap();
        let script = format!("{}/it'\\''s/jfl-model.gradle", base.display());
        assert_eq!(
            command,
            format!("./gradlew -I '{script}' --no-configuration-cache jflModel")
        );
        assert_eq!(before["worktrees"], serde_json::json!([]));
        let build = &current["worktrees"][0]["builds"][0];
        let at = format!("file://{}", root.display());
        assert_eq!(
            (&build["made_in"], &build["made_at_ms"]),
            (&at.into(), &7.into())
        );
        // No list is another because of a model.
        assert!(without.to_string().contains("B.java"), "{without}");
        assert_eq!(with, without);
        assert!(current["worktrees"][0]["looked_at_ms"].as_u64().unwrap() > 0);
        assert!(
            !base.join("ran").exists(),
            "no model was made by jfl itself"
        );
        let because = &changed["worktrees"][0]["builds"][0]["because"];
        assert_eq!(*because, serde_json::json!(["settings.gradle changed"]));
        assert_eq!(
            other["result"]["models"]["worktrees"],
            serde_json::json!([])
        );
    }

    /// `model` with a module `m`, whose tests are compiled against its main sources, the library in `jar` and, behind main's classes,
    /// directories that no Java compile task of the model makes: main's resources, another compiler's classes and those in `included`.
    fn with_a_module(
        mut model: serde_json::Value,
        jar: &Path,
        included: &Path,
    ) -> serde_json::Value {
        let file = std::fs::metadata(jar).unwrap();
        let mtime = file
            .modified()
            .unwrap()
            .duration_since(std::time::UNIX_EPOCH);
        let mtime = u64::try_from(mtime.unwrap().as_nanos()).unwrap();
        let task = |set: &str, task: &str, classpath: &[u8]| {
            // Main has a second directory, which Git ignores.
            let more = (set == "main").then(|| "m/build/more/main".to_owned());
            let roots: Vec<String> = [format!("m/src/{set}/java")]
                .into_iter()
                .chain(more)
                .collect();
            serde_json::json!({
                "args": [], "bootstrap": false, "classpath": classpath, "encoding": null,
                "generated": format!("m/build/generated/{set}"),
                "jdk": {"home": "/jdk", "vendor": "made", "version": "21"}, "modular": false, "only": null,
                "otherArgs": false, "output": format!("m/build/classes/java/{set}"), "processors": [],
                "release": null, "roots": roots, "set": set, "source": "21",
                "stray": [], "target": "21", "task": format!(":m:{task}"), "why": [],
            })
        };
        model["projects"] = serde_json::json!(["m"]);
        model["files"] = serde_json::json!([{
            "absent": true, "madeBy": ":m:compileJava", "module": ":m", "path": "m/build/classes/java/main", "set": "main",
        }, {"library": "made:lib:1", "path": jar, "size": file.len(), "mtime": mtime}, {
            "absent": true, "module": ":m", "path": "m/build/resources/main", "set": "main",
        }, {
            "absent": true, "madeBy": ":m:compileTestKotlin", "module": ":m", "path": "m/build/classes/kotlin/test", "set": "test",
        }, {"absent": true, "madeBy": ":inc:compileJava", "module": ":inc", "path": included, "set": "main"}]);
        model["compiles"] = serde_json::json!([
            task("main", "compileJava", &[]),
            task("test", "compileTestJava", &[0, 2, 3, 1, 4]),
        ]);
        model
    }

    #[test]
    fn should_prove_a_test_s_use_by_the_model_until_something_changed_when_a_model_is_current() {
        // given: a module whose test names a class of its main sources
        let used = "package p;\nclass U { T t; }\n";
        let files: [(&str, &[u8]); 4] = [
            (".gitignore", b"Hidden.java\nbuild/\n"),
            (
                "m/src/main/java/p/T.java",
                b"package p;\npublic class T {}\n",
            ),
            ("m/src/test/java/p/U.java", used.as_bytes()),
            ("settings.gradle", b""),
        ];
        let runtime = super::super::ports::runtime().unwrap();
        let (mut views, root, scratch) = over(&runtime, &files);
        let ask = |views: &mut Views, method: &str| {
            let uri = format!("file://{}/m/src/test/java/p/U.java", root.display());
            let params = serde_json::json!({"uri": uri, "line": 1, "col": 10, "position_encoding": "utf-16"});
            answered(&runtime, views, method, params)["result"].clone()
        };
        // How the definition is known, and whether hover says how the build can confirm it.
        let known = |views: &mut Views| {
            let found = ask(views, messages::Definition::NAME);
            let hits = |list: &str| found[list].as_array().map(Vec::len);
            let hover = ask(views, messages::Hover::NAME);
            let to_confirm = hover["to_confirm"].as_str().unwrap_or_default().to_owned();
            assert_ne!(found["complete"], serde_json::json!(true), "{found}");
            (hits("exact"), hits("possible"), to_confirm)
        };
        // Asked until a look says `exact`; the rest between two looks is not waited for.
        let until_proved = |views: &mut Views| {
            jfl_testkit::poll::wait_until(LET_GO, "proved by the model", || {
                views.models.wake();
                while let Some(step) = views.background() {
                    runtime.block_on(step);
                }
                runtime.block_on(tokio::task::yield_now());
                known(views).0 == Some(1)
            })
        };
        let entered = runtime.enter();
        let kept =
            jfl_adapter_gradle::DiskModels::new(scratch.path(), TokioPool::current().unwrap());
        drop(entered);
        let at = kept.path_of(&FileUri::from_path(root.to_str().unwrap()).unwrap());
        // The JAR is in no cache: only the model names it.
        let library = scratch.path().join("lib.jar");
        let class = |entry, name| ClassFile {
            entry,
            name,
            supertypes: &["java/lang/Object"],
            fields: &[],
            methods: &[],
            types: &[],
        };
        jar::write(&library, &[class("lib/A.class", "lib/A")]).unwrap();
        // Gradle's directory of the user, with no settings in it.
        let home = scratch.path().join("home");
        std::fs::create_dir(&home).unwrap();
        let included = scratch.path().join("inc/build/classes/java/main");
        let write_model = |settings: &str| {
            let model = gradle_model(
                &root,
                &[
                    (".gitignore", "Hidden.java\nbuild/\n"),
                    ("settings.gradle", settings),
                ],
            );
            let mut model = with_a_module(model, &library, &included);
            model["home"] = home.to_str().into();
            std::fs::create_dir_all(at.parent().unwrap()).unwrap();
            std::fs::write(&at, model.to_string()).unwrap();
        };

        // when: no model; one; a build file that the watch covers changed; a new run; and then the model's own file, of which
        // no watch tells
        let view = FileUri::from_path(root.to_str().unwrap()).unwrap();
        let look = |views: &Views| views.engine.registry().view(&view).unwrap().look.unwrap();
        let before = known(&mut views);
        write_model("");
        until_proved(&mut views).unwrap();
        let proved = known(&mut views);
        let first = look(&views);
        let first_then = views.models.source_sets(&view, first).is_some();
        std::fs::write(root.join("settings.gradle"), "// x").unwrap();
        let after_a_change = known(&mut views);
        write_model("// x");
        until_proved(&mut views).unwrap();
        let second = look(&views);
        let of_two = [first, second].map(|look| views.models.source_sets(&view, look).is_some());
        write_model("// y");
        let after_an_unheard_one = known(&mut views);
        // What main's own task makes of the class is no other one; what the tests' does, or a processor of theirs writes, is.
        write_model("// x");
        let written = |path: &str, text: Option<&str>| {
            let path = root.join("m/build").join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            match text {
                Some(text) => std::fs::write(path, text).unwrap(),
                None => std::fs::remove_file(path).unwrap(),
            }
        };
        written("classes/java/main/p/T.class", Some(""));
        written(
            "generated/test/p/User.java",
            Some("package p; class User { T t; }"),
        );
        until_proved(&mut views).unwrap();
        let (mut with_another, mut in_its_place) = (Vec::new(), Vec::new());
        let after_a_look = |views: &mut Views, ended: &dyn Fn(&mut Views) -> bool| {
            jfl_testkit::poll::wait_until(LET_GO, "another look", || {
                views.models.wake();
                while let Some(step) = views.background() {
                    runtime.block_on(step);
                }
                runtime.block_on(tokio::task::yield_now());
                let ended = ended(views);
                if !ended {
                    known(views);
                }
                ended
            })
            .unwrap();
            known(views)
        };
        // A look within a step of the clock finds everything too new to rest on, whatever is there, and another follows. One after it stands
        // until something changes: this waits for some more than that step.
        let step = ServiceConfig::new("").granularity * 5;
        let look_again = |views: &mut Views| {
            let written = std::time::Instant::now();
            jfl_testkit::poll::wait_until(LET_GO, "the clock's next step", || {
                let is_over = written.elapsed() > step;
                views.models.wake();
                while let Some(step) = views.background() {
                    runtime.block_on(step);
                }
                runtime.block_on(tokio::task::yield_now());
                known(views);
                is_over
            })
            .unwrap();
            known(views)
        };
        let in_included = included.join("p/T.class").display().to_string();
        for (other, text) in [
            ("classes/java/test/p/T.class", ""),
            ("classes/kotlin/test/p/T.class", ""),
            ("resources/main/p/T.class", ""),
            (in_included.as_str(), ""),
            ("generated/test/p/T.java", ""),
            ("generated/main/p/T.java", ""),
            ("more/main/p/T.java", ""),
            (
                "generated/test/p/Other.java",
                "package p; class Other {} class T {}",
            ),
            (
                "../src/test/java/p/Hidden.java",
                "package p; class Hidden {} class T {}",
            ),
            (
                "../src/test/java/other/Hidden.java",
                "package p; class T {}",
            ),
        ] {
            written(other, Some(text));
            with_another.push((known(&mut views), other));
            in_its_place.push((look_again(&mut views), other));
            written(other, None);
            until_proved(&mut views).unwrap();
        }
        let below = |path: &str| root.join("m/src/test/java").join(path);
        // One that Git lists, so that the look leaves it to the view, and that Git then lists no more though nothing beside it changed:
        // the view drops it, and no look is waited for.
        let git = |args: &[&str]| jfl_testkit::fixtures::git::git(&root, args).unwrap();
        let ignores = below(".gitignore");
        git(&["checkout", "-q", "-b", "ignoring"]);
        std::fs::write(&ignores, "Gen.java\n").unwrap();
        git(&["add", "m/src/test/java/.gitignore"]);
        git(&["commit", "-q", "-m", "ignore"]);
        git(&["checkout", "-q", "main"]);
        until_proved(&mut views).unwrap();
        let exclude = root.join(".git/info/exclude");
        std::fs::create_dir_all(exclude.parent().unwrap()).unwrap();
        let by_an_exclude = || std::fs::write(&exclude, "Gen.java\n").unwrap();
        let hidden = "m/src/test/java/p/Hidden.java";
        let by_the_index = || _ = git(&["rm", "-q", "--cached", hidden]);
        let by_a_branch = || _ = git(&["checkout", "-q", "ignoring"]);
        let cases: [(&str, &dyn Fn(), &str); 3] = [
            ("p/Gen.java", &by_an_exclude, "excluded"),
            ("p/Hidden.java", &by_the_index, "taken from the index"),
            ("p/Gen.java", &by_a_branch, "ignored by another branch"),
        ];
        for (file, leaves, what) in cases {
            let file = below(file);
            std::fs::write(&file, "package p; class T {}").unwrap();
            if file.ends_with("Hidden.java") {
                git(&["add", "-f", hidden]);
            }
            assert_eq!(look_again(&mut views).0, Some(0), "{what}, listed");
            // The rest after a look is kept, for what one says stands so long.
            let (left, mut said) = (std::time::Instant::now(), known(&mut views));
            leaves();
            jfl_testkit::poll::wait_until(LET_GO, "what comes after it", || {
                let is_over = left.elapsed() > step * 4;
                while let Some(step) = views.background() {
                    runtime.block_on(step);
                }
                runtime.block_on(tokio::task::yield_now());
                let now = known(&mut views);
                if said.0 != Some(1) {
                    said = now;
                }
                is_over || said.0 == Some(1)
            })
            .unwrap();
            in_its_place.push((said, what));
            in_its_place.push((look_again(&mut views), what));
            std::fs::remove_file(&file).unwrap();
            std::fs::write(&exclude, "").unwrap();
            git(&["checkout", "-q", "main"]);
            until_proved(&mut views).unwrap();
        }
        // What leads elsewhere: a linked directory and a linked file, each to a class outside, and a repository inside.
        let elsewhere = scratch.path().join("elsewhere");
        std::fs::create_dir(&elsewhere).unwrap();
        let two = "package p; class Z {} class T {}";
        std::fs::write(elsewhere.join("Z.java"), two).unwrap();
        for (link, to, what) in [
            ("linked", elsewhere.clone(), "a linked directory"),
            ("p/Z.java", elsewhere.join("Z.java"), "a linked file"),
        ] {
            std::os::unix::fs::symlink(to, below(link)).unwrap();
            with_another.push((known(&mut views), what));
            in_its_place.push((look_again(&mut views), what));
            std::fs::remove_file(below(link)).unwrap();
            until_proved(&mut views).unwrap();
        }
        let nested = below("nested");
        std::fs::create_dir(&nested).unwrap();
        jfl_testkit::fixtures::git::git(&nested, &["init", "-q"]).unwrap();
        std::fs::write(nested.join("Z.java"), two).unwrap();
        with_another.push((known(&mut views), "a repository inside"));
        in_its_place.push((look_again(&mut views), "a repository inside"));
        std::fs::remove_dir_all(&nested).unwrap();
        until_proved(&mut views).unwrap();
        // One of the same length and time, written in place and moved there.
        let user = root.join("m/build/generated/test/p/User.java");
        let time = std::fs::metadata(&user).unwrap().modified().unwrap();
        let dated = |path: &Path, text: &str| {
            std::fs::write(path, text).unwrap();
            let file = File::options().write(true).open(path).unwrap();
            file.set_modified(time).unwrap();
        };
        let (uses, declares) = (
            "package p; class User { T t; }",
            "package p; class U{}class T{};",
        );
        assert_eq!(uses.len(), declares.len());
        dated(&user, declares);
        with_another.push((known(&mut views), "a file rewritten at its time"));
        dated(&user, uses);
        until_proved(&mut views).unwrap();
        let beside = root.join("m/User.java");
        dated(&beside, declares);
        std::fs::rename(&beside, &user).unwrap();
        with_another.push((known(&mut views), "a file moved over another"));
        dated(&user, uses);
        until_proved(&mut views).unwrap();
        // The user's own settings for Gradle: heard of by no watch, and there at another look, which then says how to confirm it again.
        let settings = home.join("gradle.properties");
        std::fs::write(&settings, "a=b").unwrap();
        with_another.push((known(&mut views), "the user's settings"));
        let not_current = |views: &mut Views| {
            let params = serde_json::json!({"worktree": null});
            let status = answered(&runtime, views, messages::Status::NAME, params);
            status["result"]["models"]["worktrees"][0]["builds"][0]["state"] == "not_current"
        };
        let with_settings = after_a_look(&mut views, &not_current);
        std::fs::remove_file(settings).unwrap();
        until_proved(&mut views).unwrap();
        // A disk that does not answer: the wait ends, and until it has answered nothing rests on a model, a new look or not.
        let (answers, disk) = tokio::sync::oneshot::channel::<()>();
        let slow = async move { disk.await.is_ok() };
        assert!(!runtime.block_on(views.models.answered_in_time(&view, slow)));
        let with_a_slow_disk = known(&mut views);
        // The look after it has ended, and what an older question is answered counts for nothing.
        let ended = |views: &mut Views| views.models.jars(&view).is_some();
        let still_slow = after_a_look(&mut views, &ended);
        answers.send(()).unwrap();
        until_proved(&mut views).unwrap();
        // A JAR that may be written again within the step of its time, as each is that is dated ahead: it was read, and is not known.
        jar::write(&library, &[class("lib/A.class", "lib/A")]).unwrap();
        let ahead = std::time::SystemTime::now() + std::time::Duration::from_secs(3600);
        let file = File::options().write(true).open(&library).unwrap();
        file.set_modified(ahead).unwrap();
        write_model("// x");
        // The answer that finds it changed takes the source sets back.
        known(&mut views);
        let ended = |views: &mut Views| {
            let now = look(views);
            views.models.source_sets(&view, now).is_some() && !views.libraries.is_reading()
        };
        in_its_place.push((after_a_look(&mut views, &ended), "a JAR just written"));
        jar::write(&library, &[class("lib/A.class", "lib/A")]).unwrap();
        write_model("// x");
        until_proved(&mut views).unwrap();
        // Another file in the place of the JAR, first with no other class in it and then with this one.
        jar::write(
            &library,
            &[class("lib/A.class", "lib/A"), class("lib/B.class", "lib/B")],
        )
        .unwrap();
        let after_another_jar = known(&mut views);
        write_model("// x");
        until_proved(&mut views).unwrap();
        jar::write(&library, &[class("p/T.class", "p/T")]).unwrap();
        let after_a_copy = known(&mut views);
        write_model("// x");
        jfl_testkit::poll::wait_until(LET_GO, "the JAR read", || {
            views.models.wake();
            while let Some(step) = views.background() {
                runtime.block_on(step);
            }
            runtime.block_on(tokio::task::yield_now());
            known(&mut views).2.is_empty()
        })
        .unwrap();
        let with_the_copy = known(&mut views);

        // then
        assert_eq!(with_the_copy, (Some(0), Some(1), String::new()));
        assert_eq!((with_settings.0, with_settings.1), (Some(0), Some(1)));
        assert!(
            with_settings.2.contains("The build can confirm it"),
            "{}",
            with_settings.2
        );
        assert_eq!((before.0, before.1), (Some(0), Some(1)));
        assert_eq!(proved, (Some(1), Some(0), String::new()));
        // An answer that is pinned to another look is given nothing of this one's.
        assert_eq!((first_then, of_two), (true, [false, true]));
        for (likely, what) in in_its_place {
            assert_eq!(
                (likely.0, likely.1),
                (Some(0), Some(1)),
                "{what}, there before"
            );
        }
        for (likely, what) in [
            (after_a_change, "a build file"),
            (after_an_unheard_one, "the model's file"),
            (after_another_jar, "a JAR"),
            (after_a_copy, "a JAR with the class"),
            (with_a_slow_disk, "a disk that does not answer"),
            (still_slow, "one that still does not"),
        ]
        .into_iter()
        .chain(with_another)
        {
            assert_eq!((likely.0, likely.1), (Some(0), Some(1)), "{what}");
            assert!(likely.2.contains("being compared"), "{what}: {}", likely.2);
        }
    }

    /// What a search for `query` in `root`'s worktree is answered when a whole one is asked for: the names found
    /// and whether files are said to be left, or the error.
    fn search(
        runtime: &tokio::runtime::Runtime,
        views: &mut Views,
        root: &Path,
        query: &str,
    ) -> Result<(Vec<String>, bool), (i64, String)> {
        let params = serde_json::json!({"worktree": format!("file://{}", root.display()),
            "query": query, "kind": null, "limit": null, "position_encoding": "utf-16", "whole": true});
        let answer = answered(runtime, views, messages::Symbols::NAME, params);
        if let Some(code) = answer["error"]["code"].as_i64() {
            let message = answer["error"]["message"].as_str().unwrap();
            return Err((code, message.to_owned()));
        }
        let symbols = answer["result"]["symbols"].as_array().unwrap();
        let name = |s: &serde_json::Value| s["symbol"].as_str().unwrap().to_owned();
        let because = answer["result"]["incomplete_because"].to_string();
        let left = because.contains(jfl_domain::NOT_SEARCHED_YET);
        Ok((symbols.iter().map(name).collect(), left))
    }

    #[test]
    fn should_never_send_an_empty_search_of_a_view_not_wholly_read_when_whole_is_asked() {
        // given: a view its open reads in part; a class in the file of its name, one in another's, and names that
        // are like one another in files read early
        let mut files = vec![
            ("a/Main.java".to_owned(), "package a;\nclass Main {}\n"),
            ("a/Mainly.java".to_owned(), "package a;\nclass Mainly {}\n"),
            ("y/Far.java".to_owned(), "package y;\nclass Far {}\n"),
            ("z/Host.java".to_owned(), "package z;\nclass Guest {}\n"),
        ];
        files.extend((0..2000).map(|n| (format!("b/C{n}.java"), "package b;\nclass C {}\n")));
        let files: Vec<(&str, &[u8])> = files
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_bytes()))
            .collect();
        let runtime = super::super::ports::runtime().unwrap();
        let (mut views, root, _scratch) = over(&runtime, &files);
        let view = FileUri::from_path(root.to_str().unwrap()).unwrap();
        let queries = ["Main", "Far", "Guest", "Mai", "None"];

        // when: each is searched for before each slice, and once all are read
        let mut rounds = Vec::new();
        loop {
            let answers = queries.map(|query| search(&runtime, &mut views, &root, query));
            // An unwatched view is listed again at each search: said, so a failure names it.
            let watched = views.engine.registry().view(&view).unwrap().watched;
            rounds.push((views.engine.unread(&view), answers, watched));
            if views.engine.unread(&view) == 0 {
                break;
            }
            if let Some(step) = views.background() {
                runtime.block_on(step);
            }
        }

        // then: until all are read, the very name or "ask again", never less
        let settled = [
            Ok((vec!["a.Main".to_owned(), "a.Mainly".to_owned()], false)),
            Ok((vec!["y.Far".to_owned()], false)),
            Ok((vec!["z.Guest".to_owned()], false)),
            Ok((vec!["a.Main".to_owned(), "a.Mainly".to_owned()], false)),
            Ok((vec![], false)),
        ];
        let (last, before) = rounds.split_last().unwrap();
        assert_eq!(last.1, settled);
        assert!(before.len() >= 3, "{rounds:?}");
        let again = i64::from(ErrorCode::Indexing.code());
        for (unread, answers, _) in before {
            for (answer, query) in answers.iter().zip(queries) {
                match answer {
                    Ok((found, left)) => {
                        let named = |s: &String| s.ends_with(&format!(".{query}"));
                        assert!(*left && found.iter().any(named), "{query}: {answer:?}");
                    }
                    Err((code, _)) => assert_eq!(*code, again, "{query}, {unread} unread"),
                }
            }
            assert!(answers[3].is_err() && answers[4].is_err(), "{answers:?}");
        }
        // the file called by the name is read next, and the ones that write it soon after
        let found = |query: usize| {
            before
                .iter()
                .position(|(_, answers, _)| answers[query].is_ok())
        };
        assert!(found(1).is_some_and(|round| round <= 2), "{rounds:?}");
        assert!(found(2).is_some_and(|round| round <= 2), "{rounds:?}");
    }

    #[test]
    fn should_wait_for_every_file_when_the_references_of_a_field_with_accessors_are_asked() {
        // given: a view its open reads in part. Of what the calls of `code`'s accessors take, `Top` (without it no setter is
        // known), `Sub`, `Holder` and `Mid` name neither the field nor an accessor, and `Mid` not even the class
        const FIELD: &str = "package p;\nimport lombok.*;\nimport z.Top;\npublic class A extends Top {\n    @Getter @Setter private int code;\n    \
            private int none;\n    int own() { return none; }\n}\n";
        let mut files = vec![
            ("p/A.java".to_owned(), FIELD),
            (
                "p/U.java".to_owned(),
                "package p;\nimport z.Sub;\nclass U { int a(Sub s) { return s.getCode(); } }\n",
            ),
            (
                "p/V.java".to_owned(),
                "package p;\nclass V { void a(A a) { a.setCode(1); } }\n",
            ),
            (
                "p/W.java".to_owned(),
                "package p;\nimport z.Mid;\nclass W extends Mid { A a; int a() { return held.getCode(); } }\n",
            ),
            (
                "p/X.java".to_owned(),
                "package p;\nclass X { int a(A a) { return a.getCode(); } }\n",
            ),
            (
                "z/Holder.java".to_owned(),
                "package z;\nimport p.A;\npublic class Holder { protected A held; }\n",
            ),
            (
                "z/Mid.java".to_owned(),
                "package z;\npublic class Mid extends Holder {}\n",
            ),
            (
                "z/Sub.java".to_owned(),
                "package z;\nimport p.A;\npublic class Sub extends A {}\n",
            ),
            ("z/Top.java".to_owned(), "package z;\npublic class Top {}\n"),
        ];
        files.extend((0..2000).map(|n| (format!("q/C{n}.java"), "package q;\nclass C {}\n")));
        let files: Vec<(&str, &[u8])> = files
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_bytes()))
            .collect();
        let runtime = super::super::ports::runtime().unwrap();
        let (mut views, root, _scratch) = over(&runtime, &files);
        let view = FileUri::from_path(root.to_str().unwrap()).unwrap();
        let ask = |views: &mut Views, line: u32, col: u32, exact_only: bool| {
            let params = serde_json::json!({"uri": format!("file://{}/p/A.java", root.display()), "line": line, "col": col,
                "position_encoding": "utf-16", "whole": true, "exact_only": exact_only});
            let answer = answered(&runtime, views, messages::References::NAME, params);
            let count = |of: &str| answer["result"][of].as_array().map(Vec::len);
            let because = answer["result"]["incomplete_because"].to_string();
            let left_out = because.contains("uses of getCode") && because.contains(" are left out");
            assert!(
                left_out == (exact_only && count("exact").is_some()),
                "{because}"
            );
            count("exact")
                .zip(count("possible"))
                .ok_or_else(|| answer["error"]["code"].as_i64())
        };
        // when: both fields are asked for before each slice, the first for its `exact` uses too, and once all are read
        let mut early = Vec::new();
        while early.is_empty() || views.engine.unread(&view) > 0 {
            early.push([
                ask(&mut views, 4, 32, false),
                ask(&mut views, 5, 16, false),
                ask(&mut views, 4, 32, true),
            ]);
            if let Some(step) = views.background() {
                runtime.block_on(step);
            }
        }
        let whole = ask(&mut views, 4, 32, false);
        // then: no list lacks a call; a field that has no accessor waits for nothing, and no more does a list that has no call
        let indexing = Err(Some(i64::from(ErrorCode::Indexing.code())));
        assert!(early.len() > 1);
        for answers in &early {
            assert_eq!(*answers, [indexing, Ok((1, 0)), Ok((0, 0))]);
        }
        assert_eq!(whole, Ok((0, 4)));
    }

    #[test]
    fn should_wait_for_each_file_called_by_the_name_when_one_of_them_was_read() {
        // given: two classes of one name, each in a file of that name, only the first of them read
        let mut files = vec![
            ("a/Twin.java".to_owned(), "package a;\nclass Twin {}\n"),
            ("z/Twin.java".to_owned(), "package z;\nclass Twin {}\n"),
        ];
        files.extend((0..2000).map(|n| (format!("b/C{n}.java"), "package b;\nclass C {}\n")));
        let files: Vec<(&str, &[u8])> = files
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_bytes()))
            .collect();
        let runtime = super::super::ports::runtime().unwrap();
        let (mut views, root, _scratch) = over(&runtime, &files);
        let view = FileUri::from_path(root.to_str().unwrap()).unwrap();
        let opened = search(&runtime, &mut views, &root, "");
        let all = views.engine.unread(&view);
        while views.engine.unread(&view) == all {
            if let Some(step) = views.background() {
                runtime.block_on(step);
            }
        }

        // when: the name is searched for before and after the slice that this makes read the other
        let one = search(&runtime, &mut views, &root, "Twin");
        let unread = views.engine.unread(&view);
        while views.engine.unread(&view) == unread {
            if let Some(step) = views.background() {
                runtime.block_on(step);
            }
        }
        let both = search(&runtime, &mut views, &root, "Twin");

        // then
        assert!(opened.is_err(), "{opened:?}");
        let (code, message) = one.unwrap_err();
        assert_eq!(code, i64::from(ErrorCode::Indexing.code()));
        assert!(message.contains(": 1 files that may hold"), "{message}");
        assert_eq!(
            both,
            Ok((vec!["a.Twin".to_owned(), "z.Twin".to_owned()], true))
        );
    }

    #[test]
    fn should_name_five_at_most_of_the_names_found_when_the_very_name_was_not() {
        // given: a view its open reads in part, with one name like the first query, seven like the second and more
        // declarations than a list has
        let mut files = vec![(
            "a/Billing.java".to_owned(),
            "package a;\n\nclass Billing {}\n".to_owned(),
        )];
        files.extend((0..7).map(|n| {
            let text = format!("package a;\nclass Shop{n} {{}}\n");
            (format!("a/Shop{n}.java"), text)
        }));
        files.extend((0..1100).map(|n| {
            let text = format!("package b;\nclass C{n} {{}}\n");
            (format!("b/C{n}.java"), text)
        }));
        let files: Vec<(&str, &[u8])> = files
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_bytes()))
            .collect();
        let runtime = super::super::ports::runtime().unwrap();
        let (mut views, root, _scratch) = over(&runtime, &files);
        let view = FileUri::from_path(root.to_str().unwrap()).unwrap();

        // the first question opens the view, and reads nothing of it
        let opened = search(&runtime, &mut views, &root, "").unwrap_err().0;
        let all = views.engine.unread(&view);
        while views.engine.unread(&view) == all {
            if let Some(step) = views.background() {
                runtime.block_on(step);
            }
        }

        // when: also a query of no letters, now and once every file is read
        let refused = ["Bill", "Shop", "Nothing"]
            .map(|query| search(&runtime, &mut views, &root, query).unwrap_err().1);
        let cold = search(&runtime, &mut views, &root, "").unwrap();
        while views.engine.unread(&view) > 0 {
            if let Some(step) = views.background() {
                runtime.block_on(step);
            }
        }
        let whole = search(&runtime, &mut views, &root, "").unwrap();

        // then: the names with their places, and no wait for a query that names nothing
        assert_eq!(opened, i64::from(ErrorCode::Indexing.code()));
        let said = |at: usize| refused[at].split_once("found yet").unwrap().1;
        assert_eq!(
            said(0),
            "; names like it so far: Billing (a/Billing.java:3)"
        );
        let five: Vec<String> = (0..5)
            .map(|n| format!("Shop{n} (a/Shop{n}.java:2)"))
            .collect();
        let five = five.join(", ");
        assert_eq!(
            said(1),
            format!("; names like it so far: {five} and 2 more")
        );
        assert_eq!(said(2), "");
        assert_eq!((cold.0.len(), cold.1), (100, true));
        assert_eq!((whole.0.len(), whole.1), (100, false));
    }

    #[test]
    fn should_refuse_an_empty_search_only_when_a_file_not_searched_writes_the_name() {
        // given: a view wholly read, with a file that does not parse, one that is not UTF-8 and one in Kotlin
        let files = [
            ("a/Main.java", b"package a;\nclass Main {}\n".as_slice()),
            (
                "a/Broken.java",
                b"package a;\nclass { Lost lost(; }\n".as_slice(),
            ),
            (
                "a/Latin.java",
                b"package a;\nclass Latin {} // caf\xe9\n".as_slice(),
            ),
            (
                "a/Ledger.kt",
                b"package a\nclass Entry\nfun total() = 1\n".as_slice(),
            ),
        ];
        let runtime = super::super::ports::runtime().unwrap();
        let (mut views, root, _scratch) = over(&runtime, &files);
        let long = "A".repeat(MAX_QUERY_BYTES + 1);
        let queries = [
            "Main", "Nowhere", "Lost", "Latin", "Entry", "LedgerKt", &long,
        ];

        // when
        let answers = queries.map(|query| {
            let answer = search(&runtime, &mut views, &root, query);
            answer.map(|(found, _)| found.len())
        });

        // then: a plain "nothing" for the name that no file writes
        let never = i64::from(ErrorCode::NoList.code());
        assert_eq!((&answers[0], &answers[1]), (&Ok(1), &Ok(0)));
        for (answer, query) in answers[2..6].iter().zip(&queries[2..]) {
            let Err((code, message)) = answer else {
                panic!("{query}: {answer:?}");
            };
            assert_eq!(*code, never, "{query}");
            assert!(message.contains("may write it: 1 ("), "{query}: {message}");
        }
        assert!(
            matches!(&answers[6], Err((code, why)) if *code == never && why.contains("longer than 256")),
            "{:?}",
            answers[6]
        );
    }

    #[test]
    fn should_refuse_no_implementations_only_when_a_file_of_another_language_extends_the_type() {
        // given: a type that a Kotlin class extends, one that Kotlin only uses, and one with a Java class too
        let files = [
            ("a/Lone.java", b"package a;\npublic class Lone {}\n".as_slice()),
            ("a/Used.java", b"package a;\npublic class Used {}\n".as_slice()),
            ("a/Both.java", b"package a;\npublic class Both {}\n".as_slice()),
            ("a/Main.java", b"package a;\nclass Main extends Both {}\n".as_slice()),
            (
                "k/K.kt",
                b"package k\nclass K : a.Lone()\nclass L : a.Both()\nfun f(u: a.Used): a.Used = u\n".as_slice(),
            ),
        ];
        let runtime = super::super::ports::runtime().unwrap();
        let (mut views, root, _scratch) = over(&runtime, &files);

        // when: the implementations of each are asked for, and of the first as a client that reads the reasons
        let mut implementations = |name: &str, whole: bool| {
            let params = serde_json::json!({"uri": format!("file://{}/a/{name}.java", root.display()),
                "line": 1, "col": 13, "position_encoding": "utf-16", "whole": whole});
            answered(
                &runtime,
                &mut views,
                messages::Implementations::NAME,
                params,
            )
        };
        let [lone, used, both] = ["Lone", "Used", "Both"].map(|name| implementations(name, true));
        let labelled = implementations("Lone", false);

        // then: only the empty list that a file contradicts is an error
        let hits = |answer: &serde_json::Value| {
            let of = |list: &str| answer["result"][list].as_array().map(Vec::len);
            Some(of("exact")? + of("possible")?)
        };
        let message = lone["error"]["message"].as_str().unwrap();
        assert_eq!(lone["error"]["code"], ErrorCode::NoList.code(), "{lone}");
        assert!(message.contains("1 files in other languages"), "{message}");
        assert_eq!((hits(&used), hits(&both)), (Some(0), Some(1)));
        assert_eq!(
            (hits(&labelled), &labelled["result"]["complete"]),
            (Some(0), &serde_json::json!(false))
        );
    }

    #[test]
    fn should_say_why_there_is_no_outline_when_the_document_is_not_indexed() {
        // given: a file with no declaration, one that is not UTF-8 and one that is not there
        let files = [
            ("a/Empty.java", b"package a;\n".as_slice()),
            (
                "a/Latin.java",
                b"package a;\nclass Latin {} // caf\xe9\n".as_slice(),
            ),
        ];
        let runtime = super::super::ports::runtime().unwrap();
        let (mut views, root, _scratch) = over(&runtime, &files);

        // when: the outline of each is asked for, and the second also as a client that reads the reasons
        let mut outline = |file: &str, whole: bool| {
            let params = serde_json::json!({"uri": format!("file://{}/a/{file}", root.display()),
                "position_encoding": "utf-16", "whole": whole});
            answered(
                &runtime,
                &mut views,
                messages::DocumentSymbols::NAME,
                params,
            )
        };
        let empty = outline("Empty.java", true);
        let refused = ["Latin.java", "Gone.java"].map(|file| outline(file, true));
        let labelled = outline("Latin.java", false);

        // then
        assert_eq!(empty["result"]["symbols"], serde_json::json!([]), "{empty}");
        for (answer, why) in refused.iter().zip(["cannot be indexed", "is deleted"]) {
            assert_eq!(
                answer["error"]["code"],
                ErrorCode::NoList.code(),
                "{answer}"
            );
            let message = answer["error"]["message"].as_str().unwrap();
            assert!(message.contains(why), "{message}");
        }
        assert_eq!(labelled["result"]["complete"], false, "{labelled}");
    }

    #[test]
    fn should_send_no_short_list_when_every_lookup_runs_out_of_time() {
        // given: a view its open reads in part, a use and a subtype of `Other` in the file read last, and
        // lookups whose deadline has passed when they begin
        let scratch = jfl_testkit::fixtures::ScratchDir::new(&std::env::temp_dir(), "jfl-starved");
        let scratch = scratch.unwrap();
        let root = std::fs::canonicalize(scratch.path()).unwrap().join("wt");
        let mut files = vec![
            (
                "a/Main.java".to_owned(),
                "package a;\nclass Main { Other other; }\n",
            ),
            ("a/Other.java".to_owned(), "package a;\nclass Other {}\n"),
            (
                "z/Far.java".to_owned(),
                "package a;\nclass Far extends Other {}\n",
            ),
        ];
        files.extend((0..1100).map(|n| (format!("b/C{n}.java"), "package b;\nclass C {}\n")));
        let files: Vec<(&str, &[u8])> = files
            .iter()
            .map(|(path, text)| (path.as_str(), text.as_bytes()))
            .collect();
        let _repo = jfl_testkit::fixtures::git::Repo::init(&root, &files).unwrap();
        let runtime = super::super::ports::runtime().unwrap();
        let entered = runtime.enter();
        let pool = TokioPool::current().unwrap();
        let mut views = Views::open(scratch.path(), &pool, "t9", &[]).unwrap();
        drop(entered);
        let view = FileUri::from_path(root.to_str().unwrap()).unwrap();
        let late = std::time::Duration::ZERO;
        views.queries.definition_budget = late;
        views.queries.references_budget = late;
        let methods = [messages::References::NAME, messages::Implementations::NAME];

        // when: both lists are asked for before each slice, with and without time for the lists themselves;
        // once all are read; and with time for all
        let mut indexing = Vec::new();
        loop {
            for budget in [late, QueryConfig::default().references_budget] {
                views.queries.references_budget = budget;
                for method in methods {
                    indexing.push(list(&runtime, &mut views, &root, method));
                }
            }
            if let Some(step) = views.background() {
                runtime.block_on(step);
            }
            if views.engine.unread(&view) == 0 {
                break;
            }
        }
        views.queries.references_budget = late;
        let settled = methods.map(|method| list(&runtime, &mut views, &root, method));
        let budgets = QueryConfig::default();
        views.queries.definition_budget = budgets.definition_budget;
        views.queries.references_budget = budgets.references_budget;
        let whole = methods.map(|method| list(&runtime, &mut views, &root, method));

        // then: never a list, and "ask again" only while there is something left to read
        let code = |code: ErrorCode| Err(i64::from(code.code()));
        assert!(indexing.len() >= 4, "{indexing:?}");
        assert!(
            indexing.iter().all(|a| *a == code(ErrorCode::Indexing)),
            "{indexing:?}"
        );
        assert_eq!(settled, [code(ErrorCode::NoList), code(ErrorCode::NoList)]);
        let files = |names: &[&str]| Ok(names.iter().map(|n| (*n).to_owned()).collect());
        assert_eq!(
            whole,
            [files(&["Far.java", "Main.java"]), files(&["Far.java"])]
        );
    }

    #[test]
    fn should_say_unaddressed_not_capped_when_a_symbol_has_no_id() {
        // given: two matches, one of them with no symbol identity
        let at = Range::new(Position::new(0, 0), Position::new(0, 1)).unwrap();
        let worktree = FileUri::from_path("/w").unwrap();
        let symbol = |id: Option<&str>| WorkspaceSymbol {
            name: "A".to_owned(),
            kind: DeclKind::Class,
            symbol: id.map(|t| jfl_domain::SymbolId::parse(t).unwrap()),
            location: Location {
                uri: FileUri::from_path("/w/A.java").unwrap(),
                range: at,
            },
            container: None,
        };
        let symbols = Symbols {
            view: View {
                worktree,
                head: None,
                generation: Generation(1),
            },
            symbols: vec![symbol(Some("a.A")), symbol(None)],
            completeness: Completeness::because(IncompleteReason::Deadline),
            missed: Missed::Deadline,
            position_encoding: PositionEncoding::Utf16,
        };

        // when
        let result = symbols_result(&symbols);

        // then
        assert_eq!(result.symbols.len(), 1);
        let reasons = result.completeness.incomplete_because();
        assert!(
            reasons
                .iter()
                .any(|r| r == "1 matching declarations have no symbol id and are not listed"),
            "{reasons:?}"
        );
        assert!(!reasons.iter().any(|r| r.contains("capped")), "{reasons:?}");
    }
}
