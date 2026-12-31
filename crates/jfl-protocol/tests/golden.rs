//! Goldens (ver §4): every message of protocol v1, both directions, pinned byte for byte in
//! `tests/fixtures/v1/` (compact JSON, one message per file, as it goes in a frame). Each case
//! builds the message from typed values (the envelopes from domain envelopes), encodes it and
//! compares the bytes with the golden, then decodes the golden through the typed decoder and
//! compares the values. A golden changes only in a commit that says why, with its `Impact:` line.

use jfl_domain::{
    Completeness, DeclKind, Envelope, EnvelopeParts, FileUri, Freshness, Generation,
    IncompleteReason, IndexState, Location, ModuleIndex, ModuleName, NotCovered, ObjectId,
    Position, PositionEncoding, PossibleHit, Premise, Proximity, Range, Reason, SymbolId, Target,
    TargetStatus, UnheardKind, UnixMillis, View, Why, completeness,
};
use jfl_protocol::codec::{
    self, decode_notification, decode_request, decode_response, notification, request,
};
use jfl_protocol::envelope::{Operation, Query, WireLocation, WireRange, WireTarget, WireView};
use jfl_protocol::messages::{
    self, BuildModelStatus, CallDirection, CallsParams, Cancel, CancelParams, ClientInfo,
    ClientKind, ContentChange, DaemonStatus, DiagnosticSource, Diagnostics, DiagnosticsParams,
    DiagnosticsResult, DidChange, DidChangeParams, DidClose, DidCloseParams, DidOpen,
    DidOpenParams, DiskSeen, DocumentSymbols, DocumentSymbolsParams, DocumentSymbolsResult,
    Handshake, HandshakeParams, HandshakeResult, Hover, HoverResult, LibrariesStatus, ModelState,
    ModelsStatus, NOTIFICATION_METHODS, NamedLibraries, NamedPath, NamedPaths, PositionParams,
    PublishDiagnostics, PublishDiagnosticsParams, REQUEST_METHODS, ReferenceSummary, References,
    ReferencesParams, ServerInfo, Severity, Status, StatusParams, StatusResult, Stop, StopParams,
    StopResult, SymbolFilter, SymbolKind, Symbols, SymbolsParams, SymbolsResult, Sync, SyncParams,
    SyncResult, ViewStatus, WatchDiagnostics, WatchDiagnosticsParams, WireCountsReason,
    WireDiagnostic, WireDocumentSymbol, WireSymbol, WorktreeModels,
};
use jfl_protocol::{
    ClaimedCompleteness, DocumentUri, ErrorCode, ErrorObject, Method, Notify, Outcome,
    PROTOCOL_VERSION, RequestId, Response, SCHEMA_VERSION, Version, WireEnvelope,
};
use serde::Serialize;
use serde::de::DeserializeOwned;

/// The goldens, the domain values they are made from and the comparison.
#[cfg(test)]
mod support {
    use super::*;

    pub(super) const WT: &str = "file:///repo/.claude/worktrees/a";
    pub(super) const BILL: &str =
        "file:///repo/.claude/worktrees/a/src/main/java/com/acme/Billing.java";
    pub(super) const SHOP: &str =
        "file:///repo/.claude/worktrees/a/src/main/java/com/acme/Shop.java";
    pub(super) const CART: &str =
        "file:///repo/.claude/worktrees/a/src/main/java/com/acme/Cart.java";
    /// A test beside `CART` by the standard source layout.
    pub(super) const CART_TEST: &str =
        "file:///repo/.claude/worktrees/a/src/test/java/com/acme/CartTest.java";
    pub(super) const REFS_URI: &str =
        "file:///repo/.claude/worktrees/a/src/main/java/com/acme/a+b/Billing.java";
    pub(super) const HEAD: &str = "3f2c9a1b4d5e6f708192a3b4c5d6e7f8091a2b3c";
    pub(super) const SYMBOL: &str = "com.acme.Billing#charge(Money)";
    pub(super) const SYNCED_AT: u64 = 1_763_400_000_000;

    macro_rules! golden {
        ($name:literal) => {
            ($name, include_str!(concat!("fixtures/v1/", $name, ".json")))
        };
    }

    /// Every golden of `fixtures/v1/`, by name.
    pub(super) const GOLDENS: &[(&str, &str)] = &[
        golden!("jfl.handshake.request"),
        golden!("jfl.handshake.response"),
        golden!("jfl.definition.request"),
        golden!("jfl.definition.response"),
        golden!("jfl.definition.response.unwatched"),
        golden!("jfl.definition.response.layout"),
        golden!("jfl.definition.response.imported"),
        golden!("jfl.references.request"),
        golden!("jfl.references.response"),
        golden!("jfl.references.response.other-languages"),
        golden!("jfl.references.response.unheard"),
        golden!("jfl.references.response.layout"),
        golden!("jfl.references.response.not-covered"),
        golden!("jfl.hover.response.not-covered"),
        golden!("jfl.references.request.proximity"),
        golden!("jfl.references.response.proximity"),
        golden!("jfl.hover.request"),
        golden!("jfl.hover.response"),
        golden!("jfl.hover.response.status"),
        golden!("jfl.hover.response.to_confirm"),
        golden!("jfl.hover.response.counts"),
        golden!("jfl.symbols.request"),
        golden!("jfl.symbols.response"),
        golden!("jfl.documentSymbols.request"),
        golden!("jfl.documentSymbols.response"),
        golden!("jfl.implementations.request"),
        golden!("jfl.implementations.response"),
        golden!("jfl.calls.request"),
        golden!("jfl.calls.response"),
        golden!("jfl.diagnostics.request"),
        golden!("jfl.diagnostics.response"),
        golden!("jfl.status.request"),
        golden!("jfl.status.response"),
        golden!("jfl.sync.request"),
        golden!("jfl.sync.response"),
        golden!("jfl.stop.request"),
        golden!("jfl.stop.response"),
        golden!("jfl.didOpen.notification"),
        golden!("jfl.didChange.notification"),
        golden!("jfl.didClose.notification"),
        golden!("cancelRequest.notification"),
        golden!("jfl.watchDiagnostics.notification"),
        golden!("jfl.publishDiagnostics.notification"),
        golden!("jfl.publishDiagnostics.notification.disk"),
        golden!("error.version-mismatch"),
        golden!("error.method-not-found"),
        golden!("error.no-symbol"),
        golden!("error.request-cancelled"),
        golden!("error.parse"),
    ];

