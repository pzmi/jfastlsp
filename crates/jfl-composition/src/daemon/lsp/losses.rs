//! What a client of `jfl lsp` sees of each reason an answer may be short (LSP-19), and of what a complete one
//! does not cover (IDX-52): one row for each [`IncompleteReason`] and each [`NotCovered`], one column for each method served, and one row for each way a list can miss hits it
//! knows of ([`Missed`]). The first field test (2026-12-23) found reasons that the daemon knew and that no
//! client was told; no test asked about them, since each looked at one method and one reason.
//!
//! **A choice has to be made**: a new reason, a new [`NotCovered`], a new [`Missed`] or a new [`Navigation`] does not compile
//! here until it has its row or column (no match below has a wildcard), and a served method that
//! `initialize` offers without being a [`Navigation`] fails the test. A cell in which the client sees nothing says why
//! that is right ([`Seen::Unsaid`]).
//!
//! Each cell is run, not only read: the reason goes into the daemon's own answer, through its wire
//! form, a session of `jfl lsp` and its link, to the bytes the client reads.

use std::io::{Read as _, Write as _};
use std::sync::Mutex;

use jfl_adapter_lsp::memory::{PipeReader, PipeWriter, pipe};
use jfl_application::queries::{CountsReason, HoverDeclaration, Missed, ReferenceCounts, Unbound};
use jfl_application::{DocumentSymbol, DocumentSymbols, Hover as Found, Symbols, WorkspaceSymbol};
use jfl_domain::{
    AccessorUses, Completeness, DeclKind, Envelope, EnvelopeParts, Freshness, Generation,
    IncompleteReason, IndexState, Location, ModuleIndex, ModuleName, NotCovered, Position, Range,
    SymbolId, Target, TargetStatus, UnheardKind, View,
};
use jfl_protocol::frame::FrameDecoder;
use serde_json::{Value, json};

use super::super::views::{document_symbols_result, hover_result, refused, symbols_result};
use super::*;

/// What the client sees of a reason.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Seen {
    /// Its words, in hover's text.
    Hover,
    /// The answer, and its words in a `window/showMessage` before it.
    Message,
    /// The answer as if it were whole, and this is why that is right.
    Unsaid(&'static str),
}

const HOVER: Seen = Seen::Hover;
const MESSAGE: Seen = Seen::Message;
/// The definition's, and what is true of the whole view.
const STATUS: Seen = Seen::Unsaid("hover on the same name says it in its status line");
const COUNTS: Seen = Seen::Unsaid("hover on the declaration says it beside the counts");
const REFUSED: Seen = Seen::Unsaid(
    "a list that misses a hit for it is not sent (the table of `Missed`); otherwise hover says it",
);
const ASKED: Seen = Seen::Unsaid("the session asked for the proved hits alone");
const NEVER: Seen = Seen::Unsaid("no answer of this method has it");
const OUTLINE: Seen =
    Seen::Unsaid("it is about other files: the outline is of the asked file as it is on disk");
const PUSHED: Seen = Seen::Unsaid("the file's syntax errors are pushed as diagnostics");
const VIEW: Seen =
    Seen::Unsaid("hover on any name of that worktree says it, as the plugin's skill tells");
const SEARCHED: Seen = Seen::Unsaid(
    "a search that may lack the very name is not sent (the table of `Missed`); `NotSearchedYet` says the rest",
);
const ELSEWHERE: Seen = Seen::Unsaid(
    "every search of such a repository has it; an empty one is not sent when one of the files may write the name",
);
/// Not hover's to say: it counts references of the target, and a subtype may hang on a type below it.
const BELOW: Seen = Seen::Unsaid(
    "LSP has no place for it; the plugin's skill says that such subtypes are in no list, and an empty list is not sent when a file seems to have one (`Missed::OtherLanguages`)",
);

/// A reason's cells: [`column`] gives each method its own.
type Row = [Seen; 7];

/// The columns of `method`: hover has two, its status line at a use and its counts at a declaration.
fn columns(method: Navigation) -> &'static [usize] {
    match method {
        Navigation::Definition => &[0],
        Navigation::References => &[1],
        Navigation::Implementation => &[2],
        Navigation::Hover => &[3, COUNTED],
        Navigation::DocumentSymbol => &[5],
        Navigation::WorkspaceSymbol => &[6],
    }
}

