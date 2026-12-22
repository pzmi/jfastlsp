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
//! - Every other method is answered as the host's [`super::service::Unwired`] would: `jfl/status`
//!   with the daemon (its views arrive with IDX-13), the rest with an error, never a claim.

use std::collections::BTreeSet;
use std::fs::File;
use std::io::{Read, Write as _};
use std::path::Path;
use std::sync::Arc;

use jfl_adapter_fs::{FsConfig, FsSourceTree};
use jfl_adapter_git::{GitConfig, GitRepoProbe};
use jfl_adapter_ipc::Call;
use jfl_adapter_store::{Blake3, DiskSummaryStore};
use jfl_application::Sources as _;
use jfl_application::queries::{
    definition, document_symbols, hover, implementations, references, workspace_symbols,
};
use jfl_application::syntax_indexer::{MAX_SOURCE_BYTES, strip_bom};
use jfl_application::{
    ClockDeadline, CountingClock, DocumentSymbols, Hover, Pinned, QueryCache, QueryConfig,
    QueryError, ReferencesQuery, ServiceConfig, ServiceError, Summary, SymbolFilter, SymbolQuery,
    Symbols, ViewService, WorkspaceSymbol,
};
use jfl_domain::{
    Envelope, FileUri, Freshness, IncompleteReason, Location, Position, PositionEncoding, RelPath,
    View,
};
use jfl_protocol::codec;
use jfl_protocol::envelope::{
    ClaimedCompleteness, Operation, Query, WireLocation, WireRange, WireTarget, WireView,
};
use jfl_protocol::messages::{
    self, DocumentSymbolsParams, DocumentSymbolsResult, HoverResult, Method, PositionParams,
    ReferenceSummary, ReferencesParams, SymbolKind, SymbolsParams, SymbolsResult, WireCountsReason,
    WireDocumentSymbol, WireSymbol,
};
use jfl_protocol::rpc::ErrorCode;
use jfl_protocol::{DocumentUri, SCHEMA_VERSION, WireEnvelope};

use super::ports::{SystemClock, TokioPool};
use super::service::{Context, Overlay, Service, Working, error_body, result_body, unwired};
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

/// The summaries one background step writes to the store: about 10 to 60 ms of writes on the
/// bench VM (30 to 250 µs each, IDX-09), so a request waits at most that long behind one.
pub const WRITE_SLICE: usize = 256;

/// Where the summary store lives under the state directory.
pub const STORE_DIR: &str = "summaries";

type Engine = ViewService<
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
    Hover(Hover),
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
            Self::Hover(hover) => Self::Hover(Hover {
                envelope: hover
                    .envelope
                    .respelled(from, to)
                    .unwrap_or_else(|| hover.envelope.clone()),
                ..hover
            }),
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
            Self::Hover(hover) => hit_files(&hover.envelope),
            Self::DocumentSymbols(..) => BTreeSet::new(),
            Self::Symbols(symbols) => symbols.symbols.iter().map(|s| &s.location.uri).collect(),
        }
    }
}

impl Views {
    /// The views of a daemon whose state directory is `state` (the store under
    /// `state/summaries`, created `0700` by the store), its blocking jobs on `pool`; `owner` names
    /// its cookies (ASCII letters and digits).
    pub fn open(state: &Path, pool: &TokioPool, owner: &str) -> Result<Self, String> {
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
        Ok(Self {
            engine,
            cache: QueryCache::new(languages::resolvers()),
            queries: QueryConfig::default(),
            clock: SystemClock,
            opened: BTreeSet::new(),
            over_limit: BTreeSet::new(),
            unknown_ignores: BTreeSet::new(),
            settle: false,
            write_back: false,
        })
    }

