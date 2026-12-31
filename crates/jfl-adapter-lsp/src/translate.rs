//! LSP 3.17 ↔ `jfl-protocol`, field by field, with the two rules the proxy owes the client.
//!
//! - **URIs are echoed as the client sent them** (LSP-01's decision, plan §2.3). Clients compare
//!   URIs as strings, so `file:///a+b/A.java` and `file:///a%2Bb/A.java`, one file, do not match
//!   in a client that sent the first. A location in a document the client named in the request,
//!   or opened, carries the client's spelling ([`Echo`]); any other carries the daemon's canonical
//!   form. Without the `url` or `fluent-uri` feature, `gen-lsp-types`' `Uri` is the string as
//!   received, so nothing on the way normalises it.
//! - **A column past the end of its line is clamped to the line end** (LSP 3.17, `Position`:
//!   "if the character value is greater than the line length it defaults back to the line
//!   length"), using the length `jfl-domain` reports ([`offset`]). The CLI refuses the same
//!   position (plan §2.3). No arithmetic on positions happens here: conversions stay in
//!   `jfl-domain`.

use std::collections::HashMap;
use std::num::NonZeroUsize;

use gen_lsp_types::{
    Code, Diagnostic, DiagnosticSeverity, DidChangeTextDocumentParams, DidCloseTextDocumentParams,
    DidOpenTextDocumentParams, Location, Position, PublishDiagnosticsParams, Range,
    TextDocumentContentChangeEvent, TextDocumentPositionParams, Uri,
};
use jfl_domain::{
    ALLOWANCE_CUT_PROOF, ByteOffset, CLASSES_MAY_BE_CHANGED, DEADLINE_CUT_PROOF, FileUri,
    LOCAL_CLASSES_UNFOLLOWED, LineIndex, MEMBERS_UNPLACED, NAMED_IN_UNINDEXABLE, NOT_SEARCHED_YET,
    PositionEncoding, PositionError, RESULTS_CAPPED, SYMBOLS_UNADDRESSED, SymbolId, UriError,
};
use jfl_protocol::DocumentUri;
use jfl_protocol::envelope::{
    WireEnvelope, WireLocation, WirePossible, WireRange, WireTargetStatus, reason_code,
};
use jfl_protocol::messages::{
    self, DiagnosticSource, DocumentSymbolsResult, HoverResult, PositionParams, ReferenceSummary,
    Severity, SymbolKind, SymbolsResult, WireCountsReason, WireDiagnostic,
};
use serde_json::Value;

/// The client's spelling of each document it opened (`didOpen`), by the file it names.
///
/// Keyed on the [`FileUri`], so a `didClose` spelled otherwise than its `didOpen` still finds the
/// entry (`jfl_protocol::DocumentUri`'s rule).
#[derive(Debug, Clone, Default)]
pub struct UriBook {
    spellings: HashMap<FileUri, Box<str>>,
}

impl UriBook {
    /// Records how the client spells `uri`'s file; a later spelling replaces an earlier one.
    pub fn open(&mut self, uri: &DocumentUri) {
        self.spellings
            .insert(uri.file().clone(), uri.as_str().into());
    }

    /// Forgets `file`.
    pub fn close(&mut self, file: &FileUri) {
        self.spellings.remove(file);
    }

    /// The client's spelling of `file`, if it opened it.
    #[must_use]
    pub fn spelling(&self, file: &FileUri) -> Option<&str> {
        self.spellings.get(file).map(AsRef::as_ref)
    }
}

/// Where a location's URI text comes from: the document named in the request first, then the
/// documents the client opened, else the canonical form.
#[derive(Debug, Clone, Copy, Default)]
pub struct Echo<'a> {
    /// The document the request names, as sent.
    pub named: Option<&'a DocumentUri>,
    /// The documents the client opened.
    pub opened: Option<&'a UriBook>,
}

impl Echo<'_> {
    /// The text to send for `uri`.
    ///
    /// Pinned by: `translate::tests::should_echo_the_client_spelling_when_it_named_the_file` and
    /// `fixtures/lsp/uri-echo.jsonl`.
    #[must_use]
    pub fn text<'u>(&'u self, uri: &'u DocumentUri) -> &'u str {
        if let Some(named) = self.named
            && named.file() == uri.file()
        {
            return named.as_str();
        }
        self.opened
            .and_then(|book| book.spelling(uri.file()))
            .unwrap_or(uri.as_str())
    }
}

/// The client's position params as `jfl-protocol`'s, the URI kept as sent.
///
/// Pinned by: `translate::tests::should_keep_the_uri_text_when_params_are_translated`.
pub fn position_params(
    params: &TextDocumentPositionParams,
    encoding: PositionEncoding,
) -> Result<PositionParams, UriError> {
    let uri = DocumentUri::parse(&params.text_document.uri.0)?;
    Ok(PositionParams {
        uri,
        line: params.position.line,
        col: params.position.character,
        position_encoding: encoding,
        clamp: true,
        whole: false,
    })
}

/// A wire range as an LSP range, in the same encoding.
#[must_use]
pub fn range(range: WireRange) -> Range {
    let WireRange(range) = range;
    let position = |p: jfl_domain::Position| Position::new(p.line(), p.column());
    Range::new(position(range.start()), position(range.end()))
}

/// A wire location as an LSP location, its URI echoed.
#[must_use]
pub fn location(location: &WireLocation, echo: &Echo<'_>) -> Location {
    Location::new(
        Uri(echo.text(&location.uri).to_owned()),
        range(location.range),
    )
}

/// The envelope's hits as LSP locations: `exact` first, then `possible`, so a client that reads
/// a prefix still sees the proven ones (plan §2.5).
///
/// Pinned by: `translate::tests::should_put_exact_hits_first_when_an_envelope_is_translated`.
#[must_use]
pub fn locations(envelope: &WireEnvelope, echo: &Echo<'_>) -> Vec<Location> {
    let exact = envelope
        .exact
        .iter()
        .map(|hit| location(&hit.location, echo));
    let possible = envelope
        .possible
        .iter()
        .map(|hit| Location::new(Uri(echo.text(&hit.uri).to_owned()), range(hit.range)));
    exact.chain(possible).collect()
}

/// `textDocument/definition`'s result for an envelope (plan §2.5, the LSP-02 card's decision):
/// the `exact` locations; else, when the target is a proved owner's overload set
/// (`ambiguous`), those overloads; else the likely definition, what the scope rules bind without a
/// proof ([`WireEnvelope::likely_definition`], ADR 0045); else nothing. The other `possible`
/// candidates (same-name members of any type, for an unknown receiver) are never sent: plan §2.2
/// forbids a same-name match from another type. LSP's result has no place to say that a likely one is
/// unproved, nor for completeness: hover's status line on the same use is LSP's channel for both, and
/// `jfl/definition` and the CLI keep the whole envelope.
///
/// Pinned by: `translate::tests::should_send_the_proved_or_the_likely_and_nothing_else_when_a_definition_is_translated`
/// and the transcript `fixtures/lsp/definition-likely.jsonl`.
#[must_use]
pub fn definition(envelope: &WireEnvelope, echo: &Echo<'_>) -> Vec<Location> {
    if !envelope.exact.is_empty() {
        return envelope
            .exact
            .iter()
            .map(|hit| location(&hit.location, echo))
            .collect();
    }
    let overloads = envelope
        .target
        .as_ref()
        .is_some_and(|t| t.status == WireTargetStatus::Ambiguous);
    let unproved = if overloads {
        &envelope.possible
    } else {
        envelope.likely_definition()
    };
    unproved
        .iter()
        .map(|hit| {
            location(
                &WireLocation {
                    uri: hit.uri.clone(),
                    range: hit.range,
                },
                echo,
            )
        })
        .collect()
}

/// What `textDocument/references` sends (plan §2.5): the `exact` hits alone, or `exact` then
/// `possible` (the envelope's superset, cut at the session's limit), so a client that reads a
/// prefix still sees the proven ones. Set per session by `initializationOptions.referencesMode` (`"exact"` | `"superset"`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReferencesMode {
    /// `exact` only: what is proved, and nothing else.
    Exact,
    /// `exact`, then the `possible` candidates, as many as the session's limit allows
    /// ([`references_limit`]).
    Superset,
}

/// The `referencesMode` of a session whose client names none, or one this build does not know.
///
/// `superset` (ADR 0040, plan §2.5): before SEM-03's resolver few sites are proved, and LSP's
/// references carry no completeness, so `exact` would answer near-empty lists that look whole:
/// the worst answer (ADR 0014). [`DEFAULT_REFERENCES_LIMIT`] bounds what it costs. Read in one
/// place, [`references_mode`].
///
/// Pinned by: `fixtures/lsp/references-default-mode.jsonl` and `references-default-limit.jsonl`.
pub const DEFAULT_REFERENCES_MODE: ReferencesMode = ReferencesMode::Superset;

/// The session's `referencesMode` from `initialize`'s params: `initializationOptions.referencesMode`
/// when it is `"exact"` or `"superset"`, [`DEFAULT_REFERENCES_MODE`] otherwise. The one place the
/// default is read.
///
/// Pinned by: `translate::tests::should_read_the_references_mode_when_the_client_names_one` and
/// `fixtures/lsp/references-mode-exact.jsonl`, `references-mode-superset.jsonl`,
/// `references-default-mode.jsonl`.
#[must_use]
pub fn references_mode(initialize: &Value) -> ReferencesMode {
    match initialize
        .pointer("/initializationOptions/referencesMode")
        .and_then(Value::as_str)
    {
        Some("exact") => ReferencesMode::Exact,
        Some("superset") => ReferencesMode::Superset,
        _ => DEFAULT_REFERENCES_MODE,
    }
}

/// The `referencesLimit` of a session whose client names none, or an invalid one: the 50 nearest
/// `possible` locations (ADR 0040; the number's reasons are plan §2.5's). It is the server's, not
/// a plugin's, so every client gets it. Read in one place, [`references_limit`].
///
/// Pinned by: `fixtures/lsp/references-default-limit.jsonl`.
pub const DEFAULT_REFERENCES_LIMIT: Option<ReferencesLimit> = match NonZeroUsize::new(50) {
    Some(limit) => Some(ReferencesLimit::Default(limit)),
    None => None,
};

/// How many `possible` locations a references list may have. The uses that only the build has to confirm
/// (ADR 0049) come first among them in each case; whether they count is what differs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReferencesLimit {
    /// The server's own: of the others only. What waits for the build is sent whole, as `exact` is.
    Default(NonZeroUsize),
    /// The one a client named: of all `possible` ones, as the setting is documented.
    Named(NonZeroUsize),
}

impl ReferencesLimit {
    /// The number.
    #[must_use]
    pub const fn get(self) -> usize {
        match self {
            Self::Default(limit) | Self::Named(limit) => limit.get(),
        }
    }
}