/// Hover's column on a declaration.
const COUNTED: usize = 4;

/// Rows of a type's values, and a match on that type with an arm for each row and no other: a new variant does
/// not compile until it has a row.
macro_rules! rows {
    ($name:ident: $of:ty => $row:ty; $($pattern:pat => $sample:expr, $cells:expr;)*) => {
        fn $name() -> Vec<($of, $row)> {
            let _each_variant_has_a_row = |value: &$of| match value {
                $($pattern => (),)*
            };
            vec![$(($sample, $cells)),*]
        }
    };
}

use IncompleteReason as R;

#[rustfmt::skip]
rows! { reasons: IncompleteReason => Row;
    // definition, references, implementation, hover's status, hover's counts, documentSymbol, workspace/symbol
    R::NoVisibleModules => R::NoVisibleModules,
        [STATUS, COUNTS, STATUS, HOVER, HOVER, OUTLINE, VIEW];
    R::ModuleNotIndexed { .. } => R::ModuleNotIndexed { module: ModuleName::worktree() },
        [STATUS, REFUSED, REFUSED, HOVER, HOVER, OUTLINE, SEARCHED];
    R::ModulePartlyIndexed { .. } => R::ModulePartlyIndexed { module: ModuleName::worktree(), indexed: 1, files: 9 },
        [STATUS, REFUSED, REFUSED, HOVER, HOVER, OUTLINE, SEARCHED];
    R::ModuleAtOtherGeneration { .. } => R::ModuleAtOtherGeneration { module: ModuleName::worktree(), generation: Generation(7) },
        [STATUS, COUNTS, STATUS, HOVER, HOVER, OUTLINE, VIEW];
    R::ModuleStale { .. } => R::ModuleStale { module: ModuleName::worktree(), stale: 2 },
        [STATUS, REFUSED, REFUSED, HOVER, HOVER, OUTLINE, REFUSED];
    R::GeneratedSourcesMissing { .. } => R::GeneratedSourcesMissing { module: ModuleName::worktree(), roots: 1 },
        [STATUS, COUNTS, STATUS, HOVER, HOVER, OUTLINE, VIEW];
    R::GenerationMismatch { .. } => R::GenerationMismatch { computed: Generation(7), view: Generation(1) },
        [STATUS, COUNTS, STATUS, HOVER, HOVER, OUTLINE, VIEW];
    R::PendingChanges { .. } => R::PendingChanges { events: 3 },
        [STATUS, COUNTS, STATUS, HOVER, HOVER, OUTLINE, VIEW];
    R::IndexLoading => R::IndexLoading,
        [STATUS, COUNTS, STATUS, HOVER, HOVER, OUTLINE, VIEW];
    R::Deadline => R::Deadline,
        [STATUS, REFUSED, REFUSED, HOVER, HOVER, NEVER, REFUSED];
    R::NotWatched => R::NotWatched,
        [STATUS, COUNTS, STATUS, HOVER, HOVER, OUTLINE, VIEW];
    R::UnheardPathsOverLimit { .. } => R::UnheardPathsOverLimit { paths: 5, largest: UnheardKind::SeveralNames, of_largest: 4, limit: 3 },
        [STATUS, COUNTS, STATUS, HOVER, HOVER, OUTLINE, VIEW];
    R::WatcherLostEvents => R::WatcherLostEvents,
        [STATUS, COUNTS, STATUS, HOVER, HOVER, OUTLINE, VIEW];
    R::TargetUnresolved => R::TargetUnresolved,
        [STATUS, REFUSED, REFUSED, HOVER, HOVER, REFUSED, REFUSED];
    R::TargetUnconfirmed(_) => R::TargetUnconfirmed(jfl_domain::Premise::StandardLayout),
        [STATUS, STATUS, STATUS, HOVER, HOVER, NEVER, NEVER];
    R::TargetByModel(_) => R::TargetByModel(jfl_domain::Premise::StandardLayout),
        [STATUS, STATUS, STATUS, HOVER, HOVER, NEVER, NEVER];
    R::TargetNotIndexed => R::TargetNotIndexed,
        [STATUS, STATUS, REFUSED, HOVER, HOVER, NEVER, NEVER];
    R::ResultsCapped { .. } => R::ResultsCapped { limit: 100 },
        [STATUS, COUNTS, MESSAGE, HOVER, HOVER, NEVER, MESSAGE];
    R::ImplicitUses => R::ImplicitUses,
        [NEVER, COUNTS, NEVER, HOVER, HOVER, NEVER, NEVER];
    R::AccessorUses { .. } => R::AccessorUses { members: vec!["getTotal".to_owned()], missing: AccessorUses::All },
        [NEVER, COUNTS, NEVER, HOVER, HOVER, NEVER, NEVER];
    R::GeneratedSourcesUnknown { .. } => R::GeneratedSourcesUnknown { files: 2 },
        [NEVER, COUNTS, BELOW, HOVER, HOVER, NEVER, NEVER];
    R::TargetDeclaredTwice => R::TargetDeclaredTwice,
        [NEVER, COUNTS, COUNTS, HOVER, HOVER, NEVER, NEVER];
    R::PossibleLeftOut { .. } => R::PossibleLeftOut { count: 2 },
        [NEVER, ASKED, NEVER, HOVER, HOVER, NEVER, NEVER];
    R::SyntaxErrors { .. } => R::SyntaxErrors { files: 2 },
        [STATUS, COUNTS, STATUS, HOVER, HOVER, PUSHED, ELSEWHERE];
    R::OtherLanguageSources { .. } => R::OtherLanguageSources { files: 2 },
        [STATUS, COUNTS, BELOW, HOVER, HOVER, NEVER, ELSEWHERE];
    R::SymbolsUnaddressed { .. } => R::SymbolsUnaddressed { count: 2 },
        [NEVER, NEVER, NEVER, HOVER, HOVER, NEVER, MESSAGE];
    R::LocalClassesUnfollowed { .. } => R::LocalClassesUnfollowed { files: 2 },
        [NEVER, NEVER, MESSAGE, HOVER, HOVER, NEVER, NEVER];
    R::MembersUnplaced { .. } => R::MembersUnplaced { files: 2 },
        [NEVER, NEVER, MESSAGE, HOVER, HOVER, NEVER, NEVER];
    R::ClassesMayBeChanged { .. } => R::ClassesMayBeChanged { files: 2 },
        [NEVER, COUNTS, MESSAGE, HOVER, HOVER, NEVER, NEVER];
    R::NamedInUnindexable { .. } => R::NamedInUnindexable { files: 2 },
        [NEVER, MESSAGE, NEVER, HOVER, HOVER, NEVER, NEVER];
    R::NotSearchedYet { .. } => R::NotSearchedYet { files: 2 },
        [NEVER, NEVER, NEVER, HOVER, HOVER, NEVER, MESSAGE];
}