    pub(super) fn text(name: &str) -> &'static str {
        GOLDENS
            .iter()
            .find(|(n, _)| *n == name)
            .map(|(_, t)| *t)
            .unwrap_or_else(|| panic!("no golden {name}"))
    }

    pub(super) fn uri(text: &str) -> DocumentUri {
        DocumentUri::parse(text).unwrap()
    }

    pub(super) fn file(text: &str) -> FileUri {
        FileUri::parse(text).unwrap()
    }

    pub(super) fn range(a: u32, b: u32, c: u32, d: u32) -> Range {
        Range::new(Position::new(a, b), Position::new(c, d)).unwrap()
    }

    pub(super) fn location(text: &str, r: Range) -> Location {
        Location {
            uri: file(text),
            range: r,
        }
    }

    pub(super) fn view(generation: u64, head: Option<&str>) -> View {
        View {
            worktree: file(WT),
            head: head.map(|h| ObjectId::parse(h).unwrap()),
            generation: Generation(generation),
        }
    }

    pub(super) fn exact_target() -> Target {
        Target {
            symbol: SymbolId::parse(SYMBOL).unwrap(),
            status: TargetStatus::Exact,
        }
    }

    pub(super) fn fresh() -> Freshness {
        Freshness {
            synced_at: Some(UnixMillis(SYNCED_AT)),
            pending_events: 0,
        }
    }

    pub(super) fn complete_at(generation: u64) -> Completeness {
        let module =
            ModuleIndex::new(ModuleName::worktree(), Generation(generation), 10, 10, 0, 0).unwrap();
        let index = IndexState::new(Generation(generation), vec![module]).unwrap();
        completeness(&[ModuleName::worktree()], &index)
    }

    pub(super) fn position(text: &str, line: u32, col: u32) -> PositionParams {
        PositionParams {
            uri: uri(text),
            line,
            col,
            position_encoding: PositionEncoding::Utf16,
            clamp: false,
            whole: false,
        }
    }

    pub(super) fn wire_view() -> WireView {
        WireView::from(&view(118, Some(HEAD)))
    }

    pub(super) fn definition_envelope() -> WireEnvelope {
        let envelope = Envelope::new(EnvelopeParts {
            view: view(118, Some(HEAD)),
            target: Some(exact_target()),
            exact: vec![location(BILL, range(40, 16, 40, 22))],
            possible: vec![],
            completeness: complete_at(118),
            freshness: fresh(),
            position_encoding: PositionEncoding::Utf16,
        });
        let query = Query {
            op: Operation::Def,
            uri: uri(SHOP),
            line: 12,
            col: 18,
        };
        WireEnvelope::from_domain(&envelope, Some(query))
    }

    fn by_layout(location: Location) -> PossibleHit {
        PossibleHit {
            location,
            why: Premise::StandardLayout.why(),
            proximity: None,
        }
    }

    /// A definition that only the standard source layout names (PREC-21): likely, and the hit says what it waits for.
    pub(super) fn layout_definition_envelope() -> WireEnvelope {
        let hit = location(BILL, range(40, 16, 40, 22));
        let envelope = Envelope::new(EnvelopeParts {
            view: view(118, Some(HEAD)),
            target: None,
            exact: vec![],
            possible: vec![by_layout(hit)],
            completeness: complete_at(118)
                .and(IncompleteReason::TargetUnconfirmed(Premise::StandardLayout)),
            freshness: fresh(),
            position_encoding: PositionEncoding::Utf16,
        });
        let query = Query {
            op: Operation::Def,
            uri: uri(&SHOP.replace("/main/", "/test/")),
            line: 12,
            col: 18,
        };
        WireEnvelope::from_domain(&envelope, Some(query))
    }

    /// The two members that the name in a static import means (PREC-27).
    pub(super) fn imported_definition_envelope() -> WireEnvelope {
        let hit = |line| PossibleHit {
            location: location(BILL, range(line, 16, line, 22)),
            why: Why::with_detail(Reason::ImportedByName, "one of 2"),
            proximity: None,
        };
        let envelope = Envelope::new(EnvelopeParts {
            view: view(118, Some(HEAD)),
            target: None,
            exact: vec![],
            possible: vec![hit(40), hit(44)],
            completeness: complete_at(118).and(IncompleteReason::TargetUnresolved),
            freshness: fresh(),
            position_encoding: PositionEncoding::Utf16,
        });
        let query = Query {
            op: Operation::Def,
            uri: uri(SHOP),
            line: 4,
            col: 30,
        };
        WireEnvelope::from_domain(&envelope, Some(query))
    }

    /// A definition answered from a view that is not watched and lost events (IDX-09: a view on
    /// a filesystem a watch cannot trust, after an overflow): ADR 0037's two reasons, worded.
    pub(super) fn unwatched_definition_envelope() -> WireEnvelope {
        let envelope = Envelope::new(EnvelopeParts {
            view: view(118, Some(HEAD)),
            target: Some(exact_target()),
            exact: vec![location(BILL, range(40, 16, 40, 22))],
            possible: vec![],
            completeness: complete_at(118)
                .and(IncompleteReason::NotWatched)
                .and(IncompleteReason::WatcherLostEvents),
            freshness: fresh(),
            position_encoding: PositionEncoding::Utf16,
        });
        let query = Query {
            op: Operation::Def,
            uri: uri(SHOP),
            line: 12,
            col: 18,
        };
        WireEnvelope::from_domain(&envelope, Some(query))
    }

    /// References answered from a view where more can change with no event than an answer checks
    /// (LSP-10): the reason has the count, the largest class and the limit.
    pub(super) fn unheard_references_envelope() -> WireEnvelope {
        let envelope = Envelope::new(EnvelopeParts {
            view: view(118, Some(HEAD)),
            target: Some(exact_target()),
            exact: vec![location(BILL, range(40, 16, 40, 22))],
            possible: vec![],
            completeness: complete_at(118).and(IncompleteReason::UnheardPathsOverLimit {
                paths: 5210,
                largest: UnheardKind::SeveralNames,
                of_largest: 5200,
                limit: 4096,
            }),
            freshness: fresh(),
            position_encoding: PositionEncoding::Utf16,
        });
        let query = Query {
            op: Operation::Refs,
            uri: uri(SHOP),
            line: 12,
            col: 18,
        };
        WireEnvelope::from_domain(&envelope, Some(query))
    }

    /// References with none found, complete, from a view that uses annotation processors (IDX-52):
    /// what they generate is said not to be covered.
    pub(super) fn not_covered_references_envelope() -> WireEnvelope {
        let envelope = Envelope::new(EnvelopeParts {
            view: view(118, Some(HEAD)),
            target: Some(exact_target()),
            exact: vec![],
            possible: vec![],
            completeness: complete_at(118),
            freshness: fresh(),
            position_encoding: PositionEncoding::Utf16,
        })
        .not_covering([NotCovered::GeneratedCode { files: 12 }]);
        let query = Query {
            op: Operation::Refs,
            uri: uri(SHOP),
            line: 12,
            col: 18,
        };
        WireEnvelope::from_domain(&envelope, Some(query))
    }

    /// References answered from a view with Kotlin, Groovy or other JVM-language sources, which
    /// the syntax index does not read (IDX-16, plan §1.4): any of them may use the target.
    pub(super) fn other_languages_references_envelope() -> WireEnvelope {
        let envelope = Envelope::new(EnvelopeParts {
            view: view(118, Some(HEAD)),
            target: Some(exact_target()),
            exact: vec![location(BILL, range(40, 16, 40, 22))],
            possible: vec![],
            completeness: complete_at(118)
                .and(IncompleteReason::OtherLanguageSources { files: 396 }),
            freshness: fresh(),
            position_encoding: PositionEncoding::Utf16,
        });
        let query = Query {
            op: Operation::Refs,
            uri: uri(SHOP),
            line: 12,
            col: 18,
        };
        WireEnvelope::from_domain(&envelope, Some(query))
    }

    pub(super) fn references_envelope() -> WireEnvelope {
        let reasons = Completeness::because(IncompleteReason::GeneratedSourcesMissing {
            module: ModuleName::new(":api").unwrap(),
            roots: 1,
        })
        .and(IncompleteReason::ModuleNotIndexed {
            module: ModuleName::new(":payments").unwrap(),
        });
        let envelope = Envelope::new(EnvelopeParts {
            view: view(118, Some(HEAD)),
            target: Some(exact_target()),
            exact: vec![
                location(REFS_URI, range(40, 16, 40, 22)),
                location(SHOP, range(12, 16, 12, 22)),
                location(CART, range(7, 9, 7, 15)),
            ],
            possible: vec![
                PossibleHit {
                    location: location(SHOP, range(30, 20, 30, 26)),
                    why: Why::new(Reason::MethodReference),
                    proximity: None,
                },
                PossibleHit {
                    location: location(CART, range(21, 4, 21, 10)),
                    why: Why::with_detail(Reason::ReceiverTypeUnknown, "var in lambda"),
                    proximity: None,
                },
                PossibleHit {
                    location: location(SHOP, range(12, 16, 12, 22)),
                    why: Why::new(Reason::NameAndArity),
                    proximity: None,
                },
            ],
            completeness: reasons,
            freshness: fresh(),
            position_encoding: PositionEncoding::Utf16,
        });
        let query = Query {
            op: Operation::Refs,
            uri: uri(REFS_URI),
            line: 40,
            col: 18,
        };
        WireEnvelope::from_domain(&envelope, Some(query))
    }

    /// References asked at a test's use of a main type, which only the layout names (PREC-21): why nothing in the list is proved.
    pub(super) fn layout_references_envelope() -> WireEnvelope {
        let hit = location(CART_TEST, range(7, 9, 7, 15));
        let envelope = Envelope::new(EnvelopeParts {
            view: view(118, Some(HEAD)),
            target: None,
            exact: vec![],
            possible: vec![by_layout(hit)],
            completeness: complete_at(118)
                .and(IncompleteReason::TargetUnconfirmed(Premise::StandardLayout)),
            freshness: fresh(),
            position_encoding: PositionEncoding::Utf16,
        });
        let query = Query {
            op: Operation::Refs,
            uri: uri(CART_TEST),
            line: 7,
            col: 10,
        };
        WireEnvelope::from_domain(&envelope, Some(query))
    }

    /// References asked with `proximity` (LSP-07): each `possible` hit says how near its file is to
    /// the asked one, in the envelope's own order (by URI and range).
    pub(super) fn proximity_references_envelope() -> WireEnvelope {
        let envelope = Envelope::new(EnvelopeParts {
            view: view(118, Some(HEAD)),
            target: Some(exact_target()),
            exact: vec![location(CART, range(7, 9, 7, 15))],
            possible: vec![
                PossibleHit {
                    location: location(REFS_URI, range(3, 8, 3, 14)),
                    why: Why::new(Reason::NameAndArity),
                    proximity: Some(Proximity::SameFile),
                },
                PossibleHit {
                    location: location(SHOP, range(30, 20, 30, 26)),
                    why: Why::new(Reason::MethodReference),
                    proximity: Some(Proximity::ImportsDeclaringType),
                },
                PossibleHit {
                    location: location(CART, range(21, 4, 21, 10)),
                    why: Why::with_detail(Reason::ReceiverTypeUnknown, "var in lambda"),
                    proximity: Some(Proximity::SamePackage),
                },
            ],
            completeness: Completeness::because(IncompleteReason::ModuleNotIndexed {
                module: ModuleName::new(":payments").unwrap(),
            }),
            freshness: fresh(),
            position_encoding: PositionEncoding::Utf16,
        });
        let query = Query {
            op: Operation::Refs,
            uri: uri(REFS_URI),
            line: 40,
            col: 18,
        };
        WireEnvelope::from_domain(&envelope, Some(query))
    }

    pub(super) fn implementations_envelope() -> WireEnvelope {
        let envelope = Envelope::new(EnvelopeParts {
            view: view(118, Some(HEAD)),
            target: None,
            exact: vec![],
            possible: vec![PossibleHit {
                location: location(CART, range(2, 13, 2, 17)),
                why: Why::new(Reason::NameAndArity),
                proximity: None,
            }],
            completeness: Completeness::because(IncompleteReason::IndexLoading),
            freshness: Freshness {
                synced_at: None,
                pending_events: 0,
            },
            position_encoding: PositionEncoding::Utf16,
        });
        let query = Query {
            op: Operation::Impls,
            uri: uri(BILL),
            line: 3,
            col: 17,
        };
        WireEnvelope::from_domain(&envelope, Some(query))
    }

    pub(super) fn calls_envelope() -> WireEnvelope {
        let envelope = Envelope::new(EnvelopeParts {
            view: view(1, None),
            target: Some(exact_target()),
            exact: vec![location(SHOP, range(12, 16, 12, 22))],
            possible: vec![],
            completeness: complete_at(1).deadline(),
            freshness: fresh(),
            position_encoding: PositionEncoding::Utf16,
        });
        let query = Query {
            op: Operation::Calls,
            uri: uri(BILL),
            line: 40,
            col: 18,
        };
        WireEnvelope::from_domain(&envelope, Some(query))
    }

    pub(super) fn ok<R>(id: impl Into<RequestId>, result: R) -> Response<R> {
        Response {
            id: Some(id.into()),
            outcome: Outcome::Result(result),
        }
    }

    pub(super) fn error(
        id: Option<RequestId>,
        code: ErrorCode,
        message: &str,
    ) -> Response<serde_json::Value> {
        Response {
            id,
            outcome: Outcome::Error(ErrorObject {
                code,
                message: message.into(),
                data: None,
            }),
        }
    }

    /// One message's encoding and decoding against its golden.
    pub(super) struct GoldenCase {
        name: &'static str,
        encoded: String,
        decoded_matches: Result<bool, String>,
    }

    pub(super) fn encode_line<T: Serialize>(value: &T) -> String {
        let mut line = String::from_utf8(codec::encode(value).unwrap()).unwrap();
        line.push('\n');
        line
    }

    pub(super) fn compared<T: PartialEq, E: ToString>(
        decoded: Result<T, E>,
        expected: &T,
    ) -> Result<bool, String> {
        decoded.map(|d| &d == expected).map_err(|e| e.to_string())
    }

    pub(super) fn request_case<M: Method>(
        name: &'static str,
        id: impl Into<RequestId>,
        params: M::Params,
    ) -> GoldenCase
    where
        M::Params: PartialEq,
    {
        let expected = request::<M>(id.into(), params);
        GoldenCase {
            name,
            encoded: encode_line(&expected),
            decoded_matches: compared(decode_request::<M>(text(name).as_bytes()), &expected),
        }
    }

    pub(super) fn response_case<M: Method>(
        name: &'static str,
        expected: Response<M::Result>,
    ) -> GoldenCase
    where
        M::Result: PartialEq,
    {
        GoldenCase {
            name,
            encoded: encode_line(&expected),
            decoded_matches: compared(decode_response::<M>(text(name).as_bytes()), &expected),
        }
    }

    pub(super) fn notification_case<N: Notify>(name: &'static str, params: N::Params) -> GoldenCase
    where
        N::Params: PartialEq,
    {
        let expected = notification::<N>(params);
        GoldenCase {
            name,
            encoded: encode_line(&expected),
            decoded_matches: compared(decode_notification::<N>(text(name).as_bytes()), &expected),
        }
    }

    pub(super) fn plain_case<T: Serialize + DeserializeOwned + PartialEq>(
        name: &'static str,
        expected: &T,
    ) -> GoldenCase {
        GoldenCase {
            name,
            encoded: encode_line(expected),
            decoded_matches: compared(codec::decode::<T>(text(name).as_bytes()), expected),
        }
    }

    pub(super) fn assert_goldens(cases: &[GoldenCase]) {
        for case in cases {
            assert_eq!(
                case.encoded,
                text(case.name),
                "{}: encoding differs from the golden",
                case.name
            );
            assert_eq!(
                case.decoded_matches,
                Ok(true),
                "{}: decoding differs",
                case.name
            );
        }
    }
}

