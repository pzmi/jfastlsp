//! Compatibility (plan §6.6, fnd §6): a newer minor's unknown members decode (additive), and a
//! payload of another major is refused with a typed error, whether or not the rest of it still
//! decodes. Fixtures in `tests/fixtures/compat/`.

use jfl_protocol::codec::{self, DecodeError, decode_payload, decode_request, decode_response};
use jfl_protocol::messages::{
    ClientKind, Definition, DiagnosticSource, Handshake, HandshakeParams, Hover, ReferenceSummary,
    References, Status, Stop, SymbolFilter, SymbolKind, Symbols, VersionMismatchData,
};
use jfl_protocol::{
    ErrorCode, MajorMismatch, Outcome, PROTOCOL_VERSION, SCHEMA_VERSION, Version, WireEnvelope,
};

/// The fixtures and their decoding.
#[cfg(test)]
mod support {
    use super::*;

    pub(super) const DEFINITION: &str = include_str!("fixtures/v1/jfl.definition.response.json");
    pub(super) const UNKNOWN_FIELDS: &str =
        include_str!("fixtures/compat/envelope.unknown-fields.json");
    pub(super) const HANDSHAKE_UNKNOWN: &str =
        include_str!("fixtures/compat/handshake.unknown-fields.json");
    pub(super) const MAJOR_2: &str = include_str!("fixtures/compat/envelope.major-2.json");
    pub(super) const MAJOR_2_SAME_SHAPE: &str =
        include_str!("fixtures/compat/envelope.major-2-same-shape.json");
    pub(super) const HANDSHAKE_MAJOR_2: &str =
        include_str!("fixtures/compat/handshake.major-2.json");

    pub(super) const V2: Version = Version { major: 2, minor: 0 };

    pub(super) fn result(text: &str) -> serde_json::Value {
        serde_json::from_str::<serde_json::Value>(text)
            .unwrap()
            .get("result")
            .cloned()
            .unwrap()
    }

    pub(super) fn envelope_of(text: &str) -> WireEnvelope {
        match decode_response::<Definition>(text.as_bytes())
            .unwrap()
            .outcome
        {
            Outcome::Result(envelope) => envelope,
            Outcome::Error(error) => panic!("an error response: {error:?}"),
        }
    }
}

use support::*;

#[test]
fn should_decode_an_envelope_when_a_newer_minor_adds_members() {
    // given
    let mut expected = envelope_of(DEFINITION);
    expected.schema_version.minor = 4;

    // when
    let decoded = envelope_of(UNKNOWN_FIELDS);

    // then
    assert_eq!(decoded, expected);
}

#[test]
fn should_decode_a_handshake_when_a_newer_minor_adds_members_and_a_client_kind() {
    // given
    let bytes = HANDSHAKE_UNKNOWN.as_bytes();

    // when
    let request = decode_request::<Handshake>(bytes).unwrap();

    // then
    let HandshakeParams { protocol, client } = request.params;
    assert_eq!(protocol, Version { major: 1, minor: 3 });
    assert_eq!(client.kind, ClientKind::Other);
    assert_eq!(client.version, "0.2.0");
}

#[test]
fn should_refuse_another_major_when_the_shape_changed_too() {
    // given
    let bytes = MAJOR_2.as_bytes();

    // when
    let decoded = decode_response::<Definition>(bytes);

    // then
    assert!(
        matches!(
            decoded,
            Err(DecodeError::MajorMismatch(MajorMismatch {
                ours: SCHEMA_VERSION,
                theirs: V2
            }))
        ),
        "{decoded:?}"
    );
}

#[test]
fn should_refuse_another_major_when_the_shape_is_unchanged() {
    // given
    let bytes = MAJOR_2_SAME_SHAPE.as_bytes();

    // when
    let decoded = decode_response::<Definition>(bytes);

    // then
    assert!(
        matches!(
            decoded,
            Err(DecodeError::MajorMismatch(MajorMismatch {
                ours: SCHEMA_VERSION,
                theirs: V2
            }))
        ),
        "{decoded:?}"
    );
}