/// The most `possible` locations `textDocument/references` sends in this session, from
/// `initializationOptions.referencesLimit`: a positive integer is that limit, `0` is no limit
/// (`None`), and an absent or invalid one (`-1`, `2.5`, `"50"`) is [`DEFAULT_REFERENCES_LIMIT`].
/// Only a JSON integer up to `u64::MAX` counts: a larger one, and a whole number written as a
/// float (`50.0`), are invalid too. Read once, at `initialize`. The key sits inside
/// `initializationOptions`, which `.lsp.json` documents (plan §2.6), so a plugin sets it with no
/// undocumented key.
///
/// Pinned by: `translate::tests::should_read_the_references_limit_when_the_client_names_a_whole_number`
/// and `fixtures/lsp/references-default-limit.jsonl`, `references-no-limit.jsonl`,
/// `references-limit.jsonl`.
#[must_use]
pub fn references_limit(initialize: &Value) -> Option<ReferencesLimit> {
    match initialize
        .pointer("/initializationOptions/referencesLimit")
        .and_then(Value::as_u64)
    {
        // A number past `usize` is past any list's length too.
        Some(limit) => NonZeroUsize::new(usize::try_from(limit).unwrap_or(usize::MAX))
            .map(ReferencesLimit::Named),
        None => DEFAULT_REFERENCES_LIMIT,
    }
}

/// What `textDocument/references` sends, and what it left out.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct References {
    /// The locations: `exact`, then the `possible` ones sent.
    pub locations: Vec<Location>,
    /// The cut, when the `referencesLimit` left `possible` locations out.
    pub cut: Option<ReferencesCut>,
}

/// A `possible` list cut by the session's `referencesLimit`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReferencesCut {
    /// The `exact` locations, all sent.
    pub exact: usize,
    /// The locations sent that only the build has to confirm, and how many of them the daemon found.
    pub unconfirmed: [usize; 2],
    /// The other `possible` locations sent.
    pub sent: usize,
    /// The other `possible` locations the daemon found.
    pub possible: usize,
}

/// `textDocument/references`' result for an envelope in `mode` with the session's `limit` (plan
/// §2.5, LSP-07): the `exact` locations, then, in `superset` mode, the `possible` ones: those that only the
/// build has to confirm, wherever they are, and then the others, both nearest
/// first (by [`WirePossible::proximity`]: the asked file, its package, the files importing the
/// declaring type, the rest, the files of other languages; in each group the calls that
/// generated code leads to the field before what only has the name, both in the envelope's order; a hit without a
/// known rank last), at most `limit` of them ([`ReferencesLimit`]: the default counts the others alone).
/// `exact` is never cut. LSP's result carries no
/// completeness: hover's status line is its channel, and a cut is said by
/// [`references_message`] and in hover's counts ([`hover`]).
///
/// Pinned by: `translate::tests::should_send_possible_hits_only_in_superset_mode_when_references_are_translated`,
/// `translate::tests::should_send_the_nearest_possible_hits_first_and_cut_only_them_when_a_limit_is_set`,
/// `translate::tests::should_send_a_call_to_generated_code_before_what_only_has_the_name_when_both_are_as_near`,
/// `translate::tests::should_send_whole_and_first_what_waits_for_the_build_when_the_limit_is_the_default`,
/// `translate::tests::should_count_what_waits_for_the_build_when_the_client_names_the_limit`,
/// `fixtures/lsp/references-proximity.jsonl` and `fixtures/lsp/references-limit.jsonl`.
#[must_use]
pub fn references(
    envelope: &WireEnvelope,
    mode: ReferencesMode,
    limit: Option<ReferencesLimit>,
    echo: &Echo<'_>,
) -> References {
    let exact = envelope
        .exact
        .iter()
        .map(|hit| location(&hit.location, echo));
    if mode == ReferencesMode::Exact {
        return References {
            locations: exact.collect(),
            cut: None,
        };
    }
    let mut possible: Vec<&WirePossible> = envelope.possible.iter().collect();
    // Stable: each group keeps the envelope's order. Unknown ranks go last.
    possible.sort_by_key(|hit| {
        let rank = hit.proximity();
        // A call to generated code was worked out: on the lombok corpus every one that javac judges
        // is right, and 13 % of a field's other possible uses. So was what a syntax error alone keeps from a proof.
        let worked_out = [
            jfl_domain::Reason::GeneratedMember,
            jfl_domain::Reason::SyntaxError,
        ];
        let named = !worked_out
            .into_iter()
            .any(|of| hit.reason == reason_code(of));
        (!waits_for_the_build(hit), rank.is_none(), rank, named)
    });
    let waiting = possible
        .iter()
        .filter(|hit| waits_for_the_build(hit))
        .count();
    let room = match limit {
        None => possible.len(),
        Some(ReferencesLimit::Default(limit)) => waiting.saturating_add(limit.get()),
        Some(ReferencesLimit::Named(limit)) => limit.get(),
    };
    let sent = room.min(possible.len());
    let unconfirmed = sent.min(waiting);
    let cut = (sent < possible.len()).then_some(ReferencesCut {
        exact: envelope.exact.len(),
        unconfirmed: [unconfirmed, waiting],
        sent: sent.saturating_sub(unconfirmed),
        possible: possible.len().saturating_sub(waiting),
    });
    let nearest = possible
        .into_iter()
        .take(sent)
        .map(|hit| Location::new(Uri(echo.text(&hit.uri).to_owned()), range(hit.range)));
    References {
        locations: exact.chain(nearest).collect(),
        cut,
    }
}

/// Whether only the build has to confirm `hit` (ADR 0049).
fn waits_for_the_build(hit: &WirePossible) -> bool {
    hit.reason == reason_code(jfl_domain::Reason::BuildUnconfirmed)
}

/// LSP 3.17's `MessageType.Warning`.
const WARNING: u32 = 2;

/// The `window/showMessage` params that say what a `textDocument/references` list lacks: that it was
/// `cut` (LSP-07), with the uses that neither time nor the allowance was left to check, which are then among the `possible`; and the uses
/// in files that cannot be indexed (LSP-09). `None` when it lacks nothing it knows of. One warning for the
/// list, sent before the result. They are known by the daemon's words ([`DEADLINE_CUT_PROOF`],
/// [`ALLOWANCE_CUT_PROOF`], [`NAMED_IN_UNINDEXABLE`]): one of a build that words them otherwise is not told apart, and only not said.
/// Whether Claude Code shows it to the agent is not documented (`doc/plugins.md`).
///
/// Pinned by: `fixtures/lsp/references-limit.jsonl`
/// and `translate::tests::should_say_once_what_a_list_lacks_when_time_ran_out_or_a_file_cannot_be_indexed`.
#[must_use]
pub fn references_message(envelope: &WireEnvelope, cut: Option<ReferencesCut>) -> Option<Value> {
    let mut parts = Vec::new();
    if let Some(cut) = cut {
        let (waiting, other) = match cut.unconfirmed {
            [_, 0] => (String::new(), ""),
            [sent, found] if sent == found => (
                format!(", {sent} that only the build has to confirm"),
                "other ",
            ),
            [sent, found] => (
                format!(", {sent} of {found} that only the build has to confirm"),
                "other ",
            ),
        };
        let mut part = format!(
            "sent {} exact{waiting} and the {} nearest of {} {other}possible \
             locations (initializationOptions.referencesLimit)",
            cut.exact, cut.sent, cut.possible
        );
        let mut unchecked = Vec::new();
        for (words, ended) in [
            (DEADLINE_CUT_PROOF, "time ran out"),
            (ALLOWANCE_CUT_PROOF, "the allowance for proofs was used up"),
        ] {
            let cut = |hit: &&WirePossible| hit.why.contains(words);
            let count = envelope.possible.iter().filter(cut).count();
            if count > 0 {
                unchecked.push(format!(
                    "{ended} before {count} of the possible were checked"
                ));
            }
        }
        if !unchecked.is_empty() {
            part.push_str(&format!(
                "; {}, so uses that can be proved may be among those sent as possible or cut",
                unchecked.join(" and ")
            ));
        }
        parts.push(part);
    }
    let because = envelope.completeness.incomplete_because();
    if let Some(files) = because.iter().find(|r| r.contains(NAMED_IN_UNINDEXABLE)) {
        parts.push(format!("may lack uses: {files}"));
    }
    warning("textDocument/references", &parts)
}

/// The warning that `method`'s list lacks what `parts` say; `None` with no part.
fn warning(method: &str, parts: &[String]) -> Option<Value> {
    (!parts.is_empty()).then(|| {
        serde_json::json!({
            "type": WARNING,
            "message": format!("jfl: {method} {}", parts.join("; it ")),
        })
    })
}

/// Those of the reasons `because` an answer is incomplete that hold one of `words`, as the parts of a
/// [`warning`].
fn lacking(because: &[String], words: &[&str]) -> Vec<String> {
    let said = |reason: &&String| words.iter().any(|w| reason.contains(w));
    let because = because.iter().filter(said);
    because.map(|r| format!("is not whole: {r}")).collect()
}

/// The `window/showMessage` params that say a `textDocument/implementation` list was cut at the most candidates a
/// query looks at (LSP-21), or may lack a local class whose names are spelled with Unicode escapes (LSP-22), or one of a file whose members have no known type (PREC-20), or a subtype that only a tool of the build makes one (PREC-22): hover
/// counts references alone, so nothing else says it. That a subtype may be in another language or generated is not
/// said: in a repository where it may be, it may at nearly every list. That a tool of the build may change classes is, though it
/// too is said at every list of such a view: few builds have one, and an empty list may then be wrong. As [`references_message`]
/// otherwise.
///
/// Pinned by: `translate::tests::should_say_what_symbols_and_implementations_lack_when_they_were_cut`.
#[must_use]
pub fn implementation_message(envelope: &WireEnvelope) -> Option<Value> {
    let because = envelope.completeness.incomplete_because();
    let parts = lacking(
        because,
        &[
            RESULTS_CAPPED,
            LOCAL_CLASSES_UNFOLLOWED,
            MEMBERS_UNPLACED,
            CLASSES_MAY_BE_CHANGED,
        ],
    );
    warning("textDocument/implementation", &parts)
}

/// The `window/showMessage` params that say what the symbols of a `workspace/symbol` lack (LSP-21): more matched
/// than are listed, files are not read yet, or declarations have no identity to list them by. Files that do not
/// parse or are in another language are not said: a repository that has some has them at every search, and an empty
/// answer that one of them may prove wrong is an error instead. As [`references_message`] otherwise.
///
/// Pinned by: `translate::tests::should_say_what_symbols_and_implementations_lack_when_they_were_cut`.
#[must_use]
pub fn symbols_message(result: &SymbolsResult) -> Option<Value> {
    let because = result.completeness.incomplete_because();
    let words = [RESULTS_CAPPED, NOT_SEARCHED_YET, SYMBOLS_UNADDRESSED];
    warning("workspace/symbol", &lacking(because, &words))
}

/// `textDocument/implementation`'s result for an envelope: `exact` first, then `possible` (plan
/// §2.2: same-name types whose supertype is not proved, anonymous classes), so a truncated read
/// still sees the proven ones. Unlike a definition's, an implementation's candidates are never
/// another target's: each is a subtype by name of the one asked about.
///
/// Pinned by: `fixtures/lsp/implementation.jsonl`.
#[must_use]
pub fn implementation(envelope: &WireEnvelope, echo: &Echo<'_>) -> Vec<Location> {
    locations(envelope, echo)
}