/// What a list's request ends in, for what the list missed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    /// The list.
    Sent,
    /// `ServerCancelled` once its time is nearly up: asking again helps.
    Again,
    /// `RequestFailed` at once: it does not.
    Never,
}

#[rustfmt::skip]
rows! { beside: NotCovered => Row;
    // as above, of an answer that is complete
    NotCovered::GeneratedCode { .. } => NotCovered::GeneratedCode { files: 6 },
        [NEVER, COUNTS, COUNTS, NEVER, HOVER, NEVER, NEVER];
}

/// What the answer says of itself.
#[derive(Clone)]
enum Told {
    /// It may be short.
    Short(IncompleteReason),
    /// It is complete, and this is outside it.
    Beside(NotCovered),
}

impl Told {
    fn completeness(&self) -> Completeness {
        match self {
            Self::Short(why) => Completeness::because(why.clone()),
            Self::Beside(_) => {
                let (module, at) = (ModuleName::worktree(), Generation(1));
                let whole = ModuleIndex::new(module.clone(), at, 9, 9, 0, 0).unwrap();
                let index = IndexState::new(at, vec![whole]).unwrap();
                jfl_domain::completeness(&[module], &index)
            }
        }
    }

    fn not_covered(&self) -> Vec<NotCovered> {
        match self {
            Self::Short(_) => Vec::new(),
            Self::Beside(what) => vec![*what],
        }
    }
}

