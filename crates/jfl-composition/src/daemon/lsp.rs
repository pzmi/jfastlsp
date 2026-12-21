//! `jfl lsp` (plan §2.5, ADR 0034): the stdio language server, a thin proxy over the daemon
//! (ADR 0016). The LSP adapter runs the session ([`jfl_adapter_lsp::serve`]: framing, the main
//! loop, the pool, cancellation bookkeeping); this module is its [`Handler`] and the link to the
//! daemon.
//!
//! - **Lifecycle.** `initialize` is answered on the main loop at once, never waiting on the daemon
//!   or its indexing (plan §2.5): the daemon is started by the first request that needs it. Before
//!   `initialize` every request is answered `ServerNotInitialized` (-32002) and a notification is
//!   dropped (LSP 3.17); after it an unknown request is `MethodNotFound`. `shutdown` answers
//!   `null`, after which every request is `InvalidRequest`; `exit` ends the session, and the
//!   process exits 0 when `shutdown` came first and 1 otherwise; an input that ends (or whose
//!   framing is lost) without `exit` is the same ([`exit_code`]). Pinned by the lifecycle
//!   transcripts of `fixtures/lsp/`.
//! - **Encodings.** `utf-8` when the client offers it, `utf-16` otherwise
//!   ([`translate::negotiate`]); every position the client sends and every range answered is in
//!   it, converted only by `jfl-domain`.
//! - **Document sync** (plan §4.4). The session keeps each open document's text, applies
//!   `didChange`'s ranged edits to it ([`Document::apply`]) and sends the daemon the whole new
//!   text with the client's version, so the daemon's overlays never apply an edit themselves. A
//!   change that does not fit the text leaves the document *parted*: the daemon's overlay is
//!   dropped and every request on it is answered `ContentModified` until the client opens it
//!   again. A column past its line's end is clamped to the end for an open document (LSP 3.17);
//!   for any other file the daemon refuses it.
//! - **The link.** One thread owns the daemon proxy ([`Proxy`]) and takes notifications and
//!   requests from one bounded queue ([`LINK_QUEUE`]) in the order the main loop read them, so a
//!   request is asked after every change the client sent before it. A request is queued on the
//!   main loop and its job on the pool waits for the link's answer; the link asks the daemon one
//!   request at a time (the daemon serves them one at a time anyway). A cancel for a request still
//!   waiting for the link is answered `RequestCancelled` at once and the request is never asked
//!   (the main loop sets its flag and wakes its job, [`Handler::cancelled`]); one cancelled while
//!   the daemon works on it is answered `RequestCancelled` when the daemon is done; a cancel after
//!   the answer changes nothing. Pinned by `tests/lsp.rs` (each order forced) and
//!   `fixtures/lsp/cancel-after-completion.jsonl`. A daemon that dies is reconnected to, or started again, and
//!   the open documents are sent again before the request (the proxy's reconnect, plan §5.2;
//!   pinned by `crates/jfl-cli/tests/lsp_daemon.rs`).
//! - **Deadlines** (plan §2.7). The daemon's query answers within its internal deadline (300 ms
//!   for a definition), partly and saying so. Each request has one deadline, [`CALL_BUDGET`]
//!   from its dispatch on the main loop, below the plugin's `requestTimeout`: the link asks the
//!   daemon with what is left of it (every wait of the proxy's call, a daemon start included, is
//!   cut there), and a request whose deadline passed while it waited behind others is not asked
//!   at all. Either way it is answered `ServerCancelled` (-32802, LSP 3.17: the client may
//!   retry). The link takes one request at a time and each ends by its own deadline, so a request
//!   queued behind others is answered by its deadline too (theirs come no later). Pinned by
//!   `lsp::tests::should_answer_server_cancelled_without_asking_when_the_deadline_passed_in_the_queue`
//!   and `::should_answer_server_cancelled_when_the_call_ended_on_a_held_spawn_lock`.
//!
//! - **Pushed diagnostics** (LSP-04, plan §2.5, §3.2). A client whose `initialize` declares
//!   `textDocument.publishDiagnostics` ([`translate::wants_diagnostics`]) gets its open documents'
//!   syntax diagnostics as `textDocument/publishDiagnostics`, with the version they were computed
//!   for (none for the disk's content) and ranges in the negotiated encoding, counted by the daemon
//!   on the very text it compiled. The link asks the daemon for them on every connection
//!   (`jfl/watchDiagnostics`) and connects, starting the daemon, at the first `didOpen` rather than
//!   the first request. Between items it waits on the daemon's connection and on its queue at
//!   once ([`jfl_adapter_ipc::Bell`]: the session rings it with every item it queues), and hands on
//!   each publication the proxy did not find stale through the session's [`Notifier`]. It clears a
//!   closed document itself, whether or not the close reached a daemon. Pinned by the transcripts
//!   `fixtures/lsp/diagnostics-*.jsonl` and
//!   `tests/pushed_diagnostics.rs::should_publish_the_empty_set_when_a_document_closes_and_no_daemon_can_be_reached`.
//!
//! - **Navigation** (LSP-03, plan §2.2, §2.5). Each method asks the daemon's one `jfl/` method
//!   ([`Ask`]) and maps its answer in [`translate`]: `textDocument/definition` the `exact`
//!   locations, or a proved owner's overload set, or nothing ([`translate::definition`]);
//!   `textDocument/references` the `exact` hits, then in `superset` mode the `possible` ones
//!   ([`translate::references`]; the mode is the client's `initializationOptions.referencesMode`
//!   or [`translate::DEFAULT_REFERENCES_MODE`], read once at `initialize`), the `possible` ones
//!   nearest the asked position first (the daemon ranks them when asked, `proximity`) and at most
//!   the session's limit of them (`initializationOptions.referencesLimit`, `0` for no limit, or
//!   [`translate::DEFAULT_REFERENCES_LIMIT`]; `exact` is never cut, ADR 0040), the cut said
//!   by `window/showMessage` before the result (not once the request is cancelled) and, as a
//!   bound, in `superset` mode's hover counts (LSP-07; pinned by
//!   `fixtures/lsp/references-proximity.jsonl`, `references-limit.jsonl`,
//!   `references-default-limit.jsonl` and `references-no-limit.jsonl`);
//!   `textDocument/implementation` `exact` then `possible`; `textDocument/hover` Markdown with the
//!   daemon's status line, LSP's only completeness channel; `textDocument/documentSymbol` the
//!   document's declarations, nested; `workspace/symbol` the worktree of `initialize`'s `rootUri`
//!   (or first workspace folder), searched by `jfl/symbols`. Pinned by the transcripts
//!   `fixtures/lsp/{references-*,hover,implementation,document-symbol,workspace-symbol}.jsonl`.
//!   `documentSymbol` nests (`DocumentSymbol[]`) only for a client that declares
//!   `hierarchicalDocumentSymbolSupport`, and is flat (`SymbolInformation[]`) otherwise
//!   (`fixtures/lsp/document-symbol-flat.jsonl`); `workspaceSymbolProvider` is offered only with a
//!   root, and `workspace/symbol` without one is `RequestFailed` (-32803,
//!   `fixtures/lsp/workspace-symbol-no-root.jsonl`). A daemon of an older build that does not know
//!   a method answers `MethodNotFound`, which the session turns into `RequestFailed` saying what
//!   works today ([`OLDER_DAEMON`]).

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ffi::OsString;
use std::io;
use std::num::NonZeroUsize;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, SyncSender, TryRecvError, sync_channel};
use std::thread;
use std::time::{Duration, Instant};