use support::*;

#[test]
fn should_match_the_golden_when_the_handshake_is_encoded() {
    // given
    let params = HandshakeParams {
        protocol: PROTOCOL_VERSION,
        client: ClientInfo {
            kind: ClientKind::Lsp,
            version: "0.1.0".into(),
        },
    };
    let result = HandshakeResult {
        protocol: PROTOCOL_VERSION,
        server: ServerInfo {
            version: "0.1.0".into(),
            pid: 4242,
        },
    };
    let mismatch = Response::<serde_json::Value> {
        id: Some(RequestId::Number(0)),
        outcome: Outcome::Error(messages::version_mismatch(
            PROTOCOL_VERSION,
            Version { major: 2, minor: 0 },
        )),
    };

    // when
    let cases = [
        request_case::<Handshake>("jfl.handshake.request", 0, params),
        response_case::<Handshake>("jfl.handshake.response", ok(0, result)),
        plain_case("error.version-mismatch", &mismatch),
    ];

    // then
    assert_goldens(&cases);
}

#[test]
fn should_match_the_golden_when_every_envelope_query_is_encoded() {
    // given
    let references = ReferencesParams {
        at: position(REFS_URI, 40, 18),
        exact_only: false,
        include_declaration: false,
        proximity: false,
    };
    let calls = CallsParams {
        at: position(BILL, 40, 18),
        direction: CallDirection::Incoming,
    };

    // when
    let cases = [
        request_case::<messages::Definition>("jfl.definition.request", 1, position(SHOP, 12, 18)),
        response_case::<messages::Definition>(
            "jfl.definition.response",
            ok(1, definition_envelope()),
        ),
        response_case::<messages::Definition>(
            "jfl.definition.response.unwatched",
            ok(10, unwatched_definition_envelope()),
        ),
        response_case::<messages::Definition>(
            "jfl.definition.response.layout",
            ok(1, layout_definition_envelope()),
        ),
        response_case::<messages::Definition>(
            "jfl.definition.response.imported",
            ok(1, imported_definition_envelope()),
        ),
        request_case::<References>("jfl.references.request", 2, references),
        response_case::<References>("jfl.references.response", ok(2, references_envelope())),
        response_case::<References>(
            "jfl.references.response.other-languages",
            ok(11, other_languages_references_envelope()),
        ),
        response_case::<References>(
            "jfl.references.response.unheard",
            ok(40, unheard_references_envelope()),
        ),
        response_case::<References>(
            "jfl.references.response.layout",
            ok(2, layout_references_envelope()),
        ),
        response_case::<References>(
            "jfl.references.response.not-covered",
            ok(41, not_covered_references_envelope()),
        ),
        request_case::<References>(
            "jfl.references.request.proximity",
            12,
            ReferencesParams {
                at: position(REFS_URI, 40, 18),
                exact_only: false,
                include_declaration: false,
                proximity: true,
            },
        ),
        response_case::<References>(
            "jfl.references.response.proximity",
            ok(12, proximity_references_envelope()),
        ),
        request_case::<messages::Implementations>(
            "jfl.implementations.request",
            5,
            position(BILL, 3, 17),
        ),
        response_case::<messages::Implementations>(
            "jfl.implementations.response",
            ok(5, implementations_envelope()),
        ),
        request_case::<messages::Calls>("jfl.calls.request", 6, calls),
        response_case::<messages::Calls>("jfl.calls.response", ok(6, calls_envelope())),
    ];

    // then
    assert_goldens(&cases);
}