#[test]
fn should_refuse_a_handshake_when_the_proxy_speaks_another_major() {
    // given
    let bytes = HANDSHAKE_MAJOR_2.as_bytes();

    // when
    let decoded = decode_request::<Handshake>(bytes);

    // then
    assert!(
        matches!(
            decoded,
            Err(DecodeError::MajorMismatch(MajorMismatch {
                ours: PROTOCOL_VERSION,
                theirs: V2
            }))
        ),
        "{decoded:?}"
    );
}

#[test]
fn should_refuse_another_major_when_a_json_document_is_decoded_alone() {
    // given
    let changed = serde_json::to_vec(&result(MAJOR_2)).unwrap();
    let same_shape = serde_json::to_vec(&result(MAJOR_2_SAME_SHAPE)).unwrap();

    // when
    let changed = decode_payload::<WireEnvelope>(&changed);
    let same_shape = decode_payload::<WireEnvelope>(&same_shape);

    // then
    assert!(
        matches!(changed, Err(DecodeError::MajorMismatch(_))),
        "{changed:?}"
    );
    assert!(
        matches!(same_shape, Err(DecodeError::MajorMismatch(_))),
        "{same_shape:?}"
    );
}

#[test]
fn should_refuse_another_major_when_a_payload_comes_as_a_value() {
    // given
    let changed = result(MAJOR_2);
    let same_shape = result(MAJOR_2_SAME_SHAPE);

    // when
    let changed = codec::payload_from_value::<WireEnvelope>(changed);
    let same_shape = codec::payload_from_value::<WireEnvelope>(same_shape);

    // then
    assert!(
        matches!(changed, Err(DecodeError::MajorMismatch(_))),
        "{changed:?}"
    );
    assert!(
        matches!(same_shape, Err(DecodeError::MajorMismatch(_))),
        "{same_shape:?}"
    );
}

#[test]
fn should_refuse_a_message_when_it_is_another_method() {
    // given
    let bytes = include_bytes!("fixtures/v1/jfl.definition.request.json");

    // when
    let decoded = decode_request::<Hover>(bytes);

    // then
    assert!(
        matches!(
            &decoded,
            Err(DecodeError::UnexpectedMethod { expected: "jfl/hover", found }) if found == "jfl/definition"
        ),
        "{decoded:?}"
    );
}

#[test]
fn should_report_a_malformed_message_when_the_version_is_ours() {
    // given
    let truncated = DEFINITION.get(..DEFINITION.len() / 2).unwrap();
    let retyped = DEFINITION.replace("\"generation\":118", "\"generation\":\"118\"");

    // when
    let truncated = decode_response::<Definition>(truncated.as_bytes());
    let retyped = decode_response::<Definition>(retyped.as_bytes());

    // then
    assert!(
        matches!(truncated, Err(DecodeError::Malformed(_))),
        "{truncated:?}"
    );
    assert!(
        matches!(retyped, Err(DecodeError::Malformed(_))),
        "{retyped:?}"
    );
}

#[test]
fn should_refuse_a_message_as_another_method_when_its_params_do_not_decode_as_ours() {
    // given
    let bytes = include_bytes!("fixtures/v1/jfl.symbols.request.json");

    // when
    let decoded = decode_request::<Hover>(bytes);

    // then
    assert!(
        matches!(
            &decoded,
            Err(DecodeError::UnexpectedMethod { expected: "jfl/hover", found }) if found == "jfl/symbols"
        ),
        "{decoded:?}"
    );
}

#[test]
fn should_keep_the_members_complete_covers_when_a_minor_is_made() {
    // given
    let envelope = envelope_of(DEFINITION);

    // when
    let encoded = serde_json::to_value(&envelope).unwrap();
    let members: Vec<&str> = encoded
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();

    // then
    // `exact` and `possible` are what `complete` covers. A member added to this list by a minor
    // must not carry hits or change what `complete=true` asserts: an older reader drops it and
    // would forward the claim over less than it covers. That change is a new major
    // (src/messages.rs, plan §6.6), or the daemon withholds `complete` from such a reader, as it
    // does for `not_covered`, left out here since there is nothing to say (the next test).
    let mut expected = [
        "complete",
        "exact",
        "freshness",
        "incomplete_because",
        "position_encoding",
        "possible",
        "query",
        "schema_version",
        "target",
        "view",
    ];
    expected.sort_unstable();
    assert_eq!(members, expected);
}