use jfl_adapter_ipc::{Bell, LockError, Ringer, SocketPath, StateDir};
use jfl_adapter_lsp::document::Document;
use jfl_adapter_lsp::translate::ReferencesMode;
use jfl_adapter_lsp::translate::{self, Echo, UriBook};
use jfl_adapter_lsp::transport::End;
use jfl_adapter_lsp::{
    Cancel, Config, Dispatch, Ended, Handler, Job, Notification, Notifier, Reply, Request,
    RequestId, serve,
};
use jfl_domain::{FileUri, PositionEncoding};
use jfl_protocol::messages::{
    ClientKind, Definition, DocumentSymbols, DocumentSymbolsParams, DocumentSymbolsResult, Hover,
    HoverResult, Implementations, PositionParams, References, ReferencesParams, Symbols,
    SymbolsParams, SymbolsResult,
};
use jfl_protocol::rpc::{ErrorCode, Outcome};
use jfl_protocol::{DocumentUri, WireEnvelope};

use super::ProcessLauncher;
use super::proxy::{Budget, Proxy, ProxyError};

/// Items waiting for the link: a client that sends faster than the daemon answers is held back
/// (the main loop waits to queue), never buffered without bound.
pub const LINK_QUEUE: usize = 64;

/// The longest one request waits for the daemon, a daemon start included: under Claude Code's
/// `requestTimeout` of 10 s (plan §2.6), so the client sees this error rather than its own
/// timeout.
pub const CALL_BUDGET: Duration = Duration::from_secs(8);

/// LSP 3.17's `ServerCancelled`: the server gave up on the request (here: its deadline passed),
/// and the client may send it again.
pub const SERVER_CANCELLED: ErrorCode = ErrorCode::Other(-32802);

/// LSP 3.17's `RequestFailed`: a well-formed request the server cannot serve here (no root for
/// `workspace/symbol`, or a daemon of an older build without the method).
pub const REQUEST_FAILED: ErrorCode = ErrorCode::Other(-32803);

/// What a request is answered when the daemon, of the same major but an older build, does not
/// know its `jfl/` method. The session does not stop that daemon itself, as the proxy stops one
/// of another major (`Proxy::stop_incompatible`, ADR 0021): every other client of the same major
/// may be the older build, and each would stop the other's daemon in turn. What works today is
/// ending that `jfl daemon` process, or waiting for its idle exit (`--idle-timeout`), after which
/// the next request starts this build's; there is no `jfl daemon stop` before IDX-13.
///
/// Pinned by: `tests/lsp.rs::should_answer_request_failed_when_an_older_daemon_lacks_the_method`.
pub const OLDER_DAEMON: &str = "the running jfl daemon is an older build without this method: \
     end its `jfl daemon` process (or wait for its idle exit) and the next request starts this build's";

/// The navigation methods, each asked of the daemon by one `jfl/` method ([`Ask`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Navigation {
    Definition,
    References,
    Hover,
    Implementation,
    DocumentSymbol,
    WorkspaceSymbol,
}

impl Navigation {
    /// Every navigation method by its LSP name: the one list both [`Navigation::of`] and
    /// [`served`] read.
    const ALL: [(Self, &'static str); 6] = [
        (Self::Definition, "textDocument/definition"),
        (Self::References, "textDocument/references"),
        (Self::Hover, "textDocument/hover"),
        (Self::Implementation, "textDocument/implementation"),
        (Self::DocumentSymbol, "textDocument/documentSymbol"),
        (Self::WorkspaceSymbol, "workspace/symbol"),
    ];

    /// The navigation method named `method`, if it is one.
    fn of(method: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .find(|(_, name)| *name == method)
            .map(|(navigation, _)| *navigation)
    }
}

/// What `initialize` decided for the rest of the session; there is none before it, so nothing
/// can read a default in its place.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Initialized {
    /// What `textDocument/references` sends ([`translate::references_mode`]).
    references: ReferencesMode,
    /// The most `possible` locations it sends ([`translate::references_limit`]); `None`: all,
    /// which only a client that names `0` gets.
    limit: Option<NonZeroUsize>,
    /// The worktree `workspace/symbol` searches ([`translate::workspace_root`]).
    root: Option<DocumentUri>,
    /// Whether `textDocument/documentSymbol` nests ([`translate::wants_hierarchical_symbols`]).
    hierarchical: bool,
}

/// Whether `method` is a request served: the lifecycle's two and [`Navigation::ALL`]; any other
/// is `MethodNotFound` (after `initialize`).
fn served(method: &str) -> bool {
    matches!(method, "initialize" | "shutdown") || Navigation::of(method).is_some()
}

/// One question for the daemon: the `jfl/` method an LSP request is served by, with its params.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ask {
    /// `jfl/definition`, for `textDocument/definition`.
    Definition(PositionParams),
    /// `jfl/hover`, for `textDocument/hover`.
    Hover(PositionParams),
    /// `jfl/references`, for `textDocument/references`.
    References(ReferencesParams),
    /// `jfl/implementations`, for `textDocument/implementation`.
    Implementations(PositionParams),
    /// `jfl/documentSymbols`, for `textDocument/documentSymbol`.
    DocumentSymbols(DocumentSymbolsParams),
    /// `jfl/symbols`, for `workspace/symbol`.
    Symbols(SymbolsParams),
}

/// The daemon's answer to an [`Ask`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// A definition's, references' or implementations' envelope.
    Envelope(WireEnvelope),
    /// A hover.
    Hover(HoverResult),
    /// A document's declarations.
    DocumentSymbols(DocumentSymbolsResult),
    /// A worktree's matching symbols.
    Symbols(SymbolsResult),
}