/// `textDocument/hover`'s result for the daemon's hover (plan §2.2, §2.5): `null` when nothing is
/// at the position; otherwise Markdown with the signature, the status line as the daemon wrote it
/// (LSP's only completeness channel), the reference summary of a declaration, the module and the
/// Javadoc, and the hovered name's range. Which of the summary's candidates nobody checked, and what
/// `textDocument/references` does with them, stands beside the counts ([`counted`], [`the_list`]). The
/// summary's `complete` is about the counted places, and `incomplete`
/// is followed by why ([`incomplete_counts`]). What the counts do not cover is the next line,
/// complete or not (ADR 0043: generated code).
///
/// Pinned by: `translate::tests::should_carry_the_daemon_s_status_line_when_hover_is_translated`,
/// `translate::tests::should_say_how_the_build_can_confirm_it_below_the_status_when_the_daemon_says_so`,
/// `translate::tests::should_say_the_list_may_be_cut_when_hover_s_counts_are_complete`,
/// `translate::tests::should_say_what_was_not_checked_when_hover_counts_other_files`,
/// `translate::tests::should_say_what_complete_counts_do_not_cover_when_hover_is_translated`
/// and `crates/jfl-composition/tests/daemon.rs::should_carry_the_protocol_s_status_line_when_hover_is_asked_over_lsp`.
#[must_use]
pub fn hover(result: &HoverResult, mode: ReferencesMode, limit: Option<ReferencesLimit>) -> Value {
    let status = result.status.clone().or_else(|| {
        result
            .unresolved
            .as_ref()
            .map(|reasons| format!("unresolved: {reasons}"))
    });
    if result.range.is_none() && result.signature.is_none() && status.is_none() {
        return Value::Null;
    }
    let mut parts: Vec<String> = Vec::new();
    if let Some(signature) = &result.signature {
        parts.push(format!("```java\n{signature}\n```"));
    }
    if let Some(status) = &status {
        parts.push(format!("`{}`", status.replace('`', "'")));
    }
    parts.extend(result.to_confirm.clone());
    if let Some(counts) = &result.references {
        let complete = if counts.complete {
            "complete".to_owned()
        } else {
            incomplete_counts(&counts.reasons, status.as_deref())
        };
        let list = the_list(counts, mode, limit).map_or_else(String::new, |of| format!(" ({of})"));
        parts.push(format!("references: {}{complete}{list}", counted(counts)));
        // What `complete` leaves out stands right below it, or the word would be read as "unused";
        // a line of its own, so that it is not taken for one more reason of the counts.
        parts.extend(counts.not_covered.iter().cloned());
    }
    if let Some(module) = &result.module {
        parts.push(format!("module `{module}`"));
    }
    if let Some(documentation) = &result.documentation {
        parts.push(documentation.clone());
    }
    let mut hover = serde_json::json!({
        "contents": { "kind": "markdown", "value": parts.join("\n\n") },
    });
    if let (Some(r), Some(object)) = (result.range, hover.as_object_mut()) {
        object.insert(
            "range".to_owned(),
            serde_json::to_value(range(r)).unwrap_or(Value::Null),
        );
    }
    hover
}

/// The numbers of the summary: of the candidates that were checked, which are those in the declaration's own file or, once the list was
/// asked for, all; and how many nobody checked. Never that none is proved where none was asked about: an agent takes that for a finding
/// and turns from the list (LSP-23).
///
/// Pinned by: `translate::tests::should_say_what_was_not_checked_when_hover_counts_other_files`.
fn counted(counts: &ReferenceSummary) -> String {
    let unread = counts.unread.unwrap_or(0);
    let unconfirmed = counts.unconfirmed.unwrap_or(0);
    let other = counts
        .possible
        .saturating_sub(unread)
        .saturating_sub(unconfirmed);
    let all = unread == 0;
    let checked = [
        (counts.exact, all, "proved"),
        (unconfirmed, false, "only the build has to confirm"),
        (other, all, "possible"),
    ];
    let checked: Vec<String> = checked
        .into_iter()
        .filter(|&(n, always, _)| n > 0 || always)
        .map(|(n, _, what)| format!("{n} {what}"))
        .collect();
    let checked = checked.join(", ");
    if all {
        return format!("{checked}, ");
    }
    let here = if checked.is_empty() {
        checked
    } else {
        format!("{checked} in this file; ")
    };
    let places = if unread == 1 { "place" } else { "places" };
    format!("{here}{unread} {places} with this name in other files, not checked; ")
}

/// What `textDocument/references` does with the counted ones, where that is news: it checks those that hover did not, and the session's limit may
/// cut its list (LSP-07).
fn the_list(
    counts: &ReferenceSummary,
    mode: ReferencesMode,
    limit: Option<ReferencesLimit>,
) -> Option<String> {
    let unread = counts.unread.is_some_and(|unread| unread > 0);
    let superset = mode == ReferencesMode::Superset;
    let most = limit.filter(|_| superset).and_then(|limit| {
        // Those that wait for the build are sent whole by the default, and count for a limit that the client names.
        let (sent_whole, what) = match limit {
            ReferencesLimit::Default(_) => (counts.unconfirmed.unwrap_or(0), "possible"),
            ReferencesLimit::Named(_) => (0, "others"),
        };
        let left = usize::try_from(counts.possible.saturating_sub(sent_whole)).ok()?;
        (left > limit.get()).then(|| format!("at most {} {what}", limit.get()))
    });
    let list = match (unread, most) {
        (true, None) if superset => "checks them and lists the proved first".to_owned(),
        (true, None) => "checks them and lists the proved".to_owned(),
        (true, Some(most)) => format!("checks them and lists the proved first, then {most}"),
        (false, Some(most)) => format!("lists {most}"),
        (false, None) => return None,
    };
    Some(format!("textDocument/references {list}"))
}

/// How many of the counts' reasons of one sort (lasting, or for now) hover spells out, and the most
/// characters of each: a hover is paid for in tokens on every call.
const COUNTS_REASONS: usize = 3;
const COUNTS_REASON_CHARS: usize = 120;

/// `incomplete` with the counts' reasons, so that an agent knows whether to ask again: those that
/// last first, then those that hold `for now`. When every reason of the `status` line above is
/// of one sort, those are `as above`; were they of both, that would not say which is which, so each is
/// named. With no reason (a daemon of protocol 1.1) it is the
/// bare word.
///
/// Pinned by: `translate::tests::should_tell_a_lasting_reason_from_a_passing_one_when_hover_s_counts_are_incomplete`,
/// `translate::tests::should_count_the_reasons_left_out_when_hover_s_counts_have_many`
/// and `fixtures/lsp/hover-other-languages.jsonl`.
fn incomplete_counts(reasons: &[WireCountsReason], status: Option<&str>) -> String {
    // The status line is text the daemon wrote (`HoverResult::status`). Were its shape another, a
    // reason would only be said twice.
    let said: Vec<&str> = status
        .and_then(|s| s.split_once("(incomplete: "))
        .and_then(|(_, reasons)| reasons.strip_suffix(')'))
        .map(|reasons| reasons.split("; ").collect())
        .unwrap_or_default();
    let words = |passing: bool| {
        let sort = || {
            reasons
                .iter()
                .filter(|r| r.passing == passing)
                .map(|r| r.why.as_str())
        };
        let above = !said.is_empty() && said.iter().all(|why| sort().any(|w| w == *why));
        let new: Vec<&str> = sort().filter(|why| !above || !said.contains(why)).collect();
        let shown = new.iter().take(COUNTS_REASONS).map(|why| {
            match why.char_indices().nth(COUNTS_REASON_CHARS) {
                Some((end, _)) => format!("{}…", why.get(..end).unwrap_or_default()),
                None => (*why).to_owned(),
            }
        });
        let mut words: Vec<String> = above
            .then(|| "as above".to_owned())
            .into_iter()
            .chain(shown)
            .collect();
        let more = new.len().saturating_sub(COUNTS_REASONS);
        if more > 0 {
            words.push(format!("{more} more"));
        }
        (!words.is_empty()).then(|| words.join("; "))
    };
    match (words(false), words(true)) {
        (None, None) => "incomplete".to_owned(),
        (Some(lasting), None) => format!("incomplete: {lasting}"),
        (None, Some(passing)) => format!("incomplete for now: {passing}"),
        (Some(lasting), Some(passing)) => format!("incomplete: {lasting}; for now: {passing}"),
    }
}

/// `textDocument/documentSymbol`'s flat result for a client without hierarchical support:
/// `SymbolInformation[]` in source order, each with its declaration's whole range as location
/// (LSP 3.17: "the range ... including things like comments") and its enclosing declaration's
/// name as container.
///
/// Pinned by: `fixtures/lsp/document-symbol-flat.jsonl`.
#[must_use]
pub fn document_symbols_flat(result: &DocumentSymbolsResult, echo: &Echo<'_>) -> Value {
    Value::Array(
        result
            .symbols
            .iter()
            .map(|s| {
                let at = WireLocation {
                    uri: result.uri.clone(),
                    range: s.range,
                };
                let mut info = serde_json::json!({
                    "name": s.name,
                    "kind": symbol_kind(s.kind),
                    "location": location(&at, echo),
                });
                let container = s
                    .parent
                    .and_then(|p| usize::try_from(p).ok())
                    .and_then(|p| result.symbols.get(p))
                    .map(|p| Value::String(p.name.clone()));
                if let (Some(container), Some(object)) = (container, info.as_object_mut()) {
                    object.insert("containerName".to_owned(), container);
                }
                info
            })
            .collect(),
    )
}

/// LSP 3.17's `SymbolKind` number for a declaration's kind: records as classes and annotation
/// types as interfaces (jdtls' choice; LSP has neither), enum constants as enum members, record
/// components as fields, annotation elements as methods.
#[must_use]
pub const fn symbol_kind(kind: SymbolKind) -> u32 {
    match kind {
        SymbolKind::Class | SymbolKind::Record => 5,
        SymbolKind::Method | SymbolKind::AnnotationElement => 6,
        SymbolKind::Field | SymbolKind::RecordComponent => 8,
        SymbolKind::Constructor => 9,
        SymbolKind::Enum => 10,
        SymbolKind::Interface | SymbolKind::Annotation => 11,
        SymbolKind::EnumConstant => 22,
        SymbolKind::Other => 13,
    }
}