#[test]
fn should_match_the_golden_when_hover_and_symbols_are_encoded() {
    // given
    let hover = HoverResult {
        schema_version: SCHEMA_VERSION,
        position_encoding: PositionEncoding::Utf16,
        view: wire_view(),
        range: Some(WireRange(range(40, 16, 40, 22))),
        target: Some(WireTarget::from(&Target {
            symbol: SymbolId::parse(SYMBOL).unwrap(),
            status: TargetStatus::Ambiguous { overloads: 3 },
        })),
        signature: Some("public Receipt charge(Money amount)".into()),
        documentation: Some("Charges the account.".into()),
        module: Some(":payments".into()),
        references: Some(ReferenceSummary {
            exact: 12,
            possible: 3,
            unread: None,
            unconfirmed: None,
            complete: false,
            reasons: vec![],
            not_covered: vec![],
        }),
        unresolved: None,
        status: None,
        to_confirm: None,
    };
    let hover_to_confirm = HoverResult {
        target: None,
        references: None,
        unresolved: Some("target known only by the standard source layout".into()),
        status: Some(format!("likely, not proved: {}", Premise::StandardLayout.why())),
        to_confirm: Some(
            "The build can confirm it: run `./gradlew -I /s/jfl-model.gradle --no-configuration-cache jflModel` in `/repo`".into(),
        ),
        ..hover.clone()
    };
    let hover_with_status = HoverResult {
        target: Some(WireTarget::from(&exact_target())),
        status: Some("exact (incomplete: module :payments not indexed)".into()),
        ..hover.clone()
    };
    let reason = |reason: IncompleteReason, passing| WireCountsReason {
        why: reason.to_string(),
        passing,
    };
    let hover_with_counts = HoverResult {
        target: Some(WireTarget::from(&exact_target())),
        references: Some(ReferenceSummary {
            exact: 12,
            possible: 3,
            unread: Some(2),
            unconfirmed: Some(1),
            complete: false,
            reasons: vec![
                reason(IncompleteReason::PendingChanges { events: 2 }, true),
                reason(IncompleteReason::OtherLanguageSources { files: 154 }, false),
            ],
            not_covered: vec![],
        }),
        status: Some("exact".into()),
        ..hover.clone()
    };
    let hover_not_covering = HoverResult {
        target: Some(WireTarget::from(&exact_target())),
        references: Some(ReferenceSummary {
            exact: 0,
            possible: 0,
            unread: None,
            unconfirmed: None,
            complete: true,
            reasons: vec![],
            not_covered: vec![NotCovered::GeneratedCode { files: 1 }.to_string()],
        }),
        status: Some("exact".into()),
        ..hover.clone()
    };
    let symbols_params = SymbolsParams {
        worktree: uri(WT),
        query: "Bill".into(),
        kind: Some(SymbolFilter::Type),
        limit: Some(50),
        position_encoding: PositionEncoding::Utf8,
        whole: false,
    };
    let symbols = SymbolsResult {
        schema_version: SCHEMA_VERSION,
        position_encoding: PositionEncoding::Utf8,
        view: wire_view(),
        symbols: vec![
            WireSymbol {
                symbol: "com.acme.Billing".into(),
                kind: SymbolKind::from(DeclKind::Class),
                location: WireLocation::from(&location(BILL, range(5, 13, 5, 20))),
            },
            WireSymbol {
                symbol: SYMBOL.into(),
                kind: SymbolKind::from(DeclKind::Method),
                location: WireLocation::from(&location(BILL, range(40, 16, 40, 22))),
            },
        ],
        completeness: ClaimedCompleteness::from(&complete_at(118)),
    };

    let document_symbols = DocumentSymbolsResult {
        schema_version: SCHEMA_VERSION,
        position_encoding: PositionEncoding::Utf16,
        view: wire_view(),
        uri: uri(BILL),
        symbols: vec![
            WireDocumentSymbol {
                name: "Billing".into(),
                kind: SymbolKind::from(DeclKind::Class),
                symbol: Some("com.acme.Billing".into()),
                detail: "public class Billing".into(),
                range: WireRange(range(5, 0, 60, 1)),
                selection_range: WireRange(range(5, 13, 5, 20)),
                parent: None,
            },
            WireDocumentSymbol {
                name: "charge".into(),
                kind: SymbolKind::from(DeclKind::Method),
                symbol: Some(SYMBOL.into()),
                detail: "public Receipt charge(Money amount)".into(),
                range: WireRange(range(40, 4, 44, 5)),
                selection_range: WireRange(range(40, 16, 40, 22)),
                parent: Some(0),
            },
        ],
        completeness: ClaimedCompleteness::from(&complete_at(118)),
    };

    // when
    let cases = [
        request_case::<Hover>("jfl.hover.request", "h-1", position(BILL, 40, 18)),
        response_case::<Hover>("jfl.hover.response", ok("h-1", hover)),
        response_case::<Hover>("jfl.hover.response.status", ok("h-2", hover_with_status)),
        response_case::<Hover>("jfl.hover.response.to_confirm", ok("h-5", hover_to_confirm)),
        response_case::<Hover>("jfl.hover.response.counts", ok("h-3", hover_with_counts)),
        response_case::<Hover>(
            "jfl.hover.response.not-covered",
            ok("h-4", hover_not_covering),
        ),
        request_case::<Symbols>("jfl.symbols.request", 4, symbols_params),
        response_case::<Symbols>("jfl.symbols.response", ok(4, symbols)),
        request_case::<DocumentSymbols>(
            "jfl.documentSymbols.request",
            7,
            DocumentSymbolsParams {
                uri: uri(BILL),
                position_encoding: PositionEncoding::Utf16,
                whole: false,
            },
        ),
        response_case::<DocumentSymbols>("jfl.documentSymbols.response", ok(7, document_symbols)),
    ];

    // then
    assert_goldens(&cases);
}