#[rustfmt::skip]
rows! { misses: Missed => [End; 2];
    // with files of the worktree still unread, and with none
    Missed::Nothing => Missed::Nothing, [End::Sent, End::Sent];
    Missed::Deadline => Missed::Deadline, [End::Again, End::Never];
    Missed::Stale(_) => Missed::Stale(1), [End::Again, End::Again];
    Missed::Unbound(Unbound::Deadline) => Missed::Unbound(Unbound::Deadline), [End::Again, End::Never];
    Missed::Unbound(Unbound::Unread) => Missed::Unbound(Unbound::Unread), [End::Again, End::Again];
    Missed::Unbound(Unbound::NotIndexable) => Missed::Unbound(Unbound::NotIndexable), [End::Never, End::Never];
    Missed::Unbound(Unbound::NoResolver) => Missed::Unbound(Unbound::NoResolver), [End::Never, End::Never];
    Missed::NotDeclared => Missed::NotDeclared, [End::Never, End::Never];
    Missed::OtherLanguages(_) => Missed::OtherLanguages(2), [End::Never, End::Never];
    Missed::Unindexed => Missed::Unindexed, [End::Again, End::Again];
    Missed::Unsearched(_) => Missed::Unsearched(2), [End::Never, End::Never];
    Missed::Unaddressed(_) => Missed::Unaddressed(2), [End::Never, End::Never];
    Missed::QueryTooLong => Missed::QueryTooLong, [End::Never, End::Never];
}

const FILE: &str = "file:///w/A.java";

fn view() -> View {
    View {
        worktree: jfl_domain::FileUri::from_path("/w").unwrap(),
        head: None,
        generation: Generation(1),
    }
}

fn at() -> Range {
    Range::new(Position::new(0, 6), Position::new(0, 7)).unwrap()
}

fn hit() -> Location {
    Location {
        uri: jfl_domain::FileUri::from_path("/w/A.java").unwrap(),
        range: at(),
    }
}

/// An answer with one proved hit, and `told` alone.
fn envelope(told: &Told) -> Envelope {
    Envelope::new(EnvelopeParts {
        view: view(),
        target: Some(Target {
            symbol: SymbolId::parse("a.A").unwrap(),
            status: TargetStatus::Exact,
        }),
        exact: vec![hit()],
        possible: Vec::new(),
        completeness: told.completeness(),
        freshness: Freshness {
            synced_at: None,
            pending_events: 0,
        },
        position_encoding: PositionEncoding::Utf16,
    })
    .not_covering(told.not_covered())
}

/// A daemon each of whose answers says what it is told to, and hover's counts instead when the second is set.
struct Partial(Arc<Mutex<(Told, bool)>>);

impl Daemon for Partial {
    fn open(&mut self, _: DocumentUri, _: Said) {}
    fn change(&mut self, _: DocumentUri, _: Said) {}
    fn close(&mut self, _: &DocumentUri) {}
    fn ask(&mut self, ask: Ask, _: Duration) -> Result<Answer, Failure> {
        let (told, counted) = self.0.lock().unwrap().clone();
        let completeness = told.completeness();
        let position_encoding = PositionEncoding::Utf16;
        let answer = match ask {
            Ask::Definition(_) | Ask::References(_) | Ask::Implementations(_) => {
                Answer::Envelope(WireEnvelope::from_domain(&envelope(&told), None))
            }
            Ask::Hover(_) => Answer::Hover(hover_result(&Found {
                envelope: envelope(if counted {
                    &Told::Short(IncompleteReason::SyntaxErrors { files: 77 })
                } else {
                    &told
                }),
                range: Some(at()),
                declarations: vec![HoverDeclaration {
                    symbol: None,
                    kind: DeclKind::Class,
                    signature: "class A".to_owned(),
                    documentation: None,
                }],
                module: ModuleName::worktree(),
                references: counted.then(|| ReferenceCounts {
                    exact: 1,
                    possible: 0,
                    unread: 0,
                    unconfirmed: 0,
                    complete: matches!(told, Told::Beside(_)),
                    reasons: match &told {
                        Told::Short(why) => vec![CountsReason {
                            reason: why.clone(),
                            passing: false,
                        }],
                        Told::Beside(_) => Vec::new(),
                    },
                    not_covered: told.not_covered(),
                }),
            })),
            Ask::DocumentSymbols(p) => {
                let symbols = vec![DocumentSymbol {
                    name: "A".to_owned(),
                    kind: DeclKind::Class,
                    symbol: None,
                    detail: "class A".to_owned(),
                    range: at(),
                    selection: at(),
                    parent: None,
                }];
                let found = DocumentSymbols {
                    symbols,
                    completeness,
                    missed: Missed::Nothing,
                    position_encoding,
                };
                Answer::DocumentSymbols(document_symbols_result(&found, &view(), &p.uri))
            }
            Ask::Symbols(..) => Answer::Symbols(symbols_result(&Symbols {
                view: view(),
                symbols: vec![WorkspaceSymbol {
                    name: "A".to_owned(),
                    kind: DeclKind::Class,
                    symbol: Some(SymbolId::parse("a.A").unwrap()),
                    location: hit(),
                    container: None,
                }],
                completeness,
                missed: Missed::Nothing,
                position_encoding,
            })),
        };
        Ok(answer)
    }
}