/// Why the daemon gave no answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    /// The error code the client gets.
    pub code: ErrorCode,
    /// The message it gets.
    pub message: String,
}

impl Failure {
    fn new(code: ErrorCode, message: impl Into<String>) -> Self {
        Self {
            code,
            message: message.into(),
        }
    }
}

/// The daemon as the link drives it: the proxy ([`ProxyDaemon`]), or a test's stand-in.
pub trait Daemon {
    /// The client opened `uri` (or reopened it) with `text`.
    fn open(&mut self, uri: DocumentUri, version: i32, text: String);
    /// The client's document `uri` is now `text`.
    fn change(&mut self, uri: DocumentUri, version: i32, text: String);
    /// The client closed `uri`, or it parted from the client's text.
    fn close(&mut self, uri: &DocumentUri);
    /// The daemon's answer to `ask`, within `budget`.
    fn ask(&mut self, ask: Ask, budget: Duration) -> Result<Answer, Failure>;

    /// The client takes pushed diagnostics, ranges in `encoding`, sent through `notifier`. None
    /// by default.
    fn watch(&mut self, encoding: PositionEncoding, notifier: Notifier) {
        let _ = (encoding, notifier);
    }

    /// Hands on the diagnostics the daemon published since the last call, without waiting. None
    /// by default.
    fn publish(&mut self) {}

    /// Waits until the session queues an item or the daemon sends something; `false` when this
    /// daemon cannot wait so (the link then waits on its queue alone). `false` by default.
    fn idle(&mut self) -> bool {
        false
    }
}

/// What the main loop hands the link, in the order the client sent it.
pub enum Item {
    /// A document opened.
    Open(DocumentUri, i32, String),
    /// A document's whole new text.
    Change(DocumentUri, i32, String),
    /// A document closed.
    Close(DocumentUri),
    /// The client takes pushed diagnostics.
    Watch(PositionEncoding, Notifier),
    /// A request for the daemon: what it asks, its deadline, its cancel flag, and where the answer
    /// goes.
    Ask {
        /// The daemon's method and params.
        ask: Ask,
        /// When the request must be answered by: [`CALL_BUDGET`] after its dispatch.
        deadline: Instant,
        /// Set by the session's main loop when `$/cancelRequest` names the request.
        cancel: Arc<AtomicBool>,
        /// The answer's way back to the job.
        reply: SyncSender<Result<Answer, Failure>>,
    },
}

/// The link's loop: every item in order, until the session drops its end of the queue; between
/// items, the daemon's publications handed on ([`Daemon::publish`]), waiting on the queue and the
/// daemon at once where the daemon can ([`Daemon::idle`]).
pub fn link<D: Daemon>(items: &Receiver<Item>, daemon: &mut D) {
    loop {
        loop {
            match items.try_recv() {
                Ok(item) => apply(item, daemon),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }
        daemon.publish();
        if !daemon.idle() {
            match items.recv() {
                Ok(item) => apply(item, daemon),
                Err(_) => return,
            }
        }
    }
}

fn apply<D: Daemon>(item: Item, daemon: &mut D) {
    match item {
        Item::Open(uri, version, text) => daemon.open(uri, version, text),
        Item::Change(uri, version, text) => daemon.change(uri, version, text),
        Item::Close(uri) => daemon.close(&uri),
        Item::Watch(encoding, notifier) => daemon.watch(encoding, notifier),
        Item::Ask {
            ask,
            deadline,
            cancel,
            reply,
        } => {
            let left = deadline.saturating_duration_since(Instant::now());
            let answer = if cancel.load(Ordering::Acquire) {
                Err(Failure::new(
                    ErrorCode::RequestCancelled,
                    "the request was cancelled",
                ))
            } else if left.is_zero() {
                Err(Failure::new(
                    SERVER_CANCELLED,
                    "the request's deadline passed while it waited for the daemon: ask again",
                ))
            } else {
                daemon.ask(ask, left)
            };
            // A job that is gone was cancelled before it ran: nobody waits.
            let _ = reply.send(answer);
        }
    }
}

/// The session's phase, shared with [`exit_code`] once the session is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Phase {
    /// Before `initialize`.
    Starting = 0,
    /// Initialized.
    Running = 1,
    /// After `shutdown`.
    ShutDown = 2,
    /// `exit` after `shutdown`.
    ExitedClean = 3,
    /// `exit` without `shutdown`.
    ExitedEarly = 4,
}

impl Phase {
    fn of(value: u8) -> Self {
        match value {
            1 => Self::Running,
            2 => Self::ShutDown,
            3 => Self::ExitedClean,
            4 => Self::ExitedEarly,
            _ => Self::Starting,
        }
    }
}

/// The process's exit code once its session `ended` in `phase`: 0 only when `shutdown` came first
/// (then `exit`, or the input's end between frames), 1 otherwise (plan §2.5).
///
/// Pinned by: `lsp::tests::should_exit_zero_only_after_shutdown_when_the_session_ends` and the
/// lifecycle transcripts.
#[must_use]
pub fn exit_code(phase: Phase, ended: &Ended) -> u8 {
    let clean_end = matches!(ended.input, End::Exit | End::Eof) && ended.output.is_none();
    match phase {
        Phase::ExitedClean | Phase::ShutDown if clean_end => 0,
        _ => 1,
    }
}

/// The session's state: the [`Handler`] the adapter drives.
pub struct Session {
    phase: Arc<AtomicU8>,
    encoding: PositionEncoding,
    /// What `initialize` decided; `None` before it.
    initialized: Option<Initialized>,
    version: String,
    docs: HashMap<FileUri, Document>,
    parted: HashSet<FileUri>,
    book: Arc<UriBook>,
    link: SyncSender<Item>,
    /// The cancel flag and the answer's way back of each request queued for the link, by id
    /// (pruned once the link and the job let theirs go).
    flags: HashMap<RequestId, Waiting>,
    /// Rung after every item queued, for a link that waits on the daemon too.
    ringer: Option<Ringer>,
    /// The session's own notifications, once the adapter hands it over.
    notifier: Option<Notifier>,
}

/// A request queued for the link, as the main loop can still reach it.
type Waiting = (Arc<AtomicBool>, SyncSender<Result<Answer, Failure>>);

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Session")
            .field("phase", &self.phase())
            .field("encoding", &self.encoding)
            .field("docs", &self.docs.len())
            .finish_non_exhaustive()
    }
}