/// `textDocument/documentSymbol`'s result: LSP's hierarchical `DocumentSymbol[]`, each
/// declaration under the one around it, in source order.
///
/// Pinned by: `translate::tests::should_nest_each_symbol_under_its_parent_when_document_symbols_are_translated`
/// and `fixtures/lsp/document-symbol.jsonl`.
#[must_use]
pub fn document_symbols(result: &DocumentSymbolsResult) -> Value {
    let node = |s: &messages::WireDocumentSymbol| {
        serde_json::json!({
            "name": s.name,
            "detail": s.detail,
            "kind": symbol_kind(s.kind),
            "range": range(s.range),
            "selectionRange": range(s.selection_range),
            "children": [],
        })
    };
    let mut nodes: Vec<Value> = result.symbols.iter().map(node).collect();
    let mut roots: Vec<usize> = Vec::new();
    // A parent is always earlier: children are attached from the last, then their parents.
    let parents: Vec<Option<usize>> = result
        .symbols
        .iter()
        .enumerate()
        .map(|(i, s)| {
            s.parent
                .and_then(|p| usize::try_from(p).ok())
                .filter(|&p| p < i)
        })
        .collect();
    for i in (0..nodes.len()).rev() {
        match parents.get(i).copied().flatten() {
            Some(p) => {
                let child = nodes.get_mut(i).map(Value::take).unwrap_or(Value::Null);
                if let Some(children) = nodes
                    .get_mut(p)
                    .and_then(|n| n.get_mut("children"))
                    .and_then(Value::as_array_mut)
                {
                    children.insert(0, child);
                }
            }
            None => roots.push(i),
        }
    }
    roots.reverse();
    Value::Array(
        roots
            .into_iter()
            .filter_map(|i| nodes.get_mut(i).map(Value::take))
            .collect(),
    )
}

/// The simple name a `SymbolId`'s text stands for, and what holds it: the enclosing type, or the package of a
/// top-level type. The text itself when it is none.
#[must_use]
pub fn symbol_name(symbol: &str) -> (String, Option<String>) {
    let Ok(id) = SymbolId::parse(symbol) else {
        return (symbol.to_owned(), None);
    };
    let types: Vec<&str> = id.types().collect();
    if let Some(member) = id.member() {
        return (member.name().to_owned(), Some(types.join(".")));
    }
    let package: Vec<&str> = id.package().collect();
    let (last, outer) = types.split_last().unwrap_or((&"", &[]));
    let container = if outer.is_empty() {
        (!package.is_empty()).then(|| package.join("."))
    } else {
        Some(outer.join("."))
    };
    ((*last).to_owned(), container)
}

/// `workspace/symbol`'s result: LSP's `SymbolInformation[]`, each with its simple name, kind,
/// location (its URI echoed) and container (the enclosing type, or the package of a top-level
/// type), best match first as the daemon ranked them.
///
/// Pinned by: `translate::tests::should_name_and_contain_each_symbol_when_workspace_symbols_are_translated`
/// and `fixtures/lsp/workspace-symbol.jsonl`.
#[must_use]
pub fn workspace_symbols(result: &SymbolsResult, echo: &Echo<'_>) -> Value {
    Value::Array(
        result
            .symbols
            .iter()
            .map(|s| {
                let (name, container) = symbol_name(&s.symbol);
                let mut info = serde_json::json!({
                    "name": name,
                    "kind": symbol_kind(s.kind),
                    "location": location(&s.location, echo),
                });
                if let (Some(container), Some(object)) = (container, info.as_object_mut()) {
                    object.insert("containerName".to_owned(), Value::String(container));
                }
                info
            })
            .collect(),
    )
}

/// The worktree a session's `workspace/symbol` searches: `initialize`'s `rootUri`, else its first
/// workspace folder (LSP 3.17); `None` when it names neither as a `file:` URI.
///
/// Pinned by: `translate::tests::should_take_the_root_uri_then_the_first_folder_when_a_session_names_its_workspace`.
#[must_use]
pub fn workspace_root(initialize: &Value) -> Option<DocumentUri> {
    let root = initialize.get("rootUri").and_then(Value::as_str);
    let folder = initialize
        .pointer("/workspaceFolders/0/uri")
        .and_then(Value::as_str);
    root.into_iter()
        .chain(folder)
        .find_map(|text| DocumentUri::parse(text).ok())
}

/// The encoding a session uses, from `initialize`'s params: `utf-8` when the client offers it in
/// `capabilities.general.positionEncodings`, `utf-16` otherwise (plan §2.3; `jfl-domain`'s
/// [`PositionEncoding::negotiate`]). Params of any shape are read: what is not an offer is none.
///
/// Pinned by: `translate::tests::should_pick_utf8_only_when_the_client_offers_it` and
/// `fixtures/lsp/position-encoding-utf8.jsonl`.
#[must_use]
pub fn negotiate(initialize: &Value) -> PositionEncoding {
    let offered = initialize
        .pointer("/capabilities/general/positionEncodings")
        .and_then(Value::as_array)
        .map(|names| names.iter().filter_map(Value::as_str).collect::<Vec<_>>())
        .unwrap_or_default();
    PositionEncoding::negotiate(offered)
}

/// Whether the client takes pushed diagnostics: its `initialize` declares
/// `textDocument.publishDiagnostics` (LSP 3.17's `PublishDiagnosticsClientCapabilities`). A client
/// that declares nothing gets none, so a session that never asked for diagnostics is sent no
/// notification it did not expect (LSP-04's decision; Claude Code's capabilities are E0's to
/// confirm, plan §9.2).
///
/// Pinned by: `translate::tests::should_want_diagnostics_only_when_the_client_declares_them`.
#[must_use]
pub fn wants_diagnostics(initialize: &Value) -> bool {
    initialize
        .pointer("/capabilities/textDocument/publishDiagnostics")
        .is_some_and(Value::is_object)
}

/// `textDocument/publishDiagnostics`'s params for the daemon's publication: the URI as the
/// client opened it ([`Echo`]), the version as the daemon tagged it (none for the disk's
/// content), and each diagnostic with its range as computed (the daemon counts columns in the
/// negotiated encoding, on the very text it compiled).
///
/// Pinned by: `translate::tests::should_carry_the_version_and_ranges_when_diagnostics_are_published`.
#[must_use]
pub fn publish_diagnostics(
    published: &messages::PublishDiagnosticsParams,
    echo: &Echo<'_>,
) -> PublishDiagnosticsParams {
    let diagnostics = published.diagnostics.iter().map(diagnostic).collect();
    PublishDiagnosticsParams::new(
        Uri(echo.text(&published.uri).to_owned()),
        published.version,
        diagnostics,
    )
}

/// `textDocument/publishDiagnostics`'s params that clear `uri`'s diagnostics (a close, plan
/// §3.2): the URI as the client sent it, no version, no diagnostic.
///
/// Pinned by: `translate::tests::should_carry_the_version_and_ranges_when_diagnostics_are_published`.
#[must_use]
pub fn cleared(uri: &DocumentUri) -> PublishDiagnosticsParams {
    PublishDiagnosticsParams::new(Uri(uri.as_str().to_owned()), None, Vec::new())
}

fn diagnostic(d: &WireDiagnostic) -> Diagnostic {
    let severity = match d.severity {
        Severity::Error => DiagnosticSeverity::Error,
        Severity::Warning => DiagnosticSeverity::Warning,
        Severity::Information => DiagnosticSeverity::Information,
        Severity::Hint | Severity::Other => DiagnosticSeverity::Hint,
    };
    let source = match d.source {
        DiagnosticSource::Syntax => "jfl syntax",
        DiagnosticSource::Javac => "javac",
        DiagnosticSource::Other => "jfl",
    };
    Diagnostic {
        range: range(d.range),
        severity: Some(severity),
        code: d.code.clone().map(Code::String),
        source: Some(source.to_owned()),
        message: d.message.clone().into(),
        ..Diagnostic::default()
    }
}

/// What the server can do, as `initialize` answers it: capabilities only for what exists (the
/// negotiated encoding, open and close with incremental changes, definition, references, hover,
/// document symbols, implementation, and workspace symbols when `workspace_symbols`: a session
/// that named a root to search), and the server's name and version.
///
/// Pinned by: `fixtures/lsp/lifecycle-shutdown-exit.jsonl` (no root) and
/// `fixtures/lsp/workspace-symbol.jsonl` (a root).
#[must_use]
pub fn initialize_result(
    encoding: PositionEncoding,
    version: &str,
    workspace_symbols: bool,
) -> Value {
    let mut result = serde_json::json!({
        "capabilities": {
            "positionEncoding": encoding.lsp_name(),
            "textDocumentSync": { "openClose": true, "change": 2 },
            "definitionProvider": true,
            "referencesProvider": true,
            "hoverProvider": true,
            "documentSymbolProvider": true,
            "implementationProvider": true,
        },
        "serverInfo": { "name": "jfl", "version": version },
    });
    if workspace_symbols
        && let Some(capabilities) = result
            .get_mut("capabilities")
            .and_then(Value::as_object_mut)
    {
        capabilities.insert("workspaceSymbolProvider".to_owned(), Value::Bool(true));
    }
    result
}

/// Whether the client takes `textDocument/documentSymbol`'s hierarchical `DocumentSymbol[]`
/// (`capabilities.textDocument.documentSymbol.hierarchicalDocumentSymbolSupport`, LSP 3.17); a
/// client that does not say so is sent the flat `SymbolInformation[]`.
///
/// Pinned by: `fixtures/lsp/document-symbol.jsonl` (declared) and
/// `fixtures/lsp/document-symbol-flat.jsonl` (not).
#[must_use]
pub fn wants_hierarchical_symbols(initialize: &Value) -> bool {
    initialize
        .pointer("/capabilities/textDocument/documentSymbol/hierarchicalDocumentSymbolSupport")
        .and_then(Value::as_bool)
        .unwrap_or(false)
}

/// `textDocument/didOpen`'s document: its URI as sent, its version and text.
#[must_use]
pub fn did_open(params: Value) -> Option<(DocumentUri, i32, String)> {
    let params = serde_json::from_value::<DidOpenTextDocumentParams>(params).ok()?;
    let item = params.text_document;
    Some((
        DocumentUri::parse(&item.uri.0).ok()?,
        item.version,
        item.text,
    ))
}

/// `textDocument/didChange`'s document, its new version and its changes, in order.
#[must_use]
pub fn did_change(
    params: Value,
) -> Option<(DocumentUri, i32, Vec<TextDocumentContentChangeEvent>)> {
    let params = serde_json::from_value::<DidChangeTextDocumentParams>(params).ok()?;
    let uri = DocumentUri::parse(&params.text_document.text_document_identifier.uri.0).ok()?;
    Some((uri, params.text_document.version, params.content_changes))
}

/// `textDocument/didClose`'s document.
#[must_use]
pub fn did_close(params: Value) -> Option<DocumentUri> {
    let params = serde_json::from_value::<DidCloseTextDocumentParams>(params).ok()?;
    DocumentUri::parse(&params.text_document.uri.0).ok()
}

/// `textDocument/references`' document, position and `context.includeDeclaration` (`false`
/// when absent).
#[must_use]
pub fn reference_position(params: Value) -> Option<(DocumentUri, Position, bool)> {
    let include = params
        .pointer("/context/includeDeclaration")
        .and_then(Value::as_bool)
        .unwrap_or(false);
    let (uri, position) = text_document_position(params)?;
    Some((uri, position, include))
}

/// A request's `textDocument` alone (`textDocument/documentSymbol`).
#[must_use]
pub fn text_document(params: &Value) -> Option<DocumentUri> {
    let text = params
        .pointer("/textDocument/uri")
        .and_then(Value::as_str)?;
    DocumentUri::parse(text).ok()
}

/// `workspace/symbol`'s query (`""` when absent: every symbol, up to the daemon's cap).
#[must_use]
pub fn symbol_query(params: &Value) -> Option<String> {
    match params.get("query") {
        None | Some(Value::Null) => Some(String::new()),
        Some(Value::String(q)) => Some(q.clone()),
        Some(_) => None,
    }
}