/// The client's end of a session.
struct Client(PipeWriter, PipeReader, FrameDecoder, Vec<u8>);

impl Client {
    /// The answer to `method`, and the messages that came before it.
    fn ask(&mut self, method: &str) -> (Value, Vec<Value>) {
        let request = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": {
            "textDocument": {"uri": FILE}, "position": {"line": 0, "character": 6}, "query": "A",
            "capabilities": {}, "rootUri": "file:///w"}});
        let body = request.to_string();
        let frame = format!("Content-Length: {}\r\n\r\n{body}", body.len());
        self.0.write_all(frame.as_bytes()).unwrap();
        let mut before = Vec::new();
        loop {
            let message = self.next();
            if message["id"] == 1 {
                return (message, before);
            }
            before.push(message);
        }
    }

    fn next(&mut self) -> Value {
        loop {
            while !self.3.is_empty() {
                let progress = self.2.feed(&self.3).unwrap();
                self.3.drain(..progress.consumed);
                if let Some(body) = progress.frame {
                    return serde_json::from_slice(&body).unwrap();
                }
            }
            let mut chunk = [0_u8; 4096];
            let n = self.1.read(&mut chunk).unwrap();
            assert!(n > 0, "the session ended");
            self.3.extend_from_slice(&chunk[..n]);
        }
    }
}

#[test]
fn should_show_the_client_each_reason_or_say_why_not_when_an_answer_is_incomplete() {
    // given: a session whose daemon answers with one hit and one reason
    let said = Arc::new(Mutex::new((Told::Short(IncompleteReason::Deadline), false)));
    let mut daemon = Partial(Arc::clone(&said));
    let (to_server, server_in) = pipe();
    let (server_out, from_server) = pipe();
    let (items, queue) = sync_channel(LINK_QUEUE);
    let link = thread::spawn(move || link(&queue, &mut daemon));
    let session = Session::new(items, Arc::new(AtomicU8::new(0)), "0.0.0");
    let server = thread::spawn(move || serve(server_in, server_out, session, &Config::default()));
    let decoder = FrameDecoder::new(1 << 20);
    let mut client = Client(to_server, from_server, decoder, Vec::new());
    let (initialized, _) = client.ask("initialize");

    // when: every method is asked for every reason, and for what is not covered
    let mut wrong = Vec::new();
    let short = reasons().into_iter();
    let short = short.map(|(why, row)| (why.to_string(), Told::Short(why), row));
    let beside = beside().into_iter();
    let beside = beside.map(|(what, row)| (what.to_string(), Told::Beside(what), row));
    for (words, told, row) in short.chain(beside) {
        for (method, name) in Navigation::ALL {
            for &column in columns(method) {
                *said.lock().unwrap() = (told.clone(), column == COUNTED);
                let (answer, before) = client.ask(name);
                let answered = answer["result"].to_string();
                assert!(answered.len() > 4, "{name}: no answer: {answer}");
                let seen = if answered.contains(&words) {
                    "hover"
                } else if before.iter().any(|m| m.to_string().contains(&words)) {
                    "message"
                } else {
                    "nothing"
                };
                let want = match row[column] {
                    Seen::Hover => "hover",
                    Seen::Message => "message",
                    Seen::Unsaid(why) => {
                        assert!(!why.is_empty(), "{name}: nothing is seen of {words}");
                        "nothing"
                    }
                };
                if seen != want {
                    wrong.push(format!(
                        "{name}, {words}: {seen} is seen, the table says {want}"
                    ));
                }
            }
        }
    }
    drop(client);
    server.join().unwrap();
    link.join().unwrap();

    // then: as the table says, and no other method is offered
    assert_eq!(wrong, Vec::<String>::new());
    let offered = initialized["result"]["capabilities"].as_object().unwrap();
    let offered = offered.keys().filter(|key| key.ends_with("Provider"));
    assert_eq!(offered.count(), Navigation::ALL.len());
}