#[test]
fn should_match_the_golden_when_diagnostics_status_sync_and_stop_are_encoded() {
    // given
    let diagnostics = DiagnosticsResult {
        schema_version: SCHEMA_VERSION,
        position_encoding: PositionEncoding::Utf16,
        uri: uri(BILL),
        version: Some(7),
        diagnostics: vec![WireDiagnostic {
            range: WireRange(range(12, 4, 12, 5)),
            severity: Severity::Error,
            source: DiagnosticSource::Syntax,
            code: None,
            message: "';' expected".into(),
        }],
        completeness: ClaimedCompleteness::from(&Completeness::because(
            IncompleteReason::IndexLoading,
        )),
    };
    let partly = Completeness::because(IncompleteReason::PendingChanges { events: 2 })
        .and(IncompleteReason::ModuleStale {
            module: ModuleName::worktree(),
            stale: 3,
        })
        .and(IncompleteReason::ModulePartlyIndexed {
            module: ModuleName::worktree(),
            indexed: 9000,
            files: 9294,
        });
    let status = StatusResult {
        schema_version: SCHEMA_VERSION,
        daemon: DaemonStatus {
            version: "0.1.0".into(),
            pid: 4242,
            protocol: PROTOCOL_VERSION,
        },
        views: vec![ViewStatus {
            view: wire_view(),
            files: 9294,
            indexed: 9000,
            stale: 3,
            pending_events: 2,
            completeness: ClaimedCompleteness::from(&partly),
            syntax_errors: Some(NamedPaths {
                first: vec![
                    NamedPath {
                        path: "src/main/java/com/acme/Cart.java".into(),
                        because: "it has no diagnostic: what starts on line 12 may not stand there, as after a misplaced brace".into(),
                    },
                    NamedPath {
                        path: "src/main/java/com/acme/Shop.java".into(),
                        because: "it has a diagnostic".into(),
                    },
                ],
                more: 3,
            }),
        }],
        libraries: Some(LibrariesStatus {
            jars: 1237,
            unread_jars: 1,
            types: 598,
            whole_types: 401,
            unread_types: 2,
            passed_over: 3,
            cut: false,
            failed_runs: 0,
            unread_aars: 4,
            named: Some(NamedLibraries {
                imports: Some("an import may be likely".into()),
                unread: NamedPaths {
                    first: vec![NamedPath {
                        path: "/m2/a/a-1.0.jar".into(),
                        because: "it is empty".into(),
                    }],
                    more: 0,
                },
                copies: NamedPaths {
                    first: vec![NamedPath {
                        path: "/m2/own/own-1.0.jar".into(),
                        because: "it has p.T, as this repository does".into(),
                    }],
                    more: 7,
                },
                not_followed: NamedPaths {
                    first: vec![NamedPath {
                        path: "/m2/l".into(),
                        because: "it is a link, which is not followed".into(),
                    }],
                    more: 0,
                },
            }),
        }),
        models: Some(ModelsStatus {
            command: Some(
                "./gradlew -I /state/jfl-model.gradle --no-configuration-cache jflModel".into(),
            ),
            worktrees: vec![
                WorktreeModels {
                    worktree: uri(WT),
                    looked_at_ms: 1_798_538_096_000,
                    builds: vec![
                        BuildModelStatus {
                            root: uri(WT),
                            state: ModelState::NotCurrent,
                            made_in: Some(uri("file:///repo")),
                            made_at_ms: Some(1_798_530_000_000),
                            gradle: Some("9.9.1".into()),
                            compile_tasks: 949,
                            without_a_claim: 3,
                            changed_jars: 1,
                            because: vec!["build.gradle changed".into()],
                            more_reasons: 2,
                        },
                        BuildModelStatus {
                            root: uri("file:///repo/.claude/worktrees/a/tools"),
                            state: ModelState::Missing,
                            made_in: None,
                            made_at_ms: None,
                            gradle: None,
                            compile_tasks: 0,
                            without_a_claim: 0,
                            changed_jars: 0,
                            because: vec![],
                            more_reasons: 0,
                        },
                    ],
                    builds_left_out: 1,
                    unread: None,
                },
                WorktreeModels {
                    worktree: uri("file:///repo"),
                    looked_at_ms: 0,
                    builds: vec![],
                    builds_left_out: 0,
                    unread: Some("not looked at yet".into()),
                },
            ],
            failed_runs: 0,
        }),
    };
    let sync = SyncResult {
        schema_version: SCHEMA_VERSION,
        views: vec![wire_view()],
    };

    // when
    let cases = [
        request_case::<Diagnostics>(
            "jfl.diagnostics.request",
            7,
            DiagnosticsParams {
                uri: uri(BILL),
                position_encoding: PositionEncoding::Utf16,
                deadline_ms: Some(3000),
            },
        ),
        response_case::<Diagnostics>("jfl.diagnostics.response", ok(7, diagnostics)),
        request_case::<Status>("jfl.status.request", 8, StatusParams { worktree: None }),
        response_case::<Status>("jfl.status.response", ok(8, status)),
        request_case::<Sync>("jfl.sync.request", 9, SyncParams { uri: Some(uri(WT)) }),
        response_case::<Sync>("jfl.sync.response", ok(9, sync)),
        request_case::<Stop>("jfl.stop.request", 10, StopParams {}),
        response_case::<Stop>("jfl.stop.response", ok(10, StopResult {})),
    ];

    // then
    assert_goldens(&cases);
}