/// A position request's document and position (`textDocument/definition` and the others).
#[must_use]
pub fn text_document_position(params: Value) -> Option<(DocumentUri, Position)> {
    let params = serde_json::from_value::<TextDocumentPositionParams>(params).ok()?;
    let uri = DocumentUri::parse(&params.text_document.uri.0).ok()?;
    Some((uri, params.position))
}

/// The byte offset of an LSP position: a column past the end of its line is the line's end
/// (LSP 3.17, `jfl-domain`'s [`LineIndex::clamp`]); a line past the end of the text, or a column
/// inside a character, is still refused.
///
/// Pinned by: `translate::tests::should_clamp_the_column_when_it_is_past_the_line_end`.
pub fn offset(
    index: &LineIndex,
    position: Position,
    encoding: PositionEncoding,
) -> Result<ByteOffset, PositionError> {
    let at = index.clamp(
        jfl_domain::Position::new(position.line, position.character),
        encoding,
    )?;
    index.offset(at, encoding)
}

#[cfg(test)]
mod tests {
    use super::*;
    use gen_lsp_types::TextDocumentIdentifier;

    fn doc(text: &str) -> DocumentUri {
        DocumentUri::parse(text).unwrap()
    }

    fn wire(uri: &str, line: u32) -> WireLocation {
        let at = jfl_domain::Position::new(line, 0);
        WireLocation {
            uri: DocumentUri::from(FileUri::parse(uri).unwrap()),
            range: WireRange(jfl_domain::Range::new(at, at).unwrap()),
        }
    }

    /// The limit a client names.
    fn named(limit: usize) -> Option<ReferencesLimit> {
        NonZeroUsize::new(limit).map(ReferencesLimit::Named)
    }

    #[test]
    fn should_pick_utf8_only_when_the_client_offers_it() {
        // given
        let offers = [
            serde_json::json!({"capabilities": {"general": {"positionEncodings": ["utf-16", "utf-8"]}}}),
            serde_json::json!({"capabilities": {"general": {"positionEncodings": ["utf-32", "utf-16"]}}}),
            serde_json::json!({"capabilities": {}}),
            serde_json::json!({"capabilities": {"general": {"positionEncodings": "utf-8"}}}),
            Value::Null,
        ];

        // when
        let picked: Vec<PositionEncoding> = offers.iter().map(negotiate).collect();

        // then
        assert_eq!(
            picked,
            [
                PositionEncoding::Utf8,
                PositionEncoding::Utf16,
                PositionEncoding::Utf16,
                PositionEncoding::Utf16,
                PositionEncoding::Utf16,
            ]
        );
    }

    #[test]
    fn should_keep_the_uri_text_when_params_are_translated() {
        // given
        let params = TextDocumentPositionParams::new(
            TextDocumentIdentifier::new(Uri("file:///w/a+b/c@d/A.java".to_owned())),
            Position::new(3, 7),
        );

        // when
        let got = position_params(&params, PositionEncoding::Utf16).unwrap();

        // then
        assert_eq!(got.uri.as_str(), "file:///w/a+b/c@d/A.java");
        assert_eq!(got.uri.file(), doc("file:///w/a%2Bb/c%40d/A.java").file());
        assert_eq!((got.line, got.col), (3, 7));
        assert_eq!(got.position_encoding, PositionEncoding::Utf16);
    }

    #[test]
    fn should_refuse_params_when_the_uri_is_not_a_file_uri() {
        // given
        let params = TextDocumentPositionParams::new(
            TextDocumentIdentifier::new(Uri("https://example.com/A.java".to_owned())),
            Position::new(0, 0),
        );

        // when
        let got = position_params(&params, PositionEncoding::Utf16);

        // then
        assert!(got.is_err());
    }

    #[test]
    fn should_echo_the_client_spelling_when_it_named_the_file() {
        // given
        let named = doc("file:///w/a+b/A.java");
        let mut book = UriBook::default();
        book.open(&doc("file:///w/a%2bb/B.java"));
        let echo = Echo {
            named: Some(&named),
            opened: Some(&book),
        };

        // when
        let texts: Vec<String> = [
            "file:///w/a%2Bb/A.java",
            "file:///w/a+b/B.java",
            "file:///w/a+b/C.java",
        ]
        .iter()
        .map(|uri| location(&wire(uri, 0), &echo).uri.0)
        .collect();

        // then
        assert_eq!(
            texts,
            [
                "file:///w/a+b/A.java",
                "file:///w/a%2bb/B.java",
                "file:///w/a%2Bb/C.java"
            ]
        );
    }

    #[test]
    fn should_forget_a_spelling_when_the_document_is_closed() {
        // given
        let mut book = UriBook::default();
        book.open(&doc("file:///w/a+b/B.java"));

        // when
        book.close(doc("file:///w/a%2Bb/B.java").file());

        // then
        assert_eq!(book.spelling(doc("file:///w/a+b/B.java").file()), None);
    }

    #[test]
    fn should_put_exact_hits_first_when_an_envelope_is_translated() {
        // given
        let json = r#"{"schema_version":{"major":1,"minor":0},"position_encoding":"utf-16","query":null,"view":{"worktree":"file:///w","head":null,"generation":1},"target":null,"exact":[{"uri":"file:///w/E.java","range":[5,0,5,3]}],"possible":[{"uri":"file:///w/P.java","range":[1,2,1,4],"reason":"name_and_arity","why":"name and arity"}],"complete":false,"incomplete_because":["index_loading"],"freshness":{"synced_at":null,"pending_events":0}}"#;
        let envelope: WireEnvelope = serde_json::from_str(json).unwrap();

        // when
        let got = locations(&envelope, &Echo::default());

        // then
        let uris: Vec<&str> = got.iter().map(|l| l.uri.0.as_str()).collect();
        assert_eq!(uris, ["file:///w/E.java", "file:///w/P.java"]);
        assert_eq!(
            got[1].range,
            Range::new(Position::new(1, 2), Position::new(1, 4))
        );
    }