impl Session {
    /// A session before `initialize`, handing the daemon's work to `link`, reporting its phase in
    /// `phase` (for [`exit_code`]) and naming itself `version` to the client.
    #[must_use]
    pub fn new(link: SyncSender<Item>, phase: Arc<AtomicU8>, version: &str) -> Self {
        phase.store(Phase::Starting as u8, Ordering::Release);
        Self {
            phase,
            encoding: PositionEncoding::Utf16,
            initialized: None,
            version: version.to_owned(),
            docs: HashMap::new(),
            parted: HashSet::new(),
            book: Arc::new(UriBook::default()),
            link,
            flags: HashMap::new(),
            ringer: None,
            notifier: None,
        }
    }

    /// The same session ringing `ringer` after every item it queues for the link.
    #[must_use]
    pub fn with_ringer(mut self, ringer: Ringer) -> Self {
        self.ringer = Some(ringer);
        self
    }

    fn phase(&self) -> Phase {
        Phase::of(self.phase.load(Ordering::Acquire))
    }

    fn set(&self, phase: Phase) {
        self.phase.store(phase as u8, Ordering::Release);
    }

    fn send(&self, item: Item) -> bool {
        let sent = self.link.send(item).is_ok();
        if let Some(ringer) = &self.ringer {
            ringer.ring();
        }
        sent
    }

    /// The daemon's params for a position request on `uri` at `position`: the position clamped
    /// within an open document's text (LSP 3.17), as sent for any other file; an error reply when
    /// the document parted from the client's text or the position cannot be in it.
    fn at(
        &self,
        uri: &DocumentUri,
        position: jfl_adapter_lsp::Position,
    ) -> Result<PositionParams, Reply> {
        let file = uri.file();
        if self.parted.contains(file) {
            return Err(parted());
        }
        let at = match self.docs.get(file) {
            Some(doc) => doc
                .clamp(position, self.encoding)
                .map_err(|e| Reply::error(ErrorCode::InvalidParams, e.to_string()))?,
            None => jfl_domain::Position::new(position.line, position.character),
        };
        Ok(PositionParams {
            uri: uri.clone(),
            line: at.line(),
            col: at.column(),
            position_encoding: self.encoding,
            clamp: true,
        })
    }

    /// What `method`'s `params` ask the daemon, and the document its locations echo; an error
    /// reply when they cannot be asked.
    fn asked(
        &self,
        initialized: &Initialized,
        method: Navigation,
        params: serde_json::Value,
    ) -> Result<(Ask, Option<DocumentUri>), Reply> {
        let invalid = |message: &str| Reply::error(ErrorCode::InvalidParams, message);
        let position = |params| {
            translate::text_document_position(params)
                .ok_or_else(|| invalid("not a text document position"))
        };
        match method {
            Navigation::References => {
                let (uri, position, include_declaration) = translate::reference_position(params)
                    .ok_or_else(|| invalid("not a text document position"))?;
                let at = self.at(&uri, position)?;
                let ask = Ask::References(ReferencesParams {
                    at,
                    exact_only: initialized.references == ReferencesMode::Exact,
                    include_declaration,
                    // Only `superset` sends `possible`, nearest first.
                    proximity: initialized.references == ReferencesMode::Superset,
                });
                Ok((ask, Some(uri)))
            }
            Navigation::DocumentSymbol => {
                let uri = translate::text_document(&params)
                    .ok_or_else(|| invalid("not a text document"))?;
                if self.parted.contains(uri.file()) {
                    return Err(parted());
                }
                let ask = Ask::DocumentSymbols(DocumentSymbolsParams {
                    uri: uri.clone(),
                    position_encoding: self.encoding,
                });
                Ok((ask, Some(uri)))
            }
            Navigation::WorkspaceSymbol => {
                let query =
                    translate::symbol_query(&params).ok_or_else(|| invalid("not a query"))?;
                // The capability is not advertised without a root; a client that asks anyway is
                // told so, never sent an empty list.
                let worktree = initialized.root.clone().ok_or_else(|| {
                    Reply::error(
                        REQUEST_FAILED,
                        "initialize named no rootUri or workspace folder to search",
                    )
                })?;
                let ask = Ask::Symbols(SymbolsParams {
                    worktree,
                    query,
                    kind: None,
                    limit: None,
                    position_encoding: self.encoding,
                });
                Ok((ask, None))
            }
            Navigation::Hover => {
                let (uri, p) = position(params)?;
                Ok((Ask::Hover(self.at(&uri, p)?), Some(uri)))
            }
            Navigation::Implementation => {
                let (uri, p) = position(params)?;
                Ok((Ask::Implementations(self.at(&uri, p)?), Some(uri)))
            }
            Navigation::Definition => {
                let (uri, p) = position(params)?;
                Ok((Ask::Definition(self.at(&uri, p)?), Some(uri)))
            }
        }
    }

    /// A navigation request: asked of the daemon through the link, answered on the pool once the
    /// link has the daemon's answer ([`answered`]).
    fn navigate(
        &mut self,
        id: RequestId,
        method: Navigation,
        params: serde_json::Value,
    ) -> Dispatch<UriBook> {
        let Some(initialized) = &self.initialized else {
            return Dispatch::Now(Reply::error(
                ErrorCode::HandshakeRequired,
                "the server is not initialized: send initialize first",
            ));
        };
        let carrier = match method {
            Navigation::Definition => Carrier::Definition,
            Navigation::References => {
                Carrier::References(initialized.references, initialized.limit)
            }
            Navigation::Implementation => Carrier::Implementation,
            Navigation::Hover => Carrier::Hover(initialized.references, initialized.limit),
            Navigation::DocumentSymbol => Carrier::DocumentSymbols {
                hierarchical: initialized.hierarchical,
            },
            Navigation::WorkspaceSymbol => Carrier::Symbols,
        };
        let (ask, named) = match self.asked(initialized, method, params) {
            Ok(asked) => asked,
            Err(reply) => return Dispatch::Now(reply),
        };
        let (reply, answer) = sync_channel(1);
        let cancel = Arc::new(AtomicBool::new(false));
        self.flags
            .retain(|_, (flag, _)| Arc::strong_count(flag) > 1);
        self.flags.insert(id, (Arc::clone(&cancel), reply.clone()));
        let item = Item::Ask {
            ask,
            deadline: Instant::now()
                .checked_add(CALL_BUDGET)
                .unwrap_or_else(Instant::now),
            cancel: Arc::clone(&cancel),
            reply,
        };
        if !self.send(item) {
            return Dispatch::Now(Reply::error(
                ErrorCode::InternalError,
                "the link to the daemon is gone",
            ));
        }
        let notifier = self.notifier.clone();
        Dispatch::Pool(Job::new(move |book: &UriBook, cancelled: &Cancel| {
            let _held = cancel;
            let echo = Echo {
                named: named.as_ref(),
                opened: Some(book),
            };
            match answer.recv() {
                // A request cancelled meanwhile is answered `RequestCancelled`: no warning about
                // a list the client never gets.
                Ok(Ok(found)) => answered(
                    &found,
                    carrier,
                    &echo,
                    notifier.as_ref().filter(|_| !cancelled.is_cancelled()),
                ),
                // No name at the position: LSP's "no definition", "no hover", "no references".
                Ok(Err(failure)) if failure.code == ErrorCode::NoSymbol => {
                    Reply::result(&serde_json::Value::Null)
                }
                // A daemon of an older build of the same major, still running, without this
                // method: the client is told the request failed, never "no such method" for one
                // `initialize` offered ([`OLDER_DAEMON`]).
                Ok(Err(failure)) if failure.code == ErrorCode::MethodNotFound => {
                    Reply::error(REQUEST_FAILED, OLDER_DAEMON)
                }
                Ok(Err(failure)) => Reply::error(failure.code, failure.message),
                Err(_) => Reply::error(ErrorCode::InternalError, "the link to the daemon is gone"),
            }
        }))
    }