#[test]
fn should_withhold_complete_when_a_proxy_of_1_6_would_drop_what_is_not_covered() {
    // given: an answer and a hover's counts, complete, with generated code not covered
    let said = include_str!("fixtures/v1/jfl.references.response.not-covered.json");
    let answer: WireEnvelope = serde_json::from_value(result(said)).unwrap();
    let hovered = include_str!("fixtures/v1/jfl.hover.response.not-covered.json");
    let counts: ReferenceSummary =
        serde_json::from_value(result(hovered).get("references").cloned().unwrap()).unwrap();
    let whole = envelope_of(DEFINITION);
    let [older, same, newer] = [6, 7, 8].map(|minor| Version { major: 1, minor });

    // when
    let to_older = answer.clone().for_peer(older);
    let counts_to_older = counts.clone().for_peer(older);

    // then: the older one reads an incomplete answer that says why, as before 1.7
    assert!(answer.completeness.complete() && counts.complete);
    assert!(!to_older.completeness.complete());
    assert_eq!(
        to_older.completeness.incomplete_because(),
        answer.not_covered
    );
    assert!(to_older.not_covered.is_empty());
    assert!(!counts_to_older.complete && counts_to_older.not_covered.is_empty());
    let [reason] = counts_to_older.reasons.as_slice() else {
        panic!("{:?}", counts_to_older.reasons);
    };
    assert_eq!(
        (&reason.why, reason.passing),
        (&counts.not_covered[0], false)
    );
    // and one that knows the member is sent it, and an answer with nothing to say is the same to all
    for peer in [same, newer] {
        assert_eq!(answer.clone().for_peer(peer), answer);
        assert_eq!(counts.clone().for_peer(peer), counts);
    }
    assert_eq!(whole.clone().for_peer(older), whole);
}

#[test]
fn should_keep_a_definition_likely_when_an_older_proxy_does_not_know_its_reason() {
    // given: a definition that waits for the build alone, and one of two members that a static import names
    let layout = include_str!("fixtures/v1/jfl.definition.response.layout.json");
    let imported = include_str!("fixtures/v1/jfl.definition.response.imported.json");
    let cases = [
        (layout, 10, "name_and_arity", "standard source layout"),
        (imported, 13, "overload_not_proved", "imported by name"),
    ];
    for (said, since, code, words) in cases {
        let answer: WireEnvelope = serde_json::from_value(result(said)).unwrap();
        let [older, same] = [since - 1, since].map(|minor| Version { major: 1, minor });

        // when
        let to_older = answer.clone().for_peer(older);

        // then: the older one gets a reason that is likely to it too, and reads the same words
        let [sent, hit] = [&to_older, &answer].map(|envelope| &envelope.likely_definition()[0]);
        assert_eq!(sent.reason, code);
        assert_eq!((&sent.why, &sent.uri), (&hit.why, &hit.uri));
        assert!(sent.why.contains(words), "{}", sent.why);
        assert_eq!(answer.clone().for_peer(same), answer);
    }
}