    async fn answer_call(&mut self, call: &Call, context: &Context<'_>) -> Vec<u8> {
        let id = call.id.clone();
        let asked = match Asked::read(call) {
            None => return unwired(call, context),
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
                result_body(id, &WireEnvelope::from_domain(&envelope, query))
            }
            (Ok(Found::Hover(found)), _) => result_body(id, &hover_result(&found)),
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
        let answer = answer.map_err(|e| match e {
            ServiceError::NotInWorktree => (ErrorCode::NotInWorktree, e.to_string()),
            other => (ErrorCode::InternalError, other.to_string()),
        })?;
        if self.opened.insert(answer.view.clone()) {
            self.settle = true;
        }
        self.warn_once_over_limit(&answer);
        self.warn_once_of_unknown_ignores(&answer.view);
        let head = self
            .engine
            .ports()
            .1
            .resolve_blocking(&file)
            .ok()
            .flatten()
            .and_then(|worktree| jfl_adapter_git::snapshot::head_commit(&worktree).ok())
            .flatten()
            .and_then(|id| jfl_domain::ObjectId::parse(id.as_str()).ok());
        let pending = self
            .engine
            .registry()
            .view(&answer.view)
            .map_or(0, |v| u32::try_from(v.dirty.len()).unwrap_or(u32::MAX));
        let pinned = Pinned {
            answer: &answer,
            head,
            // When the generation was reconciled is not recorded yet: `None`, never a guess.
            freshness: Freshness {
                synced_at: None,
                pending_events: pending,
            },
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
        let sources = self.engine.sources();
        let (queries, cache, clock) = (&self.queries, &self.cache, &self.clock);
        let budget = match asked {
            Asked::Position(Operation::Def | Operation::Hover, _) => queries.definition_budget,
            Asked::Symbols(_) => queries.symbols_budget,
            _ => queries.references_budget,
        };
        let deadline = ClockDeadline::new(clock, budget);
        let found = match asked {
            Asked::Position(Operation::Hover, _) => hover(
                &pinned, &sources, position, encoding, queries, &deadline, cache,
            )
            .await
            .map(Found::Hover),
            Asked::Position(Operation::Impls, _) => implementations(
                &pinned, &sources, position, encoding, queries, &deadline, cache,
            )
            .await
            .map(Found::Envelope),
            Asked::Position(..) => definition(
                &pinned, &sources, position, encoding, queries, &deadline, cache,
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
                references(
                    &pinned, &sources, query, encoding, queries, &deadline, cache,
                )
                .await
                .map(Found::Envelope)
            }
            Asked::DocumentSymbols(_) => {
                let view = View {
                    worktree: answer.view.clone(),
                    head,
                    generation: answer.generation.generation,
                };
                document_symbols(&pinned, &sources, encoding)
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
                    workspace_symbols(
                        &pinned, &sources, query, encoding, queries, &deadline, cache,
                    )
                    .await,
                ))
            }
        };
        let id = answer.id;
        let respell = super::spelling::client_root(asked_file, &answer.view)
            .map(|to| (answer.view.clone(), to));
        drop(answer);
        // The pin is let go whatever the query found; a registry that refuses is this service's
        // defect, and the answer stands.
        let _released = self.engine.finish(id);
        let found = match respell {
            Some((from, to)) => found.map(|found| found.respelled(&from, &to)),
            None => found,
        };
        found.map_err(|e| {
            let code = match e {
                QueryError::NoSymbol => ErrorCode::NoSymbol,
                QueryError::Position(_) => ErrorCode::PositionOutOfRange,
                QueryError::NotInGeneration | QueryError::Changed => ErrorCode::ContentModified,
            };
            (code, e.to_string())
        })
    }
}

/// Writes a warning to the daemon's log. One that cannot be written (a full disk) is lost, where
/// `eprintln!` would panic and take the answer with it.
fn warn(event: core::fmt::Arguments<'_>) {
    let _lost = writeln!(std::io::stderr(), "jfl daemon: WARN {event}");
}

impl Views {
    /// Drops what is kept here for the views closed since the last call: before a view opened again
    /// at the same path is taken for one already settled.
    fn let_go(&mut self) {
        for root in self.engine.take_closed() {
            self.opened.remove(&root);
            self.over_limit.remove(&root);
            self.unknown_ignores.remove(&root);
            self.cache.forget(&root);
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
        None
    }
}

/// `jfl/hover`'s result for what [`hover`] found: the first declaration described, and the
/// status line's reasons when the target is unresolved. The reference summary arrives with
/// IDX-11.
fn hover_result(found: &Hover) -> HoverResult {
    let envelope = &found.envelope;
    let first = found.declarations.first();
    let target = envelope.target().map(WireTarget::from);
    let status = found.status_line();
    HoverResult {
        schema_version: SCHEMA_VERSION,
        position_encoding: envelope.position_encoding(),
        view: WireView::from(envelope.view()),
        range: found.range.map(WireRange),
        signature: first.map(|d| d.signature.clone()),
        documentation: first.and_then(|d| d.documentation.clone()),
        module: Some(found.module.to_string()),
        references: found.references.as_ref().map(|r| ReferenceSummary {
            exact: r.exact,
            possible: r.possible,
            complete: r.complete,
            reasons: r
                .reasons
                .iter()
                .map(|r| WireCountsReason {
                    why: r.reason.to_string(),
                    passing: r.passing,
                })
                .collect(),
        }),
        unresolved: target.is_none().then(|| {
            status
                .strip_prefix("unresolved: ")
                .unwrap_or(&status)
                .to_owned()
        }),
        target,
        status: Some(status),
    }
}

/// `jfl/documentSymbols`' result: the declarations of `uri` in source order, each after its
/// parent (by index).
fn document_symbols_result(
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
fn symbols_result(symbols: &Symbols) -> SymbolsResult {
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
/// disk was not written after that text arrived (plan §4.4: then the disk wins).
fn overlay_differs(open: &OpenDocuments<'_, Overlay>, file: &FileUri) -> bool {
    let Some(overlay) = open.get(file) else {
        return false;
    };
    let path = Path::new(file.path());
    let Ok(meta) = std::fs::metadata(path) else {
        // No file: the buffer is the only text, and the index holds none of it.
        return true;
    };
    if disk_written_after(&meta, overlay) {
        return false;
    }
    let limit = u64::try_from(MAX_SOURCE_BYTES.saturating_add(4)).unwrap_or(u64::MAX);
    let mut bytes = Vec::new();
    let read = File::open(path).and_then(|file| file.take(limit).read_to_end(&mut bytes));
    read.is_err() || strip_bom(&bytes) != overlay.text.as_bytes()
}

fn disk_written_after(meta: &std::fs::Metadata, overlay: &Overlay) -> bool {
    match (meta.modified().ok(), overlay.disk) {
        (Some(now), Some(then)) => now > then,
        (Some(_), None) => true,
        (None, _) => false,
    }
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
        let mut views = Views::open(scratch.path(), &pool, "t30").unwrap();
        drop(entered);
        let server = ServerInfo {
            version: "0.1.0".to_owned(),
            pid: 1,
        };
        let overlays = BTreeMap::new();
        let context = Context {
            server: &server,
            overlays: &overlays,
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