    fn opened(&mut self, params: serde_json::Value) {
        let Some((uri, version, text)) = translate::did_open(params) else {
            return;
        };
        let file = uri.file().clone();
        Arc::make_mut(&mut self.book).open(&uri);
        match Document::open(uri.clone(), version, text.clone()) {
            Ok(doc) => {
                self.docs.insert(file.clone(), doc);
                self.parted.remove(&file);
                self.send(Item::Open(uri, version, text));
            }
            Err(_) => {
                self.docs.remove(&file);
                self.parted.insert(file);
                self.send(Item::Close(uri));
            }
        }
    }

    fn changed(&mut self, params: serde_json::Value) {
        let Some((uri, version, changes)) = translate::did_change(params) else {
            return;
        };
        let file = uri.file().clone();
        let Some(doc) = self.docs.get_mut(&file) else {
            return;
        };
        match doc.apply(version, changes, self.encoding) {
            Ok(()) => {
                let item = Item::Change(doc.uri.clone(), version, doc.text().to_owned());
                self.send(item);
            }
            Err(_) => {
                let uri = doc.uri.clone();
                self.docs.remove(&file);
                self.parted.insert(file);
                self.send(Item::Close(uri));
            }
        }
    }

    fn closed(&mut self, params: serde_json::Value) {
        let Some(uri) = translate::did_close(params) else {
            return;
        };
        let file = uri.file().clone();
        Arc::make_mut(&mut self.book).close(&file);
        self.parted.remove(&file);
        let sent = self.docs.remove(&file).map_or(uri, |doc| doc.uri);
        self.send(Item::Close(sent));
    }
}

impl Handler for Session {
    type Snapshot = UriBook;

    fn attach(&mut self, notifier: Notifier) {
        self.notifier = Some(notifier);
    }

    fn snapshot(&self) -> Arc<UriBook> {
        Arc::clone(&self.book)
    }

    fn request(&mut self, request: Request) -> Dispatch<UriBook> {
        let method = request.method.as_str();
        let error = |code, message: &str| Dispatch::Now(Reply::error(code, message));
        match (self.phase(), method) {
            (Phase::Starting, "initialize") => {
                self.encoding = translate::negotiate(&request.params);
                let initialized = Initialized {
                    references: translate::references_mode(&request.params),
                    limit: translate::references_limit(&request.params),
                    root: translate::workspace_root(&request.params),
                    hierarchical: translate::wants_hierarchical_symbols(&request.params),
                };
                let workspace_symbols = initialized.root.is_some();
                self.initialized = Some(initialized);
                if translate::wants_diagnostics(&request.params)
                    && let Some(notifier) = self.notifier.clone()
                {
                    self.send(Item::Watch(self.encoding, notifier));
                }
                self.set(Phase::Running);
                Dispatch::Now(Reply::result(&translate::initialize_result(
                    self.encoding,
                    &self.version,
                    workspace_symbols,
                )))
            }
            // Every request before `initialize`, known or not (LSP 3.17).
            (Phase::Starting, _) => error(
                ErrorCode::HandshakeRequired,
                "the server is not initialized: send initialize first",
            ),
            (_, _) if !served(method) => Dispatch::MethodNotFound,
            (Phase::Running, "initialize") => error(
                ErrorCode::InvalidRequest,
                "the server is already initialized",
            ),
            (Phase::Running, "shutdown") => {
                self.set(Phase::ShutDown);
                Dispatch::Now(Reply::result(&serde_json::Value::Null))
            }
            (Phase::Running, _) => match Navigation::of(method) {
                Some(navigation) => self.navigate(request.id, navigation, request.params),
                None => Dispatch::MethodNotFound,
            },
            (Phase::ShutDown | Phase::ExitedClean | Phase::ExitedEarly, _) => {
                error(ErrorCode::InvalidRequest, "the server is shut down")
            }
        }
    }

    fn notification(&mut self, notification: Notification) {
        let phase = self.phase();
        match notification.method.as_str() {
            "exit" => self.set(if phase == Phase::ShutDown {
                Phase::ExitedClean
            } else {
                Phase::ExitedEarly
            }),
            // Before `initialize` every other notification is dropped (LSP 3.17).
            _ if phase == Phase::Starting => {}
            "textDocument/didOpen" => self.opened(notification.params),
            "textDocument/didChange" => self.changed(notification.params),
            "textDocument/didClose" => self.closed(notification.params),
            _ => {}
        }
    }

    fn cancelled(&mut self, id: &RequestId) {
        if let Some((flag, reply)) = self.flags.remove(id) {
            flag.store(true, Ordering::Release);
            // Wakes a job still waiting for the link; a full channel already holds its answer.
            let _ = reply.try_send(Err(Failure::new(
                ErrorCode::RequestCancelled,
                "the request was cancelled",
            )));
        }
    }

    fn ended(&self) -> bool {
        matches!(self.phase(), Phase::ExitedClean | Phase::ExitedEarly)
    }
}

/// The daemon through a [`Proxy`], built on first use (the state directory is opened and checked
/// then, so a session that asks nothing never touches it), starting the daemon on demand.
pub struct ProxyDaemon {
    config: LspConfig,
    program: PathBuf,
    name: String,
    proxy: Option<Proxy<ProcessLauncher>>,
    docs: BTreeMap<DocumentUri, (i32, String)>,
    /// Pushed diagnostics: their encoding and the session's notifier.
    watch: Option<(PositionEncoding, Notifier)>,
    bell: Option<Bell>,
    retry: Backoff,
}