#[test]
fn should_match_the_golden_when_document_sync_and_cancellation_are_encoded() {
    // given
    let change = DidChangeParams {
        uri: uri(BILL),
        version: 2,
        position_encoding: PositionEncoding::Utf16,
        changes: vec![
            ContentChange {
                range: Some(WireRange(range(2, 6, 2, 13))),
                text: "Invoice".into(),
            },
            ContentChange {
                range: None,
                text: "package com.acme;\n".into(),
            },
        ],
        disk: Some(DiskSeen::default()),
    };

    // when
    let cases = [
        notification_case::<DidOpen>(
            "jfl.didOpen.notification",
            DidOpenParams {
                uri: uri(BILL),
                version: 1,
                text: "package com.acme;\n\nclass Billing {}\n".into(),
                disk: Some(DiskSeen {
                    mtime_ns: Some(1_766_500_000_123_456_789),
                }),
            },
        ),
        notification_case::<DidChange>("jfl.didChange.notification", change),
        notification_case::<DidClose>(
            "jfl.didClose.notification",
            DidCloseParams { uri: uri(BILL) },
        ),
        notification_case::<Cancel>(
            "cancelRequest.notification",
            CancelParams {
                id: RequestId::Number(5),
            },
        ),
    ];

    // then
    assert_goldens(&cases);
}