#[test]
fn should_accept_a_stop_when_its_params_are_omitted_or_null() {
    // given
    let messages = [
        r#"{"jsonrpc":"2.0","id":3,"method":"jfl/stop"}"#,
        r#"{"jsonrpc":"2.0","id":3,"method":"jfl/stop","params":null}"#,
        r#"{"jsonrpc":"2.0","id":3,"method":"jfl/stop","params":{"reason":"major 2"}}"#,
    ];

    // when
    let decoded: Vec<bool> = messages
        .iter()
        .map(|text| decode_request::<Stop>(text.as_bytes()).is_ok())
        .collect();
    let position_without_params =
        decode_request::<Hover>(br#"{"jsonrpc":"2.0","id":3,"method":"jfl/hover"}"#);

    // then
    assert_eq!(decoded, [true, true, true]);
    assert!(matches!(
        position_without_params,
        Err(DecodeError::Malformed(_))
    ));
}

#[test]
fn should_read_clamp_as_false_when_it_is_absent_and_write_it_only_when_true() {
    // given
    let absent = r#"{"uri":"file:///w/A.java","line":1,"col":2,"position_encoding":"utf-16"}"#;
    let set =
        r#"{"uri":"file:///w/A.java","line":1,"col":2,"position_encoding":"utf-16","clamp":true}"#;

    // when
    let read_absent: jfl_protocol::messages::PositionParams = serde_json::from_str(absent).unwrap();
    let read_set: jfl_protocol::messages::PositionParams = serde_json::from_str(set).unwrap();

    // then
    assert!(!read_absent.clamp);
    assert!(read_set.clamp);
    assert_eq!(serde_json::to_string(&read_absent).unwrap(), absent);
    assert_eq!(serde_json::to_string(&read_set).unwrap(), set);
}

#[test]
fn should_read_whole_as_false_when_it_is_absent_and_write_it_only_when_true() {
    // given
    let absent = r#"{"uri":"file:///w/A.java","line":1,"col":2,"position_encoding":"utf-16"}"#;
    let set =
        r#"{"uri":"file:///w/A.java","line":1,"col":2,"position_encoding":"utf-16","whole":true}"#;

    // when
    let read_absent: jfl_protocol::messages::PositionParams = serde_json::from_str(absent).unwrap();
    let read_set: jfl_protocol::messages::PositionParams = serde_json::from_str(set).unwrap();

    // then
    assert!(!read_absent.whole);
    assert!(read_set.whole);
    assert_eq!(serde_json::to_string(&read_absent).unwrap(), absent);
    assert_eq!(serde_json::to_string(&read_set).unwrap(), set);
}

#[test]
fn should_read_a_search_s_whole_as_false_when_it_is_absent_and_write_it_only_when_true() {
    use jfl_protocol::messages::{DocumentSymbolsParams, SymbolsParams};

    // given: a search and an outline, as a proxy before protocol 1.5 sends them, and as this one does
    let search = r#"{"worktree":"file:///w","query":"A","kind":null,"limit":null,"position_encoding":"utf-16"}"#;
    let outline = r#"{"uri":"file:///w/A.java","position_encoding":"utf-16"}"#;
    let whole = |params: &str| params.replace('}', r#","whole":true}"#);

    // when
    let [old, new] = [search.to_owned(), whole(search)]
        .map(|json| (serde_json::from_str::<SymbolsParams>(&json).unwrap(), json));
    let [old_outline, new_outline] = [outline.to_owned(), whole(outline)].map(|json| {
        (
            serde_json::from_str::<DocumentSymbolsParams>(&json).unwrap(),
            json,
        )
    });

    // then
    assert_eq!([old.0.whole, new.0.whole], [false, true]);
    assert_eq!([old_outline.0.whole, new_outline.0.whole], [false, true]);
    for (params, json) in [old, new] {
        assert_eq!(serde_json::to_string(&params).unwrap(), json);
    }
    for (params, json) in [old_outline, new_outline] {
        assert_eq!(serde_json::to_string(&params).unwrap(), json);
    }
}

#[test]
fn should_read_documents_without_the_disk_seen_when_a_proxy_of_1_2_sends_them() {
    use jfl_protocol::messages::{DidChangeParams, DidOpenParams};

    // given
    let open = r#"{"uri":"file:///w/A.java","version":1,"text":"class A {}"}"#;
    let change =
        r#"{"uri":"file:///w/A.java","version":2,"position_encoding":"utf-16","changes":[]}"#;

    // when
    let opened: DidOpenParams = serde_json::from_str(open).unwrap();
    let changed: DidChangeParams = serde_json::from_str(change).unwrap();

    // then
    assert_eq!((opened.disk, changed.disk), (None, None));
    assert_eq!(serde_json::to_string(&opened).unwrap(), open);
    assert_eq!(serde_json::to_string(&changed).unwrap(), change);
}

#[test]
fn should_read_include_declaration_as_false_when_it_is_absent_and_write_it_only_when_true() {
    // given
    let absent = r#"{"uri":"file:///w/A.java","line":1,"col":2,"position_encoding":"utf-16","exact_only":false}"#;
    let set = r#"{"uri":"file:///w/A.java","line":1,"col":2,"position_encoding":"utf-16","exact_only":false,"include_declaration":true}"#;

    // when
    let read_absent: jfl_protocol::messages::ReferencesParams =
        serde_json::from_str(absent).unwrap();
    let read_set: jfl_protocol::messages::ReferencesParams = serde_json::from_str(set).unwrap();

    // then
    assert!(!read_absent.include_declaration);
    assert!(read_set.include_declaration);
    assert_eq!(serde_json::to_string(&read_absent).unwrap(), absent);
    assert_eq!(serde_json::to_string(&read_set).unwrap(), set);
}

#[test]
fn should_read_proximity_as_absent_when_it_is_not_sent_and_write_it_only_when_asked() {
    // given: a request of an older proxy, one that asks, and a hit of an older daemon and of ours
    let absent = r#"{"uri":"file:///w/A.java","line":1,"col":2,"position_encoding":"utf-16","exact_only":false}"#;
    let asked = r#"{"uri":"file:///w/A.java","line":1,"col":2,"position_encoding":"utf-16","exact_only":false,"proximity":true}"#;
    let older_hit = r#"{"uri":"file:///w/B.java","range":[1,2,1,4],"reason":"name_and_arity","why":"matched by name and arity"}"#;
    let ranked_hit = r#"{"uri":"file:///w/B.java","range":[1,2,1,4],"reason":"name_and_arity","why":"matched by name and arity","proximity":"same_package"}"#;

    // when
    let read_absent: jfl_protocol::messages::ReferencesParams =
        serde_json::from_str(absent).unwrap();
    let read_asked: jfl_protocol::messages::ReferencesParams = serde_json::from_str(asked).unwrap();
    let read_older: jfl_protocol::envelope::WirePossible = serde_json::from_str(older_hit).unwrap();
    let read_ranked: jfl_protocol::envelope::WirePossible =
        serde_json::from_str(ranked_hit).unwrap();

    // then
    assert!(!read_absent.proximity);
    assert!(read_asked.proximity);
    assert_eq!(serde_json::to_string(&read_absent).unwrap(), absent);
    assert_eq!(serde_json::to_string(&read_asked).unwrap(), asked);
    assert_eq!(read_older.proximity(), None);
    assert_eq!(
        read_ranked.proximity(),
        Some(jfl_domain::Proximity::SamePackage)
    );
    assert_eq!(serde_json::to_string(&read_older).unwrap(), older_hit);
    assert_eq!(serde_json::to_string(&read_ranked).unwrap(), ranked_hit);
}

#[test]
fn should_read_evidence_as_absent_when_an_older_daemon_sends_none_and_keep_a_code_it_does_not_know()
{
    // given: a hit without evidence, as ours, one of a daemon of protocol 1.6 to 1.9, and a newer daemon's
    let hits = [
        r#"{"uri":"file:///w/B.java","range":[1,2,1,4]}"#,
        r#"{"uri":"file:///w/B.java","range":[1,2,1,4],"evidence":"standard_source_layout","why":"standard source layout"}"#,
        r#"{"uri":"file:///w/B.java","range":[1,2,1,4],"evidence":"a_newer_one","why":"a newer one"}"#,
    ];

    // when
    let read =
        hits.map(|hit| serde_json::from_str::<jfl_protocol::envelope::WireExact>(hit).unwrap());
    // and a proxy from before reads such a hit as a place
    let older: jfl_protocol::envelope::WireLocation = serde_json::from_str(hits[1]).unwrap();

    // then
    let codes = read.each_ref().map(|hit| hit.evidence.as_deref());
    assert_eq!(
        codes,
        [None, Some("standard_source_layout"), Some("a_newer_one")]
    );
    assert_eq!(older, read[1].location);
    for (hit, sent) in read.iter().zip(hits) {
        assert_eq!(serde_json::to_string(hit).unwrap(), sent);
    }
}

#[test]
fn should_decode_the_messages_of_protocol_1_0_when_this_build_speaks_a_newer_minor() {
    // given: what a proxy and a daemon of protocol 1.0 wrote
    let request = include_bytes!("fixtures/compat/handshake.minor-0.json");
    let response = include_bytes!("fixtures/compat/handshake-response.minor-0.json");
    let status = include_bytes!("fixtures/compat/status.minor-0.json");
    let references = include_bytes!("fixtures/compat/references.minor-0.json");
    let mismatch = include_bytes!("fixtures/compat/error.version-mismatch.minor-0.json");
    let old = Version { major: 1, minor: 0 };

    // when
    let request = decode_request::<Handshake>(request).unwrap();
    let response = decode_response::<Handshake>(response).unwrap();
    let status = decode_response::<Status>(status).unwrap();
    let references = decode_response::<References>(references).unwrap();
    let Outcome::Error(mismatch) = decode_response::<Handshake>(mismatch).unwrap().outcome else {
        panic!("a version mismatch decoded as a result");
    };

    // then: they decode here, the old wording is kept as sent, and the old side accepts ours
    assert_eq!(request.params.protocol, old);
    assert!(matches!(response.outcome, Outcome::Result(r) if r.protocol == old));
    assert!(matches!(status.outcome, Outcome::Result(s) if s.daemon.protocol == old));
    assert!(matches!(
        references.outcome,
        Outcome::Result(e) if e.completeness.incomplete_because()
            == ["396 files in other JVM languages not indexed"]
    ));
    assert_eq!(mismatch.code, ErrorCode::VersionMismatch);
    assert_eq!(
        serde_json::from_value::<VersionMismatchData>(mismatch.data.unwrap()).unwrap(),
        VersionMismatchData {
            daemon: old,
            client: V2
        }
    );
    assert!(PROTOCOL_VERSION > old);
    assert_eq!(old.check(PROTOCOL_VERSION), Ok(()));
}

#[test]
fn should_read_the_counts_without_reasons_when_a_daemon_of_1_1_answers() {
    // given: a hover of a daemon of 1.1, and ours as a proxy of 1.1 reads it
    #[derive(serde::Deserialize)]
    struct SummaryOf1_1 {
        exact: u32,
        possible: u32,
        complete: bool,
    }
    let older = include_bytes!("fixtures/compat/hover.minor-1.json");
    let ours = result(include_str!("fixtures/v1/jfl.hover.response.counts.json"));

    // when
    let older = decode_response::<Hover>(older).unwrap();
    let read_there: SummaryOf1_1 =
        serde_json::from_value(ours.get("references").cloned().unwrap()).unwrap();

    // then: incomplete either way, with no reason known from the older one
    let Outcome::Result(older) = older.outcome else {
        panic!("a hover decoded as an error");
    };
    let counts = older.references.unwrap();
    assert_eq!(
        (counts.exact, counts.possible, counts.complete),
        (12, 3, false)
    );
    assert!(counts.reasons.is_empty());
    assert_eq!(
        (read_there.exact, read_there.possible, read_there.complete),
        (12, 3, false)
    );
}

#[test]
fn should_read_the_type_filter_and_write_class_when_types_are_asked_for() {
    // given: the filter's two spellings, and a value no build knows
    let class = include_str!("fixtures/v1/jfl.symbols.request.json").trim_end();
    let neutral = include_str!("fixtures/compat/symbols.type-filter.json");
    let unknown = neutral.replace(r#""kind":"type""#, r#""kind":"struct""#);

    // when
    let from_class = decode_request::<Symbols>(class.as_bytes()).unwrap();
    let from_type = decode_request::<Symbols>(neutral.as_bytes()).unwrap();
    let from_unknown = decode_request::<Symbols>(unknown.as_bytes());

    // then: `class` is what is written, since a daemon of 1.0 refuses `type`
    assert_eq!(from_type.params, from_class.params);
    assert_eq!(from_type.params.kind, Some(SymbolFilter::Type));
    assert_eq!(
        serde_json::to_string(&SymbolFilter::Type).unwrap(),
        r#""class""#
    );
    assert!(from_unknown.is_err(), "{from_unknown:?}");
}

#[test]
fn should_fall_back_when_a_newer_minor_names_another_language_s_kind_source_or_reason() {
    // given: what a daemon that indexes a second language might add
    let kind = r#""struct""#;
    let source = r#""another_compiler""#;
    let hit =
        r#"{"uri":"file:///w/b.x","range":[1,2,1,4],"reason":"another_reason","why":"words"}"#;

    // when
    let kind: SymbolKind = serde_json::from_str(kind).unwrap();
    let source: DiagnosticSource = serde_json::from_str(source).unwrap();
    let read: jfl_protocol::envelope::WirePossible = serde_json::from_str(hit).unwrap();

    // then
    assert_eq!(kind, SymbolKind::Other);
    assert_eq!(source, DiagnosticSource::Other);
    assert_eq!(serde_json::to_string(&read).unwrap(), hit);
}