impl std::fmt::Debug for ProxyDaemon {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProxyDaemon")
            .field("name", &self.name)
            .field("proxy", &self.proxy)
            .finish_non_exhaustive()
    }
}

impl ProxyDaemon {
    /// The daemon of `config`'s state directory, started as `program daemon …` when none runs;
    /// `name` names this client's requests (unique among the state directory's clients).
    #[must_use]
    pub fn new(config: LspConfig, program: &Path, name: &str) -> Self {
        Self {
            config,
            program: program.to_owned(),
            name: name.to_owned(),
            proxy: None,
            docs: BTreeMap::new(),
            watch: None,
            bell: None,
            retry: Backoff::default(),
        }
    }

    /// The same daemon, its link waiting on `bell` and the daemon's connection at once.
    #[must_use]
    pub fn with_bell(mut self, bell: Bell) -> Self {
        self.bell = Some(bell);
        self
    }

    /// With diagnostics watched and a document open, connects (starting the daemon) so the
    /// daemon has the documents and publishes: at the first `didOpen`, and again after the
    /// daemon went away. A daemon that cannot be reached is tried again at an item after a
    /// backoff ([`ATTACH_BACKOFF`], doubled at each failure up to [`ATTACH_BACKOFF_MAX`], reset by
    /// a success), so a daemon that cannot start does not cost every edit a whole wait. The
    /// backoff is a deadline compared at the next item, never a sleep.
    ///
    /// Pinned by: `lsp::tests::should_back_off_doubling_and_reset_when_attaching_fails_then_succeeds`.
    fn attach(&mut self) {
        if self.watch.is_none() || self.docs.is_empty() {
            return;
        }
        if self.retry.blocks(Instant::now()) {
            return;
        }
        let Ok(proxy) = self.proxy() else {
            return;
        };
        if proxy.phase() == super::proxy::ProxyPhase::Ready {
            return;
        }
        if proxy.attach(CALL_BUDGET).is_ok() {
            self.retry.succeeded();
        } else {
            proxy.abandon();
            self.retry.failed(Instant::now());
        }
    }

    fn proxy(&mut self) -> Result<&mut Proxy<ProcessLauncher>, Failure> {
        if self.proxy.is_none() {
            let unusable = |e: &dyn std::fmt::Display| {
                Failure::new(
                    ErrorCode::InternalError,
                    format!("the daemon's state directory is unusable: {e}"),
                )
            };
            let state = StateDir::open(&self.config.state_dir).map_err(|e| unusable(&e))?;
            let socket = SocketPath::of_state(&state).map_err(|e| unusable(&e))?;
            let mut launcher = ProcessLauncher::new(&self.program, state.clone());
            if let Some(idle) = self.config.idle {
                launcher = launcher.with_idle(idle);
            }
            let budget = Budget {
                reply: CALL_BUDGET,
                spawn: CALL_BUDGET,
            };
            let mut proxy =
                Proxy::new(&self.name, ClientKind::Lsp, state, socket, launcher, budget);
            if let Some((encoding, _)) = &self.watch {
                proxy = proxy.with_diagnostics(*encoding);
            }
            for (uri, (version, text)) in &self.docs {
                proxy.did_open(uri.clone(), *version, text.clone());
            }
            self.proxy = Some(proxy);
        }
        self.proxy
            .as_mut()
            .ok_or_else(|| Failure::new(ErrorCode::InternalError, "no proxy"))
    }
}

impl Daemon for ProxyDaemon {
    fn open(&mut self, uri: DocumentUri, version: i32, text: String) {
        self.docs.insert(uri.clone(), (version, text.clone()));
        if let Some(proxy) = &mut self.proxy {
            proxy.did_open(uri, version, text);
        }
        self.attach();
    }

    fn change(&mut self, uri: DocumentUri, version: i32, text: String) {
        self.docs.insert(uri.clone(), (version, text.clone()));
        if let Some(proxy) = &mut self.proxy {
            proxy.did_change(uri, version, text);
        }
    }

    fn close(&mut self, uri: &DocumentUri) {
        self.docs.remove(uri);
        if let Some(proxy) = &mut self.proxy {
            proxy.did_close(uri);
        }
        // Whether or not the close reached a daemon (it may be down, or the link between
        // connections), the client's diagnostics of the document are cleared now (plan §3.2); the
        // daemon's own empty set is dropped by the proxy, which prunes the document at its close.
        if let Some((_, notifier)) = &self.watch {
            let _ = notifier.notify("textDocument/publishDiagnostics", &translate::cleared(uri));
        }
    }

    fn ask(&mut self, ask: Ask, budget: Duration) -> Result<Answer, Failure> {
        let proxy = self.proxy()?;
        let asked = match ask {
            Ask::Definition(p) => call::<Definition>(proxy, p, budget).map(Answer::Envelope),
            Ask::Hover(p) => call::<Hover>(proxy, p, budget).map(Answer::Hover),
            Ask::References(p) => call::<References>(proxy, p, budget).map(Answer::Envelope),
            Ask::Implementations(p) => {
                call::<Implementations>(proxy, p, budget).map(Answer::Envelope)
            }
            Ask::DocumentSymbols(p) => {
                call::<DocumentSymbols>(proxy, p, budget).map(Answer::DocumentSymbols)
            }
            Ask::Symbols(p) => call::<Symbols>(proxy, p, budget).map(Answer::Symbols),
        };
        asked.map_err(|(failure, lost)| {
            if lost {
                proxy.abandon();
            }
            failure
        })
    }

    fn watch(&mut self, encoding: PositionEncoding, notifier: Notifier) {
        self.watch = Some((encoding, notifier));
        self.attach();
    }

    fn publish(&mut self) {
        let Some((encoding, notifier)) = &self.watch else {
            return;
        };
        let Some(proxy) = &mut self.proxy else {
            return;
        };
        proxy.poll();
        for published in proxy.take_published() {
            if published.position_encoding != *encoding {
                continue;
            }
            let echo = Echo {
                named: Some(&published.uri),
                opened: None,
            };
            let params = translate::publish_diagnostics(&published, &echo);
            // A session that has ended takes nothing more: nobody reads it.
            let _ = notifier.notify("textDocument/publishDiagnostics", &params);
        }
        if proxy.phase() == super::proxy::ProxyPhase::Disconnected {
            self.attach();
        }
    }