#[test]
fn should_match_the_golden_when_pushed_diagnostics_are_encoded() {
    // given
    let diagnostic = |r: Range, code: &str, message: &str| WireDiagnostic {
        range: WireRange(r),
        severity: Severity::Error,
        source: DiagnosticSource::Syntax,
        code: Some(code.into()),
        message: message.into(),
    };

    // when
    let cases = [
        notification_case::<WatchDiagnostics>(
            "jfl.watchDiagnostics.notification",
            WatchDiagnosticsParams {
                position_encoding: PositionEncoding::Utf16,
            },
        ),
        notification_case::<PublishDiagnostics>(
            "jfl.publishDiagnostics.notification",
            PublishDiagnosticsParams {
                uri: uri(BILL),
                version: Some(3),
                seq: 5,
                position_encoding: PositionEncoding::Utf16,
                diagnostics: vec![
                    diagnostic(range(4, 28, 4, 28), "missing", "';' expected"),
                    diagnostic(range(8, 16, 8, 17), "unexpected", "unexpected text"),
                ],
            },
        ),
        notification_case::<PublishDiagnostics>(
            "jfl.publishDiagnostics.notification.disk",
            PublishDiagnosticsParams {
                uri: uri(BILL),
                version: None,
                seq: 9,
                position_encoding: PositionEncoding::Utf8,
                diagnostics: Vec::new(),
            },
        ),
    ];

    // then
    assert_goldens(&cases);
}