    #[test]
    fn should_send_the_proved_or_the_likely_and_nothing_else_when_a_definition_is_translated() {
        // given
        let envelope = |target: &str, exact: &str, reason: &str| -> WireEnvelope {
            serde_json::from_str(&format!(
                r#"{{"schema_version":{{"major":1,"minor":0}},"position_encoding":"utf-16","query":null,"view":{{"worktree":"file:///w","head":null,"generation":1}},"target":{target},"exact":[{exact}],"possible":[{{"uri":"file:///w/P.java","range":[1,2,1,4],"reason":"{reason}","why":"w"}}],"complete":false,"incomplete_because":["deadline"],"freshness":{{"synced_at":null,"pending_events":0}}}}"#
            ))
            .unwrap()
        };
        let hit = r#"{"uri":"file:///w/E.java","range":[5,0,5,3]}"#;
        let bound = "overload_not_proved";
        let exact = envelope(r#"{"symbol":"a.E#m()","status":"exact"}"#, hit, bound);
        let overloads = envelope(
            r#"{"symbol":"a.P#m()","status":"ambiguous","overloads":1}"#,
            "",
            bound,
        );
        let likely = envelope("null", "", "name_and_arity");
        let by_name = envelope("null", "", "receiver_type_unknown");

        // when
        let uris = |e: &WireEnvelope| -> Vec<String> {
            definition(e, &Echo::default())
                .into_iter()
                .map(|l| l.uri.0)
                .collect()
        };

        // then: a proof alone, and never the possible candidates of an unproved receiver
        assert_eq!(uris(&exact), ["file:///w/E.java"]);
        assert_eq!(uris(&overloads), ["file:///w/P.java"]);
        assert_eq!(uris(&likely), ["file:///w/P.java"]);
        assert!(uris(&by_name).is_empty());
    }

    #[test]
    fn should_clamp_the_column_when_it_is_past_the_line_end() {
        // given
        let index = LineIndex::new("ab\u{1F600}\ncd").unwrap();

        // when
        let clamped = offset(&index, Position::new(0, 99), PositionEncoding::Utf16);
        let inside = offset(&index, Position::new(0, 3), PositionEncoding::Utf16);
        let past_text = offset(&index, Position::new(5, 0), PositionEncoding::Utf16);

        // then
        assert_eq!(
            clamped,
            index.offset(jfl_domain::Position::new(0, 4), PositionEncoding::Utf16)
        );
        assert_eq!(clamped.map(|o| o.get()), Ok(6));
        assert!(matches!(
            inside,
            Err(PositionError::InsideSurrogatePair { .. })
        ));
        assert!(matches!(past_text, Err(PositionError::LinePastEnd { .. })));
    }
    #[test]
    fn should_want_diagnostics_only_when_the_client_declares_them() {
        // given
        let declared = serde_json::json!({"capabilities": {"textDocument": {"publishDiagnostics": {"versionSupport": true}}}});
        let bare = serde_json::json!({"capabilities": {"textDocument": {}}});
        let none = serde_json::json!({"capabilities": {}});

        // when
        let wanted = [declared, bare, none].map(|p| wants_diagnostics(&p));

        // then
        assert_eq!(wanted, [true, false, false]);
    }

    #[test]
    fn should_carry_the_version_and_ranges_when_diagnostics_are_published() {
        // given
        let sent = DocumentUri::parse("file:///w/a+b/A.java").unwrap();
        let mut book = UriBook::default();
        book.open(&sent);
        let at = |a, b, c, d| {
            WireRange(
                jfl_domain::Range::new(
                    jfl_domain::Position::new(a, b),
                    jfl_domain::Position::new(c, d),
                )
                .unwrap(),
            )
        };
        let published = messages::PublishDiagnosticsParams {
            uri: DocumentUri::parse("file:///w/a%2Bb/A.java").unwrap(),
            version: Some(4),
            seq: 3,
            position_encoding: PositionEncoding::Utf16,
            diagnostics: vec![WireDiagnostic {
                range: at(2, 3, 2, 3),
                severity: Severity::Error,
                source: DiagnosticSource::Syntax,
                code: Some("missing".to_owned()),
                message: "';' expected".to_owned(),
            }],
        };
        let disk = messages::PublishDiagnosticsParams {
            version: None,
            diagnostics: Vec::new(),
            ..published.clone()
        };
        let echo = Echo {
            named: None,
            opened: Some(&book),
        };

        // when
        let with = serde_json::to_value(publish_diagnostics(&published, &echo)).unwrap();
        let without = serde_json::to_value(publish_diagnostics(&disk, &echo)).unwrap();

        // then
        assert_eq!(
            with,
            serde_json::json!({
                "uri": "file:///w/a+b/A.java",
                "version": 4,
                "diagnostics": [{
                    "range": {"start": {"line": 2, "character": 3}, "end": {"line": 2, "character": 3}},
                    "severity": 1,
                    "code": "missing",
                    "source": "jfl syntax",
                    "message": "';' expected"
                }]
            })
        );
        assert_eq!(
            without,
            serde_json::json!({"uri": "file:///w/a+b/A.java", "diagnostics": []})
        );
        assert_eq!(
            serde_json::to_value(cleared(&sent)).unwrap(),
            serde_json::json!({"uri": "file:///w/a+b/A.java", "diagnostics": []})
        );
    }

    const VIEW: &str = r#""view":{"worktree":"file:///w","head":null,"generation":1}"#;

    #[test]
    fn should_read_the_references_mode_when_the_client_names_one() {
        // given
        let named =
            |mode: Value| serde_json::json!({"initializationOptions": {"referencesMode": mode}});
        let asked = [
            named(Value::from("exact")),
            named(Value::from("superset")),
            named(Value::from("everything")),
            named(Value::from(3)),
            serde_json::json!({"capabilities": {}}),
        ];

        // when
        let modes: Vec<ReferencesMode> = asked.iter().map(references_mode).collect();

        // then: a mode the client names wins; anything else is the one default
        assert_eq!(
            modes,
            [
                ReferencesMode::Exact,
                ReferencesMode::Superset,
                DEFAULT_REFERENCES_MODE,
                DEFAULT_REFERENCES_MODE,
                DEFAULT_REFERENCES_MODE,
            ]
        );
    }

    #[test]
    fn should_send_possible_hits_only_in_superset_mode_when_references_are_translated() {
        // given
        let json = format!(
            r#"{{"schema_version":{{"major":1,"minor":0}},"position_encoding":"utf-16","query":null,{VIEW},"target":{{"symbol":"a.E#m()","status":"exact"}},"exact":[{{"uri":"file:///w/E.java","range":[5,0,5,3]}}],"possible":[{{"uri":"file:///w/P.java","range":[1,2,1,4],"reason":"receiver_unresolved","why":"receiver not resolved"}}],"complete":false,"incomplete_because":["deadline"],"freshness":{{"synced_at":null,"pending_events":0}}}}"#
        );
        let envelope: WireEnvelope = serde_json::from_str(&json).unwrap();

        // when
        let uris = |mode| -> Vec<String> {
            references(&envelope, mode, None, &Echo::default())
                .locations
                .into_iter()
                .map(|l| l.uri.0)
                .collect()
        };

        // then
        assert_eq!(uris(ReferencesMode::Exact), ["file:///w/E.java"]);
        assert_eq!(
            uris(ReferencesMode::Superset),
            ["file:///w/E.java", "file:///w/P.java"]
        );
    }

    #[test]
    fn should_carry_the_daemon_s_status_line_when_hover_is_translated() {
        // given
        let json = format!(
            r#"{{"schema_version":{{"major":1,"minor":0}},"position_encoding":"utf-16",{VIEW},"range":[40,16,40,22],"target":{{"symbol":"a.B#charge(Money)","status":"exact"}},"signature":"public Receipt charge(Money amount)","documentation":"Charges.","module":":payments","references":{{"exact":12,"possible":3,"complete":false}},"unresolved":null,"status":"exact (incomplete: module :payments not indexed)"}}"#
        );
        let found: HoverResult = serde_json::from_str(&json).unwrap();
        let nothing = HoverResult {
            range: None,
            target: None,
            signature: None,
            documentation: None,
            module: None,
            references: None,
            unresolved: None,
            status: None,
            ..found.clone()
        };

        // when
        let got = hover(&found, ReferencesMode::Superset, None);
        let under_limit = hover(&found, ReferencesMode::Superset, named(3));
        let over_limit = hover(&found, ReferencesMode::Superset, named(2));
        let exact_mode = hover(&found, ReferencesMode::Exact, named(2));

        // then
        assert_eq!(
            got,
            serde_json::json!({
                "contents": {"kind": "markdown", "value": "```java\npublic Receipt charge(Money amount)\n```\n\n`exact (incomplete: module :payments not indexed)`\n\nreferences: 12 proved, 3 possible, incomplete\n\nmodule `:payments`\n\nCharges."},
                "range": {"start": {"line": 40, "character": 16}, "end": {"line": 40, "character": 22}},
            })
        );
        assert_eq!(under_limit, got);
        // exact mode sends no `possible`: no limit can cut them
        assert_eq!(exact_mode, got);
        assert!(
            over_limit.pointer("/contents/value").and_then(Value::as_str).is_some_and(|v| v
                .contains("references: 12 proved, 3 possible, incomplete (textDocument/references lists at most 2 others)"))
        );
        assert_eq!(hover(&nothing, ReferencesMode::Superset, None), Value::Null);
    }

    #[test]
    fn should_say_how_the_build_can_confirm_it_below_the_status_when_the_daemon_says_so() {
        // given
        let json = format!(
            r#"{{"schema_version":{{"major":1,"minor":0}},"position_encoding":"utf-16",{VIEW},"range":[40,16,40,22],"target":null,"signature":"class T","documentation":"A type.","module":null,"references":null,"unresolved":null,"status":"likely","to_confirm":"The build can confirm it: run `x`."}}"#
        );
        let found: HoverResult = serde_json::from_str(&json).unwrap();

        // when
        let got = hover(&found, ReferencesMode::Superset, None);

        // then
        let text = got.pointer("/contents/value").and_then(Value::as_str);
        let expected =
            "```java\nclass T\n```\n\n`likely`\n\nThe build can confirm it: run `x`.\n\nA type.";
        assert_eq!(text, Some(expected));
    }

    /// The counts line of a hover whose status line is `status` and whose counts have `reasons`
    /// (each with whether it passes).
    fn counts_line(status: &str, reasons: &[(&str, bool)]) -> String {
        let reasons: Vec<Value> = reasons
            .iter()
            .map(|(why, passing)| serde_json::json!({"why": why, "passing": passing}))
            .collect();
        let json = format!(
            r#"{{"schema_version":{{"major":1,"minor":0}},"position_encoding":"utf-16",{VIEW},"range":[40,16,40,22],"target":{{"symbol":"a.B#charge(Money)","status":"exact"}},"signature":null,"documentation":null,"module":null,"references":{{"exact":12,"possible":3,"complete":false,"reasons":{}}},"unresolved":null,"status":"{status}"}}"#,
            Value::from(reasons)
        );
        let found: HoverResult = serde_json::from_str(&json).unwrap();
        hover(&found, ReferencesMode::Superset, None)
            .pointer("/contents/value")
            .and_then(Value::as_str)
            .and_then(|text| text.split_once("references: 12 proved, 3 possible, "))
            .map(|(_, line)| line.to_owned())
            .unwrap()
    }

    #[test]
    fn should_tell_a_lasting_reason_from_a_passing_one_when_hover_s_counts_are_incomplete() {
        // given
        const KOTLIN: (&str, bool) = ("154 files in other languages not indexed", false);
        const PARTLY: (&str, bool) = ("module : partly indexed (10 of 900 files)", true);
        const LATE: (&str, bool) = ("deadline", true);
        const OVER: (&str, bool) = ("5000 paths can change with no event", false);
        let both = "exact (incomplete: 5000 paths can change with no event; module : partly indexed (10 of 900 files))";
        let indexing = "exact (incomplete: module : partly indexed (10 of 900 files))";

        // when
        let lines = [
            counts_line("exact", &[KOTLIN]),
            counts_line("exact", &[LATE]),
            counts_line("exact", &[KOTLIN, LATE]),
            counts_line(indexing, &[PARTLY]),
            counts_line(indexing, &[PARTLY, KOTLIN]),
            counts_line(indexing, &[PARTLY, LATE]),
            counts_line(
                "exact (incomplete: 154 files in other languages not indexed)",
                &[KOTLIN],
            ),
            counts_line(
                "exact (incomplete: 1154 files in other languages not indexed)",
                &[KOTLIN],
            ),
            counts_line(both, &[OVER, PARTLY]),
            counts_line(both, &[OVER, PARTLY, KOTLIN]),
            counts_line("exact", &[]),
        ];

        // then: what the status line gives is not said twice, unless its reasons are of both sorts
        assert_eq!(
            lines,
            [
                "incomplete: 154 files in other languages not indexed",
                "incomplete for now: deadline",
                "incomplete: 154 files in other languages not indexed; for now: deadline",
                "incomplete for now: as above",
                "incomplete: 154 files in other languages not indexed; for now: as above",
                "incomplete for now: as above; deadline",
                "incomplete: as above",
                "incomplete: 154 files in other languages not indexed",
                "incomplete: 5000 paths can change with no event; for now: module : partly indexed (10 of 900 files)",
                "incomplete: 5000 paths can change with no event; 154 files in other languages not indexed; for now: module : partly indexed (10 of 900 files)",
                "incomplete",
            ]
        );
    }

    #[test]
    fn should_say_what_complete_counts_do_not_cover_when_hover_is_translated() {
        // given: a declaration nothing in the view uses, and generated code beside it
        let json = format!(
            r#"{{"schema_version":{{"major":1,"minor":0}},"position_encoding":"utf-16",{VIEW},"range":[40,16,40,22],"target":null,"signature":null,"documentation":null,"module":null,"references":{{"exact":0,"possible":0,"complete":true,"not_covered":["generated code is not searched"]}},"unresolved":null,"status":"exact"}}"#
        );
        let found: HoverResult = serde_json::from_str(&json).unwrap();

        // when
        let shown = hover(&found, ReferencesMode::Superset, None);

        // then
        assert_eq!(
            shown.pointer("/contents/value").and_then(Value::as_str),
            Some(
                "`exact`\n\nreferences: 0 proved, 0 possible, complete\n\ngenerated code is not searched"
            )
        );
    }

    #[test]
    fn should_say_what_was_not_checked_when_hover_counts_other_files() {
        // given: exact, possible, unread and unconfirmed
        let line = |[exact, possible, unread, unconfirmed]: [u32; 4], mode, limit| {
            let json = format!(
                r#"{{"schema_version":{{"major":1,"minor":0}},"position_encoding":"utf-16",{VIEW},"range":[40,16,40,22],"target":null,"signature":null,"documentation":null,"module":null,"references":{{"exact":{exact},"possible":{possible},"unread":{unread},"unconfirmed":{unconfirmed},"complete":true}},"unresolved":null,"status":"exact"}}"#
            );
            let found: HoverResult = serde_json::from_str(&json).unwrap();
            let shown = hover(&found, mode, limit);
            let text = shown.pointer("/contents/value").and_then(Value::as_str);
            let line = text.and_then(|text| text.split_once("references: "));
            line.map(|(_, line)| line.to_owned()).unwrap()
        };
        let superset = ReferencesMode::Superset;
        let by_default = DEFAULT_REFERENCES_LIMIT;

        // when
        let nothing_here = line([0, 393, 393, 0], superset, by_default);
        let some_here = line([3, 5, 1, 1], superset, by_default);
        let exact_mode = line([3, 60, 60, 0], ReferencesMode::Exact, by_default);
        let listed = line([259, 60, 0, 12], superset, by_default);
        let cut = line([259, 63, 0, 12], superset, by_default);
        let named_limit = line([259, 60, 0, 12], superset, named(50));

        // then: "0 proved" is said only where all were checked
        assert_eq!(
            nothing_here,
            "393 places with this name in other files, not checked; complete (textDocument/references checks them and lists the proved first, then at most 50 possible)"
        );
        assert_eq!(
            some_here,
            "3 proved, 1 only the build has to confirm, 3 possible in this file; 1 place with this name in other files, not checked; complete (textDocument/references checks them and lists the proved first)"
        );
        assert_eq!(
            exact_mode,
            "3 proved in this file; 60 places with this name in other files, not checked; complete (textDocument/references checks them and lists the proved)"
        );
        assert_eq!(
            listed,
            "259 proved, 12 only the build has to confirm, 48 possible, complete"
        );
        assert_eq!(
            cut,
            "259 proved, 12 only the build has to confirm, 51 possible, complete (textDocument/references lists at most 50 possible)"
        );
        assert_eq!(
            named_limit,
            "259 proved, 12 only the build has to confirm, 48 possible, complete (textDocument/references lists at most 50 others)"
        );
    }

    #[test]
    fn should_count_the_reasons_left_out_when_hover_s_counts_have_many() {
        // given: more reasons than hover spells out, and one longer than it shows
        let long = "é".repeat(200);
        let many = [
            ("a", false),
            ("b", false),
            ("c", false),
            ("d", false),
            ("e", false),
        ];

        // when
        let many = counts_line("exact", &many);
        let cut = counts_line("exact", &[(&long, false)]);

        // then
        assert_eq!(many, "incomplete: a; b; c; 2 more");
        assert_eq!(cut, format!("incomplete: {}…", "é".repeat(120)));
    }

    #[test]
    fn should_say_the_list_may_be_cut_when_hover_s_counts_are_complete() {
        // given: a complete answer with one `possible` site more than the default limit
        let json = format!(
            r#"{{"schema_version":{{"major":1,"minor":0}},"position_encoding":"utf-16",{VIEW},"range":[40,16,40,22],"target":{{"symbol":"a.B#charge(Money)","status":"exact"}},"signature":null,"documentation":null,"module":null,"references":{{"exact":12,"possible":51,"complete":true}},"unresolved":null,"status":"exact"}}"#
        );
        let found: HoverResult = serde_json::from_str(&json).unwrap();
        let text = |limit| {
            hover(&found, ReferencesMode::Superset, limit)
                .pointer("/contents/value")
                .and_then(Value::as_str)
                .map(str::to_owned)
        };

        // when
        let by_default = text(DEFAULT_REFERENCES_LIMIT);
        let unlimited = text(None);

        // then: `complete` is said of the counts, and the cut of the list, never one for the other
        assert_eq!(
            by_default.as_deref(),
            Some(
                "`exact`\n\nreferences: 12 proved, 51 possible, complete (textDocument/references lists at most 50 possible)"
            )
        );
        assert_eq!(
            unlimited.as_deref(),
            Some("`exact`\n\nreferences: 12 proved, 51 possible, complete")
        );
    }

    #[test]
    fn should_read_the_references_limit_when_the_client_names_a_whole_number() {
        // given
        let named_as =
            |limit: Value| serde_json::json!({"initializationOptions": {"referencesLimit": limit}});
        let asked = [
            named_as(Value::from(7)),
            named_as(Value::from(1)),
            named_as(Value::from(0)),
            named_as(Value::from(-3)),
            named_as(Value::from(2.5)),
            named_as(Value::from("50")),
            named_as(Value::from(7.0)),
            serde_json::from_str(
                r#"{"initializationOptions": {"referencesLimit": 18446744073709551616}}"#,
            )
            .unwrap(),
            serde_json::json!({"initializationOptions": {"referencesMode": "superset"}}),
            serde_json::json!({}),
        ];

        // when
        let limits: Vec<Option<usize>> = asked
            .iter()
            .map(|params| references_limit(params).map(ReferencesLimit::get))
            .collect();

        // then: `0` alone lifts the limit; an invalid or absent one is the default
        let default = DEFAULT_REFERENCES_LIMIT.map(ReferencesLimit::get);
        assert_eq!(default, Some(50));
        assert_eq!(
            limits,
            [
                Some(7),
                Some(1),
                None,
                default,
                default,
                default,
                default,
                default,
                default,
                default
            ]
        );
    }

    #[test]
    fn should_send_the_nearest_possible_hits_first_and_cut_only_them_when_a_limit_is_set() {
        // given: the envelope's order is by URI; the ranks say how near each file is
        let hit = |uri: &str, proximity: Option<&str>| {
            let mut hit = serde_json::json!({"uri": uri, "range": [1, 2, 1, 4], "reason": "name_and_arity", "why": "matched by name"});
            if let (Some(p), Some(o)) = (proximity, hit.as_object_mut()) {
                o.insert("proximity".into(), Value::from(p));
            }
            hit
        };
        let possible = Value::Array(vec![
            hit("file:///w/a/A.java", Some("elsewhere")),
            hit("file:///w/b/B.java", Some("imports_declaring_type")),
            hit("file:///w/c/C.java", None),
            hit("file:///w/n/Door.java", Some("same_file")),
            hit("file:///w/n/P.java", Some("same_package")),
            hit("file:///w/n/Q.java", Some("same_package")),
            hit("file:///w/z/Z.java", Some("next_door")),
        ]);
        let json = format!(
            r#"{{"schema_version":{{"major":1,"minor":0}},"position_encoding":"utf-16","query":null,{VIEW},"target":{{"symbol":"a.E#m()","status":"exact"}},"exact":[{{"uri":"file:///w/x/E.java","range":[5,0,5,3]}},{{"uri":"file:///w/y/F.java","range":[5,0,5,3]}}],"possible":{possible},"complete":false,"incomplete_because":["deadline"],"freshness":{{"synced_at":null,"pending_events":0}}}}"#
        );
        let envelope: WireEnvelope = serde_json::from_str(&json).unwrap();
        let uris = |answer: &References| -> Vec<String> {
            answer.locations.iter().map(|l| l.uri.0.clone()).collect()
        };

        // when
        let whole = references(&envelope, ReferencesMode::Superset, None, &Echo::default());
        let cut = references(
            &envelope,
            ReferencesMode::Superset,
            named(3),
            &Echo::default(),
        );
        let roomy = references(
            &envelope,
            ReferencesMode::Superset,
            named(7),
            &Echo::default(),
        );
        let exact = references(&envelope, ReferencesMode::Exact, named(1), &Echo::default());

        // then: exact first and whole; possible by rank, each rank in the envelope's order, an
        // unknown or absent rank last; the limit cuts only possible, and says what it cut
        assert_eq!(
            uris(&whole),
            [
                "file:///w/x/E.java",
                "file:///w/y/F.java",
                "file:///w/n/Door.java",
                "file:///w/n/P.java",
                "file:///w/n/Q.java",
                "file:///w/b/B.java",
                "file:///w/a/A.java",
                "file:///w/c/C.java",
                "file:///w/z/Z.java",
            ]
        );
        assert_eq!(whole.cut, None);
        assert_eq!(
            uris(&cut),
            [
                "file:///w/x/E.java",
                "file:///w/y/F.java",
                "file:///w/n/Door.java",
                "file:///w/n/P.java",
                "file:///w/n/Q.java",
            ]
        );
        assert_eq!(
            cut.cut,
            Some(ReferencesCut {
                exact: 2,
                unconfirmed: [0, 0],
                sent: 3,
                possible: 7
            })
        );
        assert_eq!(roomy.cut, None);
        assert_eq!(roomy.locations, whole.locations);
        assert_eq!(uris(&exact), ["file:///w/x/E.java", "file:///w/y/F.java"]);
        assert_eq!(exact.cut, None);
        assert_eq!(
            references_message(&envelope, cut.cut),
            Some(
                serde_json::json!({"type": 2, "message": "jfl: textDocument/references sent 2 exact and the 3 nearest of 7 possible locations (initializationOptions.referencesLimit)"})
            )
        );
        assert_eq!(references_message(&envelope, None), None);
    }

    #[test]
    fn should_send_a_call_to_generated_code_before_what_only_has_the_name_when_both_are_as_near() {
        // given: by file, in one group a use of the name, then an accessor's call, and a nearer use of the name last
        let hit = |uri: &str, reason: &str, near: &str| serde_json::json!({"uri": uri, "range": [1, 2, 1, 4], "reason": reason, "why": "w", "proximity": near});
        let possible = Value::Array(vec![
            hit(
                "file:///w/a/A.java",
                "receiver_type_unknown",
                "same_package",
            ),
            hit("file:///w/a/B.java", "generated_member", "same_package"),
            hit(
                "file:///w/a/C.java",
                "receiver_type_unknown",
                "same_package",
            ),
            hit("file:///w/a/D.java", "receiver_type_unknown", "same_file"),
        ]);
        let json = format!(
            r#"{{"schema_version":{{"major":1,"minor":0}},"position_encoding":"utf-16","query":null,{VIEW},"target":{{"symbol":"a.E#m","status":"exact"}},"exact":[],"possible":{possible},"complete":false,"incomplete_because":["deadline"],"freshness":{{"synced_at":null,"pending_events":0}}}}"#
        );
        let envelope: WireEnvelope = serde_json::from_str(&json).unwrap();
        // when
        let answer = references(
            &envelope,
            ReferencesMode::Superset,
            named(2),
            &Echo::default(),
        );
        // then: nearness first, then the call, so the limit cuts the uses that only have the name
        let uris: Vec<&str> = answer.locations.iter().map(|l| l.uri.0.as_str()).collect();
        assert_eq!(uris, ["file:///w/a/D.java", "file:///w/a/B.java"]);
    }

    /// A list with one `exact` use, `near` uses that only have the name in the asked file, and after them two that
    /// wait for the build, one elsewhere and one in the package.
    fn waiting_behind(near: usize) -> WireEnvelope {
        let hit = |uri: &str, line: usize, reason: &str, near: &str| serde_json::json!({"uri": uri, "range": [line, 2, line, 4], "reason": reason, "why": "w", "proximity": near});
        let mut possible: Vec<Value> = (0..near)
            .map(|line| {
                hit(
                    "file:///w/a/A.java",
                    line,
                    "receiver_type_unknown",
                    "same_file",
                )
            })
            .collect();
        possible.push(hit(
            "file:///w/y/Far.java",
            1,
            "build_unconfirmed",
            "elsewhere",
        ));
        possible.push(hit(
            "file:///w/z/Z.java",
            1,
            "build_unconfirmed",
            "same_package",
        ));
        let possible = Value::Array(possible);
        let json = format!(
            r#"{{"schema_version":{{"major":1,"minor":0}},"position_encoding":"utf-16","query":null,{VIEW},"target":{{"symbol":"a.E#m","status":"exact"}},"exact":[{{"uri":"file:///w/x/E.java","range":[5,0,5,3]}}],"possible":{possible},"complete":true,"incomplete_because":[],"freshness":{{"synced_at":null,"pending_events":0}}}}"#
        );
        serde_json::from_str(&json).unwrap()
    }

    #[test]
    fn should_send_whole_and_first_what_waits_for_the_build_when_the_limit_is_the_default() {
        // given: more nearer uses that only have the name than the default sends
        let envelope = waiting_behind(60);
        let few = waiting_behind(50);
        // when
        let [sent, all] = [&envelope, &few].map(|envelope| {
            let limit = references_limit(&Value::Null);
            references(envelope, ReferencesMode::Superset, limit, &Echo::default())
        });
        // then: neither cut nor counted, so the 50 others come all the same
        let first: Vec<&str> = sent
            .locations
            .iter()
            .take(4)
            .map(|l| l.uri.0.as_str())
            .collect();
        assert_eq!(
            first,
            [
                "file:///w/x/E.java",
                "file:///w/z/Z.java",
                "file:///w/y/Far.java",
                "file:///w/a/A.java"
            ]
        );
        assert_eq!(sent.locations.len(), 53);
        let message = references_message(&envelope, sent.cut).unwrap();
        assert_eq!(
            message["message"],
            "jfl: textDocument/references sent 1 exact, 2 that only the build has to confirm and the 50 nearest of 60 other possible locations (initializationOptions.referencesLimit)"
        );
        assert_eq!((all.locations.len(), all.cut), (53, None));
    }

    #[test]
    fn should_count_what_waits_for_the_build_when_the_client_names_the_limit() {
        // given
        let envelope = waiting_behind(60);
        // when
        let [roomy, tight, exact] = [
            (ReferencesMode::Superset, 50),
            (ReferencesMode::Superset, 1),
            (ReferencesMode::Exact, 50),
        ]
        .map(|(mode, limit)| references(&envelope, mode, named(limit), &Echo::default()));
        // then: as many `possible` ones as it named, those first
        assert_eq!(roomy.locations.len(), 51);
        assert_eq!(roomy.locations[1].uri.0, "file:///w/z/Z.java");
        assert_eq!(roomy.locations[2].uri.0, "file:///w/y/Far.java");
        assert_eq!(
            roomy.cut.map(|cut| (cut.unconfirmed, cut.sent)),
            Some(([2, 2], 48))
        );
        assert_eq!(tight.locations.len(), 2);
        let message = references_message(&envelope, tight.cut).unwrap();
        assert_eq!(
            message["message"],
            "jfl: textDocument/references sent 1 exact, 1 of 2 that only the build has to confirm and the 0 nearest of 60 other possible locations (initializationOptions.referencesLimit)"
        );
        assert_eq!(exact.locations.len(), 1);
    }

    #[test]
    fn should_say_once_what_a_list_lacks_when_time_ran_out_or_a_file_cannot_be_indexed() {
        // given: a list with a proof cut short and a use not checked, and uses in files that cannot be indexed
        let hit = |line: u32, detail: &'static str| {
            let why = jfl_domain::Why::with_detail(jfl_domain::Reason::NameAndArity, detail);
            format!(
                r#"{{"uri":"file:///w/P.java","range":[{line},2,{line},4],"reason":"name_and_arity","why":"{why}"}}"#
            )
        };
        let because = jfl_domain::IncompleteReason::NamedInUnindexable { files: 2 }.to_string();
        let json = format!(
            r#"{{"schema_version":{{"major":1,"minor":0}},"position_encoding":"utf-16","query":null,{VIEW},"target":null,"exact":[],"possible":[{},{},{}],"complete":false,"incomplete_because":["deadline","{because}"],"freshness":{{"synced_at":null,"pending_events":0}}}}"#,
            hit(1, DEADLINE_CUT_PROOF),
            hit(2, ALLOWANCE_CUT_PROOF),
            hit(3, "two declarations"),
        );
        let envelope: WireEnvelope = serde_json::from_str(&json).unwrap();
        let cut = ReferencesCut {
            exact: 0,
            unconfirmed: [0, 0],
            sent: 1,
            possible: 3,
        };

        // when: said of the list cut, and of the whole of it
        let said = [Some(cut), None].map(|cut| {
            let message = references_message(&envelope, cut).unwrap();
            message["message"].as_str().unwrap().to_owned()
        });

        // then
        let files = "may lack uses: 2 files that may use the target cannot be indexed (not UTF-8, too large or unreadable)";
        let cut = "sent 0 exact and the 1 nearest of 3 possible locations (initializationOptions.referencesLimit); time ran out before 1 of the possible were checked and the allowance for proofs was used up before 1 of the possible were checked, so uses that can be proved may be among those sent as possible or cut";
        assert_eq!(
            said,
            [
                format!("jfl: textDocument/references {cut}; it {files}"),
                format!("jfl: textDocument/references {files}"),
            ]
        );
    }