    fn idle(&mut self) -> bool {
        let Some(bell) = &self.bell else {
            return false;
        };
        let fd = self.proxy.as_ref().and_then(Proxy::fd);
        // A wait that fails cannot be trusted to block: the link waits on its queue instead, and
        // publications are handed on after the next item.
        bell.wait(fd, IDLE_WAIT).is_ok()
    }
}

/// `M` asked through `proxy`: its result, or the failure and whether the connection is lost (the
/// proxy is then abandoned, to reconnect at the next call).
fn call<M: jfl_protocol::messages::Method>(
    proxy: &mut Proxy<ProcessLauncher>,
    params: M::Params,
    budget: Duration,
) -> Result<M::Result, (Failure, bool)> {
    match proxy.call::<M>(params, budget) {
        Ok(response) => match response.outcome {
            Outcome::Result(result) => Ok(result),
            Outcome::Error(e) => Err((Failure::new(e.code, e.message), false)),
        },
        Err(e) => Err((call_failure(&e), true)),
    }
}

/// How an LSP method carries the daemon's answer (plan §2.5): a definition's proved targets, the
/// references of the session's mode, every implementation, a hover, a document's declarations
/// nested or flat, a worktree's symbols.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Carrier {
    Definition,
    References(ReferencesMode, Option<NonZeroUsize>),
    Implementation,
    Hover(ReferencesMode, Option<NonZeroUsize>),
    DocumentSymbols { hierarchical: bool },
    Symbols,
}

/// The LSP result for the daemon's answer `found`, an envelope carried as `carrier`, locations
/// echoed through `echo`. A references list the session's `referencesLimit` cut is said with
/// `window/showMessage` through `notifier`, sent before the result (LSP-07); `None` when the
/// request was cancelled meanwhile.
fn answered(
    found: &Answer,
    carrier: Carrier,
    echo: &Echo<'_>,
    notifier: Option<&Notifier>,
) -> Reply {
    match (found, carrier) {
        (Answer::Envelope(envelope), Carrier::Definition) => {
            Reply::result(&translate::definition(envelope, echo))
        }
        (Answer::Envelope(envelope), Carrier::References(mode, limit)) => {
            let sent = translate::references(envelope, mode, limit, echo);
            if let (Some(cut), Some(notifier)) = (sent.cut, notifier) {
                // A session that has ended takes nothing; the result is still the answer.
                let _ = notifier.notify(
                    "window/showMessage",
                    &translate::references_cut_message(cut),
                );
            }
            Reply::result(&sent.locations)
        }
        (Answer::Envelope(envelope), Carrier::Implementation) => {
            Reply::result(&translate::implementation(envelope, echo))
        }
        (Answer::Hover(hover), Carrier::Hover(mode, limit)) => {
            Reply::result(&translate::hover(hover, mode, limit))
        }
        (Answer::DocumentSymbols(symbols), Carrier::DocumentSymbols { hierarchical: true }) => {
            Reply::result(&translate::document_symbols(symbols))
        }
        (
            Answer::DocumentSymbols(symbols),
            Carrier::DocumentSymbols {
                hierarchical: false,
            },
        ) => Reply::result(&translate::document_symbols_flat(symbols, echo)),
        (Answer::Symbols(symbols), Carrier::Symbols) => {
            Reply::result(&translate::workspace_symbols(symbols, echo))
        }
        // The link asks the daemon the method the carrier was made for, so each of these is a
        // broken invariant, never a client's mistake; listed, so a new variant needs its pairing.
        (
            Answer::Envelope(_),
            Carrier::Hover(..) | Carrier::DocumentSymbols { .. } | Carrier::Symbols,
        )
        | (
            Answer::Hover(_),
            Carrier::Definition
            | Carrier::References(..)
            | Carrier::Implementation
            | Carrier::DocumentSymbols { .. }
            | Carrier::Symbols,
        )
        | (
            Answer::DocumentSymbols(_),
            Carrier::Definition
            | Carrier::References(..)
            | Carrier::Implementation
            | Carrier::Hover(..)
            | Carrier::Symbols,
        )
        | (
            Answer::Symbols(_),
            Carrier::Definition
            | Carrier::References(..)
            | Carrier::Implementation
            | Carrier::Hover(..)
            | Carrier::DocumentSymbols { .. },
        ) => Reply::error(
            ErrorCode::InternalError,
            "the daemon's answer is not the asked method's",
        ),
    }
}

/// A content-modified reply for a document that parted from the client's text.
fn parted() -> Reply {
    Reply::error(
        ErrorCode::ContentModified,
        "the document's changes did not fit its text: open it again",
    )
}

/// The first wait after a failed attach before the next is tried.
pub const ATTACH_BACKOFF: Duration = Duration::from_millis(250);

/// The longest wait between attaches.
pub const ATTACH_BACKOFF_MAX: Duration = Duration::from_secs(30);

/// When the next attach may be tried: deadlines only, compared when an item comes.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Backoff {
    until: Option<Instant>,
    wait: Duration,
}

impl Backoff {
    /// Whether an attach at `now` must wait.
    #[must_use]
    pub fn blocks(&self, now: Instant) -> bool {
        self.until.is_some_and(|until| now < until)
    }

    /// An attach failed at `now`: the next waits twice as long as the last, within the bounds.
    pub fn failed(&mut self, now: Instant) {
        self.wait = if self.wait.is_zero() {
            ATTACH_BACKOFF
        } else {
            self.wait.saturating_mul(2).min(ATTACH_BACKOFF_MAX)
        };
        self.until = now.checked_add(self.wait);
    }

    /// An attach succeeded: the next failure starts from the first wait.
    pub fn succeeded(&mut self) {
        *self = Self::default();
    }
}

/// The longest single wait of an idle link: it wakes earlier for any item or frame; a wait that
/// ends with neither is only a look around.
const IDLE_WAIT: Duration = Duration::from_secs(3600);

/// What `jfl lsp` runs with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LspConfig {
    /// The daemon's state directory.
    pub state_dir: PathBuf,
    /// The idle period of a daemon this session starts; `None` for the daemon's default.
    pub idle: Option<Duration>,
}

impl LspConfig {
    /// The arguments after `lsp`: `[--state-dir DIR] [--idle-timeout SECONDS]`; without
    /// `--state-dir`, [`super::default_state_dir`].
    pub fn from_args(args: &[OsString]) -> Result<Self, String> {
        let daemon = super::DaemonConfig::from_args(args)?;
        if daemon.notify.is_some() {
            return Err("unknown argument --notify".to_owned());
        }
        let idle = args
            .iter()
            .any(|a| a == "--idle-timeout")
            .then_some(daemon.idle);
        Ok(Self {
            state_dir: daemon.state_dir,
            idle,
        })
    }
}