#[test]
fn should_match_the_golden_when_errors_are_encoded() {
    // given
    let responses = [
        (
            "error.method-not-found",
            error(
                Some(RequestId::Number(11)),
                ErrorCode::MethodNotFound,
                "method not found: jfl/typeDefinition",
            ),
        ),
        (
            "error.no-symbol",
            error(
                Some(RequestId::Number(1)),
                ErrorCode::NoSymbol,
                "no symbol at the position",
            ),
        ),
        (
            "error.request-cancelled",
            error(
                Some(RequestId::Number(5)),
                ErrorCode::RequestCancelled,
                "request cancelled",
            ),
        ),
        (
            "error.parse",
            error(None, ErrorCode::ParseError, "parse error"),
        ),
    ];

    // when
    let cases: Vec<GoldenCase> = responses
        .iter()
        .map(|(name, expected)| plain_case(name, expected))
        .collect();

    // then
    assert_goldens(&cases);
}

#[test]
fn should_have_goldens_when_a_method_is_in_the_catalogue() {
    // given
    let names: Vec<&str> = GOLDENS.iter().map(|(name, _)| *name).collect();

    // when
    let missing: Vec<String> = REQUEST_METHODS
        .iter()
        .flat_map(|m| {
            let stem = m.replace('/', ".");
            [format!("{stem}.request"), format!("{stem}.response")]
        })
        .chain(NOTIFICATION_METHODS.iter().map(|m| {
            format!(
                "{}.notification",
                m.trim_start_matches('$')
                    .trim_start_matches('/')
                    .replace('/', ".")
            )
        }))
        .filter(|name| !names.contains(&name.as_str()))
        .collect();

    // then
    assert!(missing.is_empty(), "methods without a golden: {missing:?}");
}

#[test]
fn should_decode_a_golden_through_the_untyped_value_when_an_adapter_holds_one() {
    // given
    let message: serde_json::Value = serde_json::from_str(text("jfl.references.response")).unwrap();
    let result = message.get("result").cloned().unwrap();

    // when
    let envelope = codec::payload_from_value::<WireEnvelope>(result).unwrap();

    // then
    assert_eq!(envelope, references_envelope());
    assert!(!envelope.completeness.complete());
    assert_eq!(
        envelope.query.map(|q| q.uri.as_str().to_owned()).as_deref(),
        Some(REFS_URI)
    );
}