    #[test]
    fn should_say_what_symbols_and_implementations_lack_when_they_were_cut() {
        // given: every reason of an answer that was cut, in a repository with files in other languages
        use jfl_domain::IncompleteReason;
        let because = [
            IncompleteReason::NotSearchedYet { files: 9 },
            IncompleteReason::OtherLanguageSources { files: 3 },
            IncompleteReason::ResultsCapped { limit: 100 },
            IncompleteReason::SymbolsUnaddressed { count: 2 },
            IncompleteReason::SyntaxErrors { files: 4 },
            IncompleteReason::LocalClassesUnfollowed { files: 1 },
            IncompleteReason::MembersUnplaced { files: 1 },
            IncompleteReason::ClassesMayBeChanged { files: 1 },
            IncompleteReason::GeneratedSourcesUnknown { files: 5 },
        ]
        .map(|reason| format!("\"{reason}\""));
        let answer = |members: &str, because: &[String]| {
            let because = because.join(",");
            format!(
                r#"{{"schema_version":{{"major":1,"minor":0}},"position_encoding":"utf-16",{VIEW},{members},"complete":false,"incomplete_because":[{because}]}}"#
            )
        };
        let list = r#""query":null,"target":null,"exact":[],"possible":[],"freshness":{"synced_at":null,"pending_events":0}"#;
        let symbols = |because: &[String]| -> SymbolsResult {
            serde_json::from_str(&answer(r#""symbols":[]"#, because)).unwrap()
        };
        let envelope: WireEnvelope = serde_json::from_str(&answer(list, &because)).unwrap();

        // when
        let said = [
            symbols_message(&symbols(&because)),
            implementation_message(&envelope),
            symbols_message(&symbols(&because[1..2])),
        ]
        .map(|message| message.map(|m| m["message"].as_str().unwrap().to_owned()));

        // then: what every search of that repository has is not said
        assert_eq!(
            said,
            [
                Some(
                    "jfl: workspace/symbol is not whole: 9 files not searched yet: the worktree is still being \
                     indexed; it is not whole: results capped at 100; it is not whole: 2 matching declarations \
                     have no symbol id and are not listed"
                        .to_owned()
                ),
                Some(
                    "jfl: textDocument/implementation is not whole: results capped at 100; it is not whole: \
                     local classes of 1 file could not be followed (a Unicode escape); it is not \
                     whole: 1 file with a member outside any type: which type has which member there is \
                     not known; it is not whole: 1 file with classes that a tool of the build may change \
                     (a javac plugin, AspectJ, or a build file that is not read)"
                        .to_owned()
                ),
                None
            ]
        );
    }

    #[test]
    fn should_nest_each_symbol_under_its_parent_when_document_symbols_are_translated() {
        // given
        let json = format!(
            r#"{{"schema_version":{{"major":1,"minor":0}},"position_encoding":"utf-16",{VIEW},"uri":"file:///w/B.java","symbols":[{{"name":"B","kind":"class","symbol":"a.B","detail":"class B","range":[0,0,9,1],"selection_range":[0,6,0,7],"parent":null}},{{"name":"In","kind":"record","symbol":"a.B$In","detail":"record In","range":[1,2,3,3],"selection_range":[1,9,1,11],"parent":0}},{{"name":"x","kind":"record_component","symbol":null,"detail":"int x","range":[1,12,1,17],"selection_range":[1,16,1,17],"parent":1}},{{"name":"go","kind":"method","symbol":"a.B#go()","detail":"void go()","range":[4,2,4,14],"selection_range":[4,7,4,9],"parent":0}},{{"name":"C","kind":"enum","symbol":"a.C","detail":"enum C","range":[10,0,10,9],"selection_range":[10,5,10,6],"parent":null}}],"complete":true,"incomplete_because":[]}}"#
        );
        let result: DocumentSymbolsResult = serde_json::from_str(&json).unwrap();

        // when
        let got = document_symbols(&result);

        // then
        let shape = |v: &Value| -> Value {
            fn walk(v: &Value) -> Value {
                serde_json::json!([
                    v["name"],
                    v["kind"],
                    v["children"]
                        .as_array()
                        .map(|c| c.iter().map(walk).collect::<Vec<_>>())
                ])
            }
            Value::Array(v.as_array().unwrap().iter().map(walk).collect())
        };
        assert_eq!(
            shape(&got),
            serde_json::json!([
                ["B", 5, [["In", 5, [["x", 8, []]]], ["go", 6, []]]],
                ["C", 10, []],
            ])
        );
        assert_eq!(
            got[0]["selectionRange"],
            serde_json::json!({"start": {"line": 0, "character": 6}, "end": {"line": 0, "character": 7}})
        );
    }

    #[test]
    fn should_name_and_contain_each_symbol_when_workspace_symbols_are_translated() {
        // given
        let json = format!(
            r#"{{"schema_version":{{"major":1,"minor":0}},"position_encoding":"utf-16",{VIEW},"symbols":[{{"symbol":"com.acme.Billing","kind":"class","location":{{"uri":"file:///w/Billing.java","range":[5,13,5,20]}}}},{{"symbol":"com.acme.Billing$Line","kind":"record","location":{{"uri":"file:///w/Billing.java","range":[9,9,9,13]}}}},{{"symbol":"com.acme.Billing#charge(Money)","kind":"method","location":{{"uri":"file:///w/Billing.java","range":[40,16,40,22]}}}},{{"symbol":"Top","kind":"interface","location":{{"uri":"file:///w/Top.java","range":[0,10,0,13]}}}}],"complete":true,"incomplete_because":[]}}"#
        );
        let result: SymbolsResult = serde_json::from_str(&json).unwrap();

        // when
        let got = workspace_symbols(&result, &Echo::default());

        // then
        let short: Vec<Value> = got
            .as_array()
            .unwrap()
            .iter()
            .map(|s| serde_json::json!([s["name"], s["kind"], s.get("containerName")]))
            .collect();
        assert_eq!(
            short,
            [
                serde_json::json!(["Billing", 5, "com.acme"]),
                serde_json::json!(["Line", 5, "Billing"]),
                serde_json::json!(["charge", 6, "Billing"]),
                serde_json::json!(["Top", 11, null]),
            ]
        );
        assert_eq!(got[2]["location"]["uri"], "file:///w/Billing.java");
    }

    #[test]
    fn should_take_the_root_uri_then_the_first_folder_when_a_session_names_its_workspace() {
        // given
        let both = serde_json::json!({"rootUri": "file:///r", "workspaceFolders": [{"uri": "file:///f", "name": "f"}]});
        let folder = serde_json::json!({"rootUri": null, "workspaceFolders": [{"uri": "file:///f", "name": "f"}]});
        let neither = serde_json::json!({"rootUri": "https://example.com/r"});

        // when
        let roots =
            [both, folder, neither].map(|p| workspace_root(&p).map(|u| u.as_str().to_owned()));

        // then
        assert_eq!(
            roots,
            [
                Some("file:///r".to_owned()),
                Some("file:///f".to_owned()),
                None
            ]
        );
    }
}