/// A daemon that refuses a list as the views do for what it `missed`, `unread` files left to read.
struct Refusing(Missed, usize);

impl Daemon for Refusing {
    fn open(&mut self, _: DocumentUri, _: Said) {}
    fn change(&mut self, _: DocumentUri, _: Said) {}
    fn close(&mut self, _: &DocumentUri) {}
    fn ask(&mut self, _: Ask, _: Duration) -> Result<Answer, Failure> {
        match refused(self.0, self.1) {
            Some((code, message)) => Err(Failure::new(code, message)),
            None => Ok(Answer::Envelope(WireEnvelope::from_domain(
                &envelope(&Told::Short(IncompleteReason::ImplicitUses)),
                None,
            ))),
        }
    }
}

/// What the session asks for whole: a list, a search and an outline.
fn refusable() -> [Ask; 3] {
    let uri = DocumentUri::parse(FILE).unwrap();
    let position_encoding = PositionEncoding::Utf16;
    [
        Ask::Implementations(PositionParams {
            uri: uri.clone(),
            line: 0,
            col: 6,
            position_encoding,
            clamp: true,
            whole: true,
        }),
        Ask::Symbols(
            SymbolsParams {
                worktree: uri.clone(),
                query: "A".to_owned(),
                kind: None,
                limit: None,
                position_encoding,
                whole: true,
            },
            None,
        ),
        Ask::DocumentSymbols(DocumentSymbolsParams {
            uri,
            position_encoding,
            whole: true,
        }),
    ]
}

#[test]
fn should_send_no_list_and_say_what_to_do_when_the_list_missed_hits() {
    // given: every way to miss hits
    for (missed, ends) in misses() {
        let states = [9, 0].into_iter().zip(ends);
        let asked = states.flat_map(|state| refusable().map(|ask| (state, ask)));
        for ((unread, want), ask) in asked {
            let (tell, answer) = sync_channel(1);
            let item = Item::Ask {
                ask,
                deadline: Instant::now().checked_add(CALL_BUDGET).unwrap(),
                cancel: Arc::new(AtomicBool::new(false)),
                reply: Box::new(move |answer| tell.send(answer).unwrap()),
            };
            let mut daemon = Refusing(missed, unread);
            let mut lists = Lists::default();

            // when: the list is asked for, and again when its time is nearly up
            apply(item, &mut daemon, &mut lists);
            next_list(&mut daemon, &mut lists);
            let first = answer.try_recv().ok();
            for asking in &mut lists.waiting {
                asking.deadline = Instant::now();
            }
            next_list(&mut daemon, &mut lists);
            let last = first.clone().or_else(|| answer.try_recv().ok());

            // then: the list, or the reason with what to do
            let failed = last.unwrap().err();
            let got = match failed.as_ref().map(|f| f.code) {
                None => End::Sent,
                Some(SERVER_CANCELLED) if first.is_none() => End::Again,
                Some(REQUEST_FAILED) if first.is_some() => End::Never,
                other => panic!("{missed:?}, {unread} unread: {other:?}"),
            };
            assert_eq!(got, want, "{missed:?}, {unread} files unread");
            let words = refused(missed, unread).map(|(_, words)| words);
            let said = failed.map(|f| f.message);
            assert!(
                said.zip(words)
                    .is_none_or(|(said, words)| said.starts_with(&words)),
                "{missed:?}"
            );
        }
    }
}