/// Runs `jfl lsp` over the process's standard input and output until the session ends; the
/// process's exit code ([`exit_code`]).
#[must_use]
pub fn run(config: &LspConfig) -> u8 {
    let program = match std::env::current_exe() {
        Ok(program) => program,
        Err(_) => PathBuf::from("jfl"),
    };
    let (items, queue) = sync_channel(LINK_QUEUE);
    let Ok((ringer, bell)) = jfl_adapter_ipc::bell::bell() else {
        return 1;
    };
    let owned = config.clone();
    // Not joined: when the session ends the link stops after its current call; the process
    // exits meanwhile. The proxy is made on the link's thread, which alone uses it.
    let started = thread::Builder::new()
        .name("jfl-lsp-link".to_owned())
        .spawn(move || {
            let name = format!("lsp{}", std::process::id());
            let mut daemon = ProxyDaemon::new(owned, &program, &name).with_bell(bell);
            link(&queue, &mut daemon);
        });
    if started.is_err() {
        return 1;
    }
    let phase = Arc::new(AtomicU8::new(Phase::Starting as u8));
    let session =
        Session::new(items, Arc::clone(&phase), env!("CARGO_PKG_VERSION")).with_ringer(ringer);
    let ended = serve(io::stdin(), io::stdout(), session, &Config::default());
    exit_code(Phase::of(phase.load(Ordering::Acquire)), &ended)
}

/// What a request whose proxy call failed is answered: `ServerCancelled` (the client may retry)
/// for every end at the request's deadline, a reply's or the spawn lock's another process still
/// held (IDX-12b), `InternalError` for anything else. Pinned by
/// `lsp::tests::should_answer_server_cancelled_when_the_call_ended_on_a_held_spawn_lock`.
fn call_failure(error: &ProxyError) -> Failure {
    let code = match error {
        ProxyError::TimedOut | ProxyError::Lock(LockError::Held { .. }) => SERVER_CANCELLED,
        _ => ErrorCode::InternalError,
    };
    Failure::new(code, format!("the daemon did not answer: {error}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_answer_server_cancelled_when_the_call_ended_on_a_held_spawn_lock() {
        // given: the ends of a call at its deadline, and a failure that is not one
        let held = ProxyError::Lock(LockError::Held {
            path: PathBuf::from("/state/spawn.lock"),
        });
        let timed_out = ProxyError::TimedOut;
        let closed = ProxyError::Closed;

        // when
        let codes = [&held, &timed_out, &closed].map(|e| call_failure(e).code);

        // then
        assert_eq!(
            codes,
            [SERVER_CANCELLED, SERVER_CANCELLED, ErrorCode::InternalError]
        );
    }

    /// A daemon that counts the definitions it is asked and answers each with an error.
    struct Counting(u32);

    impl Daemon for Counting {
        fn open(&mut self, _: DocumentUri, _: i32, _: String) {}
        fn change(&mut self, _: DocumentUri, _: i32, _: String) {}
        fn close(&mut self, _: &DocumentUri) {}
        fn ask(&mut self, _: Ask, _: Duration) -> Result<Answer, Failure> {
            self.0 = self.0.saturating_add(1);
            Err(Failure::new(ErrorCode::NoSymbol, "asked"))
        }
    }

    #[test]
    fn should_answer_server_cancelled_without_asking_when_the_deadline_passed_in_the_queue() {
        // given: one request whose deadline has passed, one with time left
        let (items, queue) = sync_channel(4);
        let params = PositionParams {
            uri: DocumentUri::parse("file:///w/A.java").unwrap(),
            line: 0,
            col: 0,
            position_encoding: PositionEncoding::Utf16,
            clamp: true,
        };
        let mut answers = Vec::new();
        for deadline in [Instant::now(), Instant::now() + CALL_BUDGET] {
            let (reply, answer) = sync_channel(1);
            items
                .send(Item::Ask {
                    ask: Ask::Definition(params.clone()),
                    deadline,
                    cancel: Arc::new(AtomicBool::new(false)),
                    reply,
                })
                .unwrap();
            answers.push(answer);
        }
        drop(items);
        let mut daemon = Counting(0);

        // when
        link(&queue, &mut daemon);

        // then
        let codes: Vec<ErrorCode> = answers
            .iter()
            .map(|a| a.recv().unwrap().unwrap_err().code)
            .collect();
        assert_eq!(codes, [SERVER_CANCELLED, ErrorCode::NoSymbol]);
        assert_eq!(daemon.0, 1);
    }

    fn ended(input: End) -> Ended {
        Ended {
            input,
            output: None,
        }
    }

    #[test]
    fn should_back_off_doubling_and_reset_when_attaching_fails_then_succeeds() {
        // given
        let t0 = Instant::now();
        let mut retry = Backoff::default();
        let free = !retry.blocks(t0);

        // when
        let mut waits = Vec::new();
        for _ in 0..10 {
            retry.failed(t0);
            waits.push(retry.wait);
        }
        let blocked = retry.blocks(t0);
        let after = t0.checked_add(ATTACH_BACKOFF_MAX).map(|t| retry.blocks(t));
        retry.succeeded();

        // then
        assert!(free);
        assert_eq!(
            waits[..3],
            [ATTACH_BACKOFF, ATTACH_BACKOFF * 2, ATTACH_BACKOFF * 4]
        );
        assert_eq!(waits.last(), Some(&ATTACH_BACKOFF_MAX));
        assert!(blocked);
        assert_eq!(after, Some(false));
        assert!(!retry.blocks(t0));
    }

    #[test]
    fn should_exit_zero_only_after_shutdown_when_the_session_ends() {
        // given
        let cases = [
            (Phase::ExitedClean, ended(End::Exit), 0),
            (Phase::ShutDown, ended(End::Eof), 0),
            (Phase::ExitedEarly, ended(End::Exit), 1),
            (Phase::Running, ended(End::Eof), 1),
            (Phase::Starting, ended(End::Eof), 1),
            (
                Phase::ShutDown,
                ended(End::Read(io::ErrorKind::BrokenPipe)),
                1,
            ),
            (
                Phase::ExitedClean,
                Ended {
                    input: End::Exit,
                    output: Some(io::ErrorKind::BrokenPipe),
                },
                1,
            ),
        ];

        // when
        let codes: Vec<u8> = cases.iter().map(|(p, e, _)| exit_code(*p, e)).collect();

        // then
        let expected: Vec<u8> = cases.iter().map(|(_, _, code)| *code).collect();
        assert_eq!(codes, expected);
    }
}
