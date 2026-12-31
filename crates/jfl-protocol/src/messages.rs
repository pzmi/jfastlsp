//! The message catalogue of protocol v1: one marker type per method, with its params and result.
//!
//! | Method | Kind | Params | Result |
//! |:--|:--|:--|:--|
//! | `jfl/handshake` | request | [`HandshakeParams`] | [`HandshakeResult`] |
//! | `jfl/definition` | request | [`PositionParams`] | [`WireEnvelope`] |
//! | `jfl/references` | request | [`ReferencesParams`] | [`WireEnvelope`] |
//! | `jfl/hover` | request | [`PositionParams`] | [`HoverResult`] |
//! | `jfl/symbols` | request | [`SymbolsParams`] | [`SymbolsResult`] |
//! | `jfl/documentSymbols` | request | [`DocumentSymbolsParams`] | [`DocumentSymbolsResult`] |
//! | `jfl/implementations` | request | [`PositionParams`] | [`WireEnvelope`] |
//! | `jfl/calls` | request | [`CallsParams`] | [`WireEnvelope`] |
//! | `jfl/diagnostics` | request | [`DiagnosticsParams`] | [`DiagnosticsResult`] |
//! | `jfl/status` | request | [`StatusParams`] | [`StatusResult`] |
//! | `jfl/sync` | request | [`SyncParams`] | [`SyncResult`] |
//! | `jfl/stop` | request | [`StopParams`] | [`StopResult`] |
//! | `jfl/didOpen` | notification | [`DidOpenParams`] | — |
//! | `jfl/didChange` | notification | [`DidChangeParams`] | — |
//! | `jfl/didClose` | notification | [`DidCloseParams`] | — |
//! | `$/cancelRequest` | notification | [`CancelParams`] | — |
//! | `jfl/watchDiagnostics` | notification | [`WatchDiagnosticsParams`] | — |
//! | `jfl/publishDiagnostics` | notification, daemon to proxy | [`PublishDiagnosticsParams`] | — |
//!
//! **Pushed diagnostics** (LSP-04, plan §3.2) are the one message the daemon sends unasked, and
//! only to a connection that asked for them with `jfl/watchDiagnostics`: a proxy of an older minor
//! never asks, so it never reads a frame it does not expect, and a daemon of an older minor
//! ignores the unknown notification (no diagnostics, nothing misread). Each connection asks again
//! after its handshake: a watch dies with its connection, like its overlays.
//!
//! The handshake opens every connection (plan §5.3, §6.6): the proxy sends its
//! [`PROTOCOL_VERSION`](crate::PROTOCOL_VERSION) and kind, and a daemon of another major answers
//! [`ErrorCode::VersionMismatch`] ([`version_mismatch`]), upon which the proxy asks it to
//! `jfl/stop` and starts its own (ADR 0021). Every result a carrier prints carries
//! `schema_version` and, where it holds positions, `position_encoding` (plan §2.3, §2.4).
//!
//! Additive only (plan §6.6): no struct refuses an unknown member, an enum a newer minor may
//! extend has an `other` variant (the params enums [`CallDirection`] and [`SymbolFilter`] are
//! closed: only the daemon reads them, and an unknown value is `InvalidParams`), and a field
//! added later must be optional. **A minor never adds a member that `complete` covers**: hits,
//! or anything else that changes what `complete=true` asserts (in the envelope, `symbols`,
//! `diagnostics` or a view's status). An older reader drops an unknown member silently and would
//! go on forwarding `complete=true` over a union it no longer holds, so such a change is a new
//! major, unless the daemon withholds `complete` from that reader itself, as it does for
//! `not_covered` ([`WireEnvelope::for_peer`]; [`crate::version`]; `tests/compat.rs::should_keep_the_members_complete_covers_when_a_minor_is_made`
//! pins the covered members of today).
//!
//! **Frozen across majors** (so a proxy of major N+1 can always reach a daemon of major N, and
//! the reverse, to refuse it and stop it, ADR 0021): the `jfl/handshake` method with its
//! `params.protocol` member (`{"major","minor"}`), the [`ErrorCode::VersionMismatch`] code
//! (-32010) with its `data` ([`VersionMismatchData`]), and `jfl/stop`, whose params may be `{}`,
//! `null` or omitted and whose result is `{}`. No major changes these.
//!
//! `tests/golden.rs` pins every message, `tests/compat.rs` the additive and major rules.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use core::fmt;

use jfl_domain::{DeclKind, PositionEncoding};

use serde::de::{self, DeserializeOwned, IgnoredAny, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};

use crate::envelope::{
    ClaimedCompleteness, WireEnvelope, WireLocation, WireRange, WireTarget, WireView, encoding,
};
use crate::rpc::{ErrorCode, ErrorObject, RequestId};
use crate::uri::DocumentUri;
use crate::version::{NOT_COVERED_SINCE, PROTOCOL_VERSION, SCHEMA_VERSION, Version};

/// A payload: params or a result. A versioned one names the member that holds its version and
/// the version this build writes there; a reader refuses another major
/// ([`crate::codec`]).
pub trait Payload: Serialize + DeserializeOwned {
    /// The version member's name and this build's version, for a versioned payload.
    const VERSIONED: Option<(&'static str, Version)> = None;

    /// The version the payload carries, for a versioned payload.
    fn version(&self) -> Option<Version> {
        None
    }
}

/// A request method.
pub trait Method {
    /// The method name.
    const NAME: &'static str;
    /// Its params.
    type Params: Payload;
    /// Its result.
    type Result: Payload;
}

/// A notification method.
pub trait Notify {
    /// The method name.
    const NAME: &'static str;
    /// Its params.
    type Params: Payload;
}

macro_rules! plain_payload {
    ($($ty:ty),* $(,)?) => {
        $(impl Payload for $ty {})*
    };
}

macro_rules! method {
    ($(#[$doc:meta])* $marker:ident, $name:literal, $params:ty, $result:ty) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $marker {}

        impl Method for $marker {
            const NAME: &'static str = $name;
            type Params = $params;
            type Result = $result;
        }
    };
}

macro_rules! notification {
    ($(#[$doc:meta])* $marker:ident, $name:literal, $params:ty) => {
        $(#[$doc])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum $marker {}

        impl Notify for $marker {
            const NAME: &'static str = $name;
            type Params = $params;
        }
    };
}

method!(
    /// `jfl/handshake`: the first request of every connection.
    Handshake, "jfl/handshake", HandshakeParams, HandshakeResult
);
method!(
    /// `jfl/definition` (`jfl def`).
    Definition, "jfl/definition", PositionParams, WireEnvelope
);
method!(
    /// `jfl/references` (`jfl refs`).
    References, "jfl/references", ReferencesParams, WireEnvelope
);
method!(
    /// `jfl/hover` (`jfl hover`).
    Hover, "jfl/hover", PositionParams, HoverResult
);
method!(
    /// `jfl/symbols` (`jfl sym`).
    Symbols, "jfl/symbols", SymbolsParams, SymbolsResult
);
method!(
    /// `jfl/documentSymbols`: a document's declarations (LSP's `textDocument/documentSymbol`).
    DocumentSymbols, "jfl/documentSymbols", DocumentSymbolsParams, DocumentSymbolsResult
);
method!(
    /// `jfl/implementations` (`jfl impls`).
    Implementations, "jfl/implementations", PositionParams, WireEnvelope
);
method!(
    /// `jfl/calls` (`jfl calls`).
    Calls, "jfl/calls", CallsParams, WireEnvelope
);
method!(
    /// `jfl/diagnostics` (`jfl diag`).
    Diagnostics, "jfl/diagnostics", DiagnosticsParams, DiagnosticsResult
);
method!(
    /// `jfl/status` (`jfl status`).
    Status, "jfl/status", StatusParams, StatusResult
);
method!(
    /// `jfl/sync` (`jfl sync`): returns once every pending change is published (plan §4.3).
    Sync, "jfl/sync", SyncParams, SyncResult
);
method!(
    /// `jfl/stop`: the daemon exits after answering (a proxy of another major asks it to).
    Stop, "jfl/stop", StopParams, StopResult
);
notification!(
    /// `jfl/didOpen`: an overlay for an open document (plan §4.4).
    DidOpen, "jfl/didOpen", DidOpenParams
);
notification!(
    /// `jfl/didChange`: the overlay's new version.
    DidChange, "jfl/didChange", DidChangeParams
);
notification!(
    /// `jfl/didClose`: the overlay is dropped.
    DidClose, "jfl/didClose", DidCloseParams
);
notification!(
    /// `$/cancelRequest`: answer `id` with [`ErrorCode::RequestCancelled`] unless already done.
    Cancel, "$/cancelRequest", CancelParams
);
notification!(
    /// `jfl/watchDiagnostics`: push the diagnostics of this connection's open documents to it
    /// (`jfl/publishDiagnostics`), their ranges in the params' encoding.
    WatchDiagnostics, "jfl/watchDiagnostics", WatchDiagnosticsParams
);
notification!(
    /// `jfl/publishDiagnostics`, from the daemon: a document's diagnostics, replacing the ones
    /// published before (LSP's `textDocument/publishDiagnostics`).
    PublishDiagnostics, "jfl/publishDiagnostics", PublishDiagnosticsParams
);

/// Every request method name, in catalogue order.
pub const REQUEST_METHODS: [&str; 12] = [
    Handshake::NAME,
    Definition::NAME,
    References::NAME,
    Hover::NAME,
    Symbols::NAME,
    DocumentSymbols::NAME,
    Implementations::NAME,
    Calls::NAME,
    Diagnostics::NAME,
    Status::NAME,
    Sync::NAME,
    Stop::NAME,
];

/// Every notification method name, in catalogue order.
pub const NOTIFICATION_METHODS: [&str; 6] = [
    DidOpen::NAME,
    DidChange::NAME,
    DidClose::NAME,
    Cancel::NAME,
    WatchDiagnostics::NAME,
    PublishDiagnostics::NAME,
];

/// Who opened the connection.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ClientKind {
    /// The `jfl` CLI carrier.
    Cli,
    /// The `jfl lsp` proxy.
    Lsp,
    /// A kind this build does not know (a newer minor's).
    #[serde(other)]
    Other,
}

/// The proxy's side of the handshake.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClientInfo {
    /// Its kind.
    pub kind: ClientKind,
    /// Its release (`CARGO_PKG_VERSION`).
    pub version: String,
}

/// `jfl/handshake` params.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandshakeParams {
    /// The proxy's [`PROTOCOL_VERSION`].
    pub protocol: Version,
    /// The proxy.
    pub client: ClientInfo,
}

/// The daemon's side of the handshake.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerInfo {
    /// Its release.
    pub version: String,
    /// Its process id.
    pub pid: u32,
}

/// `jfl/handshake` result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HandshakeResult {
    /// The daemon's [`PROTOCOL_VERSION`].
    pub protocol: Version,
    /// The daemon.
    pub server: ServerInfo,
}

/// The `data` of a [`ErrorCode::VersionMismatch`] error.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionMismatchData {
    /// The daemon's protocol version.
    pub daemon: Version,
    /// The version the proxy sent.
    pub client: Version,
}

/// The error a daemon of protocol `daemon` answers a handshake of another major with.
///
/// Pinned by: `tests/golden.rs` (`error.version-mismatch.json`).
#[must_use]
pub fn version_mismatch(daemon: Version, client: Version) -> ErrorObject {
    ErrorObject {
        code: ErrorCode::VersionMismatch,
        message: format!(
            "protocol {client} is not compatible with the daemon's {daemon}: restart the daemon"
        ),
        data: serde_json::to_value(VersionMismatchData { daemon, client }).ok(),
    }
}

/// A position in a document: `jfl def`, `hover` and `impls`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PositionParams {
    /// The document, as the client wrote it.
    pub uri: DocumentUri,
    /// The 0-based line.
    pub line: u32,
    /// The 0-based column, in `position_encoding`.
    pub col: u32,
    /// The column's encoding, which the answer's ranges use too.
    #[serde(with = "encoding")]
    pub position_encoding: PositionEncoding,
    /// Move a column past the end of its line to the line's end (LSP 3.17's rule, which `jfl lsp`
    /// asks for) instead of refusing it (`PositionOutOfRange`, the CLI's rule, plan §2.3).
    /// Additive (LSP-02): written only when `true`, `false` when absent, so a daemon that does not
    /// know it refuses, never answers for another position.
    ///
    /// Pinned by: `tests/compat.rs::should_read_clamp_as_false_when_it_is_absent_and_write_it_only_when_true`.
    #[serde(default, skip_serializing_if = "core::ops::Not::not")]
    pub clamp: bool,
    /// Answer references and implementations only with a list no hit is known to be missing from, else
    /// with an error that says why: [`ErrorCode::Indexing`](crate::rpc::ErrorCode::Indexing) while files
    /// that may hold a hit are not indexed yet or changed after the pin,
    /// [`ErrorCode::NoList`](crate::rpc::ErrorCode::NoList) when asking again would not help (the file asked
    /// about cannot be indexed, the hits' files take too long to read). For a carrier whose list has no place for the
    /// envelope's completeness (`jfl lsp`); other methods ignore it. Additive (protocol 1.4, LSP-09):
    /// written only when `true`, `false` when absent; a daemon that does not know it sends the partial
    /// envelope, which says so itself.
    ///
    /// Pinned by: `tests/compat.rs::should_read_whole_as_false_when_it_is_absent_and_write_it_only_when_true`.
    #[serde(default, skip_serializing_if = "core::ops::Not::not")]
    pub whole: bool,
}

/// `jfl/references` params.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferencesParams {
    /// Where.
    #[serde(flatten)]
    pub at: PositionParams,
    /// Leave `possible` empty (`jfl refs --exact-only`); `false` when absent.
    #[serde(default)]
    pub exact_only: bool,
    /// List the target's own declaration in `exact` too (LSP's `context.includeDeclaration`).
    /// Additive (LSP-03): written only when `true`, `false` when absent; a daemon that does not
    /// know it leaves the declaration out, which drops a hit `complete` never covered (the
    /// declaration is not a reference).
    ///
    /// Pinned by: `tests/compat.rs::should_read_include_declaration_as_false_when_it_is_absent_and_write_it_only_when_true`.
    #[serde(default, skip_serializing_if = "core::ops::Not::not")]
    pub include_declaration: bool,
    /// Say how near each `possible` hit's file is to the asked position
    /// ([`crate::envelope::WirePossible::proximity`]), for a carrier that sends the nearest first
    /// (LSP-07). Additive: written only when `true`, `false` when absent; a daemon that does not
    /// know it answers without the ranks, and the carrier keeps the envelope's order.
    ///
    /// Pinned by: `tests/compat.rs::should_read_proximity_as_absent_when_it_is_not_sent_and_write_it_only_when_asked`.
    #[serde(default, skip_serializing_if = "core::ops::Not::not")]
    pub proximity: bool,
}

/// Which calls `jfl/calls` lists. Closed: a value this build does not know is `InvalidParams`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CallDirection {
    /// The callers of the target.
    Incoming,
    /// What the target calls.
    Outgoing,
}

/// `jfl/calls` params.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallsParams {
    /// Where.
    #[serde(flatten)]
    pub at: PositionParams,
    /// Which calls.
    pub direction: CallDirection,
}

/// `12 exact, 3 possible, complete` for a declaration under the cursor (plan §2.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReferenceSummary {
    /// References bound with evidence.
    pub exact: u32,
    /// Other candidates.
    pub possible: u32,
    /// Those of `possible` that nobody checked: hover reads the declaration's own file alone. Whoever wants to know which are
    /// proved asks for the references. Additive (LSP-23, protocol 1.15): left out when there are none, as an older daemon does.
    ///
    /// Pinned by: `tests/golden.rs` (`jfl.hover.response.counts`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unread: Option<u32>,
    /// Those of `possible` that were checked and that only the build has to confirm. As [`Self::unread`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub unconfirmed: Option<u32>,
    /// The daemon's claim that `exact ∪ possible` holds every reference: a claim, like
    /// [`ClaimedCompleteness`], never a proof, and covered by the minor rule (module
    /// documentation).
    pub complete: bool,
    /// Why `complete` is `false`: the counts' own reasons, those [`HoverResult::status`] gives too
    /// included. Additive (protocol 1.2): left out when empty, so `complete: false` with none is a
    /// daemon of an older minor; a reader that drops it keeps `complete`, which it only explains.
    ///
    /// Pinned by: `tests/golden.rs` (`jfl.hover.response.counts`) and
    /// `tests/compat.rs::should_read_the_counts_without_reasons_when_a_daemon_of_1_1_answers`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub reasons: Vec<WireCountsReason>,
    /// What the counts do not cover even when `complete`, as an envelope's
    /// [`not_covered`](crate::WireEnvelope::not_covered). Additive (protocol 1.7): left out when
    /// empty, and never sent with `complete: true` to a peer that would drop it
    /// ([`ReferenceSummary::for_peer`]).
    ///
    /// Pinned by: `tests/golden.rs` (`jfl.hover.response.not-covered`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_covered: Vec<String>,
}

impl ReferenceSummary {
    /// The summary as a peer that speaks protocol `peer` is sent it
    /// ([`WireEnvelope::for_peer`](crate::WireEnvelope::for_peer)'s rule).
    ///
    /// Pinned by: `tests/compat.rs::should_withhold_complete_when_a_proxy_of_1_6_would_drop_what_is_not_covered`.
    #[must_use]
    pub fn for_peer(mut self, peer: Version) -> Self {
        if peer < NOT_COVERED_SINCE && !self.not_covered.is_empty() {
            self.complete = false;
            self.reasons.extend(
                core::mem::take(&mut self.not_covered)
                    .into_iter()
                    .map(|why| WireCountsReason {
                        why,
                        passing: false,
                    }),
            );
        }
        self
    }
}

/// One reason a declaration's reference counts are incomplete.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireCountsReason {
    /// The reason in words, as in an envelope's `incomplete_because`.
    pub why: String,
    /// `true` when it passes by itself (the index is catching up), so asking again is worth it;
    /// `false` when it lasts.
    pub passing: bool,
}

/// `jfl/hover` result (plan §2.2): the signature, documentation, module and the status line's parts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HoverResult {
    /// [`SCHEMA_VERSION`] when made by this build.
    pub schema_version: Version,
    /// The encoding of `range`.
    #[serde(with = "encoding")]
    pub position_encoding: PositionEncoding,
    /// The view and generation.
    pub view: WireView,
    /// The hovered name's range; `null` when nothing is there.
    pub range: Option<WireRange>,
    /// The resolved target; `null` when unresolved.
    pub target: Option<WireTarget>,
    /// The declaration's signature.
    pub signature: Option<String>,
    /// Its documentation comment (Javadoc in Java).
    pub documentation: Option<String>,
    /// Its module (`:payments`).
    pub module: Option<String>,
    /// The reference summary, for a declaration.
    pub references: Option<ReferenceSummary>,
    /// Why the target is unresolved, when it is, a likely one included (`status` says which).
    pub unresolved: Option<String>,
    /// The whole status line (plan §2.2): `exact`, `ambiguous (3 overloads)`,
    /// `likely, not proved: <why>` (ADR 0045) or `unresolved: <reasons>`, with
    /// ` (incomplete: <reasons>)` after the first three when the definition misses more than that. LSP's only completeness channel (plan §2.5): `jfl lsp` shows
    /// it as the daemon wrote it. Additive (LSP-03): written only when present, so a daemon of
    /// the minor before writes the same bytes as before; a reader that drops it keeps every
    /// other member, and no hit hangs on it.
    ///
    /// Pinned by: `tests/golden.rs` (`jfl.hover.response.status`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<String>,
    /// What the user can do for a likely definition to be proved, in words: only where the build's model could say it.
    /// Additive (PROJ-02, protocol 1.12).
    ///
    /// Pinned by: `tests/golden.rs` (`jfl.hover.response.to_confirm`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to_confirm: Option<String>,
}

/// The `--kind` filter of `jfl sym`. Closed: a value this build does not know is `InvalidParams`.
///
/// Three groups any language's declarations fall into, not kinds: `class` is every type, whatever
/// its language calls it. Since protocol 1.1 that group is also read as `type`; `class` stays what
/// is written, because a daemon of 1.0 refuses `type` (IDX-27).
///
/// Pinned by: `tests/compat.rs::should_read_the_type_filter_and_write_class_when_types_are_asked_for`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SymbolFilter {
    /// Types: in Java classes, interfaces, enums, records and annotation types.
    #[serde(rename = "class", alias = "type")]
    Type,
    /// What is called by its own name: in Java methods and annotation elements.
    Method,
    /// Named values a type holds: in Java fields, enum constants and record components.
    Field,
}

/// `jfl/symbols` params.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolsParams {
    /// The worktree searched.
    pub worktree: DocumentUri,
    /// The prefix or name queried.
    pub query: String,
    /// Only this kind; `null` for every kind.
    pub kind: Option<SymbolFilter>,
    /// At most this many symbols; `null` for the daemon's cap.
    pub limit: Option<u32>,
    /// The encoding of the answer's ranges.
    #[serde(with = "encoding")]
    pub position_encoding: PositionEncoding,
    /// Refuse a search that may have missed the name it was asked for, with the codes of
    /// [`PositionParams::whole`]: files not read yet may declare it, time ran out, or nothing was found and
    /// files that are not searched may declare it. One that found the very name is answered, saying what
    /// else it lacks. Additive (protocol 1.5, LSP-21): written only when `true`, `false` when absent; a
    /// daemon that does not know it sends what it found, which says whether that is complete.
    ///
    /// Pinned by: `tests/compat.rs::should_read_a_search_s_whole_as_false_when_it_is_absent_and_write_it_only_when_true`.
    #[serde(default, skip_serializing_if = "core::ops::Not::not")]
    pub whole: bool,
}

/// A declaration's kind on the wire: the kinds of the languages indexed today, which is Java's.
///
/// A language whose declarations fit none of these adds its own variant in a minor, with its number
/// in LSP's `SymbolKind` set, which an older reader reads as `other`. None is added before a
/// language needs it (IDX-27).
///
/// Pinned by: `tests/compat.rs::should_fall_back_when_a_newer_minor_names_another_language_s_kind_source_or_reason`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SymbolKind {
    /// `class`.
    Class,
    /// `interface`.
    Interface,
    /// `enum`.
    Enum,
    /// `record`.
    Record,
    /// `@interface`.
    Annotation,
    /// A method.
    Method,
    /// A constructor.
    Constructor,
    /// A field.
    Field,
    /// An enum constant.
    EnumConstant,
    /// A record component.
    RecordComponent,
    /// An annotation type's element.
    AnnotationElement,
    /// A kind this build does not know (a newer minor's).
    #[serde(other)]
    Other,
}

impl From<DeclKind> for SymbolKind {
    fn from(kind: DeclKind) -> Self {
        match kind {
            DeclKind::Class => Self::Class,
            DeclKind::Interface => Self::Interface,
            DeclKind::Enum => Self::Enum,
            DeclKind::Record => Self::Record,
            DeclKind::Annotation => Self::Annotation,
            DeclKind::Method => Self::Method,
            DeclKind::Constructor => Self::Constructor,
            DeclKind::Field => Self::Field,
            DeclKind::EnumConstant => Self::EnumConstant,
            DeclKind::RecordComponent => Self::RecordComponent,
            DeclKind::AnnotationElement => Self::AnnotationElement,
        }
    }
}

/// One declaration found by `jfl/symbols`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireSymbol {
    /// The `SymbolId` text.
    pub symbol: String,
    /// Its kind.
    pub kind: SymbolKind,
    /// Where it is declared.
    pub location: WireLocation,
}

/// `jfl/symbols` result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SymbolsResult {
    /// [`SCHEMA_VERSION`] when made by this build.
    pub schema_version: Version,
    /// The encoding of every range.
    #[serde(with = "encoding")]
    pub position_encoding: PositionEncoding,
    /// The view and generation.
    pub view: WireView,
    /// The declarations found.
    pub symbols: Vec<WireSymbol>,
    /// Whether every declaration matching the query is listed.
    #[serde(flatten)]
    pub completeness: ClaimedCompleteness,
}

/// `jfl/documentSymbols` params.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentSymbolsParams {
    /// The document, as the client wrote it.
    pub uri: DocumentUri,
    /// The encoding of the answer's ranges.
    #[serde(with = "encoding")]
    pub position_encoding: PositionEncoding,
    /// Refuse the outline of a document that was not read, instead of an empty one, with the codes of
    /// [`PositionParams::whole`]. Additive (protocol 1.5, LSP-21), as [`SymbolsParams::whole`].
    ///
    /// Pinned by: `tests/compat.rs::should_read_a_search_s_whole_as_false_when_it_is_absent_and_write_it_only_when_true`.
    #[serde(default, skip_serializing_if = "core::ops::Not::not")]
    pub whole: bool,
}

/// One declaration of a document, as `jfl/documentSymbols` lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireDocumentSymbol {
    /// Its simple name.
    pub name: String,
    /// Its kind.
    pub kind: SymbolKind,
    /// The `SymbolId` text, when it has one.
    pub symbol: Option<String>,
    /// Its header as written (the signature hover shows).
    pub detail: String,
    /// The whole declaration, its documentation comment left out.
    pub range: WireRange,
    /// Its name.
    pub selection_range: WireRange,
    /// The index in `symbols` of the declaration around it; `null` for a top-level type.
    pub parent: Option<u32>,
}

/// `jfl/documentSymbols` result: the declarations in source order, each after its parent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentSymbolsResult {
    /// [`SCHEMA_VERSION`] when made by this build.
    pub schema_version: Version,
    /// The encoding of every range.
    #[serde(with = "encoding")]
    pub position_encoding: PositionEncoding,
    /// The view and generation.
    pub view: WireView,
    /// The document, as the client wrote it.
    pub uri: DocumentUri,
    /// The declarations.
    pub symbols: Vec<WireDocumentSymbol>,
    /// Whether every declaration of the document is listed.
    #[serde(flatten)]
    pub completeness: ClaimedCompleteness,
}

/// `jfl/diagnostics` params.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiagnosticsParams {
    /// The document.
    pub uri: DocumentUri,
    /// The encoding of the answer's ranges.
    #[serde(with = "encoding")]
    pub position_encoding: PositionEncoding,
    /// How long to wait for the javac worker, in milliseconds; `null` for the daemon's default.
    pub deadline_ms: Option<u32>,
}

/// A diagnostic's severity, LSP's four.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    /// An error.
    Error,
    /// A warning.
    Warning,
    /// Information.
    Information,
    /// A hint.
    Hint,
    /// A severity this build does not know.
    #[serde(other)]
    Other,
}

/// Who produced a diagnostic (plan §2.2, §3): the tool itself, as LSP's `source` names it, so a
/// person can tell whose message it is. Another language's compiler adds its own variant in a
/// minor, which an older reader reads as `other` (IDX-27).
///
/// Pinned by: `tests/compat.rs::should_fall_back_when_a_newer_minor_names_another_language_s_kind_source_or_reason`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticSource {
    /// The syntax index.
    Syntax,
    /// A javac worker.
    Javac,
    /// A source this build does not know.
    #[serde(other)]
    Other,
}

/// One diagnostic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireDiagnostic {
    /// Where.
    pub range: WireRange,
    /// How bad.
    pub severity: Severity,
    /// Who said so.
    pub source: DiagnosticSource,
    /// The producer's code (javac's `compiler.err.…`), if any.
    pub code: Option<String>,
    /// What.
    pub message: String,
}

/// `jfl/diagnostics` result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DiagnosticsResult {
    /// [`SCHEMA_VERSION`] when made by this build.
    pub schema_version: Version,
    /// The encoding of every range.
    #[serde(with = "encoding")]
    pub position_encoding: PositionEncoding,
    /// The document.
    pub uri: DocumentUri,
    /// The document version the diagnostics are for; `null` for the disk content (plan §3.2).
    pub version: Option<i32>,
    /// The diagnostics.
    pub diagnostics: Vec<WireDiagnostic>,
    /// Whether every source ran (semantic diagnostics need a classpath, plan §2.2).
    #[serde(flatten)]
    pub completeness: ClaimedCompleteness,
}

/// `jfl/status` params.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusParams {
    /// One worktree; `null` for every open view.
    pub worktree: Option<DocumentUri>,
}

/// The daemon in `jfl/status`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DaemonStatus {
    /// Its release.
    pub version: String,
    /// Its process id.
    pub pid: u32,
    /// Its protocol.
    pub protocol: Version,
}

/// One view in `jfl/status`: coverage and why it is incomplete.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ViewStatus {
    /// The view.
    pub view: WireView,
    /// Source files in the worktree.
    pub files: u32,
    /// Files with a summary at the generation.
    pub indexed: u32,
    /// Files changed on disk after their summaries.
    pub stale: u32,
    /// Changes seen and not yet published.
    pub pending_events: u32,
    /// Whether the view is wholly indexed and fresh. A daemon never says `complete` here: to know, it would have to look for
    /// changes that nothing told it of, which only a question does. The reasons are those it knows of.
    #[serde(flatten)]
    pub completeness: ClaimedCompleteness,
    /// The view's files with a syntax error, by path in the worktree: one takes `complete` from every answer. First those that no
    /// diagnostic names, which nothing else tells. Absent where there is none, and from a daemon older than 1.14.
    ///
    /// Pinned by: `tests/golden.rs` (`jfl.status.response`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub syntax_errors: Option<NamedPaths>,
}

/// The cached JARs in `jfl/status` (PROJ-11): how much of them is known. By them a likely definition may be withheld;
/// no answer is `exact` or `complete` by one.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LibrariesStatus {
    /// JARs and Android's archives found in the local caches of Gradle and Maven: both are JARs in what follows.
    pub jars: u32,
    /// Those that could not be read: broken, or over their share.
    pub unread_jars: u32,
    /// Library types known: those that the views' types extend, and those above them.
    pub types: u32,
    /// The types asked for that are known whole, with all above them: only of these it is known that a name is not there.
    /// One JAR whose directory cannot be read, or one link in a cache, leaves none.
    pub whole_types: u32,
    /// Those of which a cached version could not be read.
    pub unread_types: u32,
    /// Links and unreadable directories in the caches, which are not followed.
    pub passed_over: u32,
    /// Whether a cap of the whole run left something out.
    pub cut: bool,
    /// Runs that broke, since the daemon started: what the last one that ended found is kept, and the next change reads again.
    pub failed_runs: u32,
    /// Android's archives (`*.aar`) among [`Self::unread_jars`]. 0 from a daemon older than 1.11.
    #[serde(default)]
    pub unread_aars: u32,
    /// The JARs and links that a user can do something about; absent from a daemon older than 1.11, and before a run ended.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub named: Option<NamedLibraries>,
}

/// What `jfl/status` names of the caches (PREC-29), as the last run found them. The texts hold printable characters
/// alone, and are cut.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NamedLibraries {
    /// What that means for imports, in a sentence; `null` where it makes none likely.
    pub imports: Option<String>,
    /// JARs that could not be read, or not wholly: [`LibrariesStatus::unread_jars`] of them.
    pub unread: NamedPaths,
    /// JARs that have a class which a view declares too.
    pub copies: NamedPaths,
    /// Links that are not followed, and what of the caches could not be listed.
    pub not_followed: NamedPaths,
}

/// The first few paths of a kind.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct NamedPaths {
    /// Each with what is said of it.
    pub first: Vec<NamedPath>,
    /// How many more there are.
    pub more: u32,
}

/// A path in a cache, or of a file with a syntax error.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct NamedPath {
    /// The path, for a person: a character that does not print is written by its number.
    pub path: String,
    /// What is wrong with it, or what it has.
    pub because: String,
}

/// How the Gradle model of a build stands (PROJ-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelState {
    /// None was made: [`ModelsStatus::command`] makes one.
    Missing,
    /// One was made, and nothing that it rests on changed since.
    Current,
    /// One was made, and what it says may have changed since: [`BuildModelStatus::because`].
    NotCurrent,
    /// One was made and cannot be used: [`BuildModelStatus::because`].
    Refused,
    /// A state this build does not know (a newer minor's); never sent.
    #[serde(other)]
    Other,
}

/// The Gradle model of one build of a worktree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildModelStatus {
    /// The build's root.
    pub root: DocumentUri,
    /// How its model stands.
    pub state: ModelState,
    /// The build that the model was made in: the same one of another worktree serves where its files
    /// are the same.
    pub made_in: Option<DocumentUri>,
    /// When, in milliseconds since the Unix epoch.
    pub made_at_ms: Option<u64>,
    /// The version of Gradle that ran.
    pub gradle: Option<String>,
    /// The Java compile tasks in it.
    pub compile_tasks: u32,
    /// Those for which it says nothing that may be relied on.
    pub without_a_claim: u32,
    /// Libraries' JARs that changed since, the tasks on which are among those.
    pub changed_jars: u32,
    /// Why it is not current or is refused, and why none of its tasks says anything, if so: the first few reasons.
    pub because: Vec<String>,
    /// How many more there are.
    pub more_reasons: u32,
}

/// The Gradle models of one worktree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorktreeModels {
    /// The worktree.
    pub worktree: DocumentUri,
    /// When it was last looked at, in milliseconds since the Unix epoch: what is said here was so then.
    /// 0 when it was not looked at yet, which `unread` then says.
    pub looked_at_ms: u64,
    /// Its builds: a directory with a settings file each, but for those that another includes.
    pub builds: Vec<BuildModelStatus>,
    /// How many more builds there are, of which nothing is said.
    pub builds_left_out: u32,
    /// Why nothing is known of its builds, one that waits to be looked at among them; `null` when something is.
    pub unread: Option<String>,
}

/// The Gradle models in `jfl/status` (PROJ-01). By a current one a test's use of its module's main sources is `exact` (PROJ-02);
/// no answer is `complete` by one, and none leaves anything out.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelsStatus {
    /// What makes a model, or makes it again, when the user runs it in the build's root: it runs the
    /// build's own scripts. `null` when the script could not be written.
    pub command: Option<String>,
    /// The open worktrees.
    pub worktrees: Vec<WorktreeModels>,
    /// Looks that broke, since the daemon started: what the last one that ended found is kept.
    pub failed_runs: u32,
}

/// `jfl/status` result.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StatusResult {
    /// [`SCHEMA_VERSION`] when made by this build.
    pub schema_version: Version,
    /// The daemon.
    pub daemon: DaemonStatus,
    /// The views asked for, as they are now; none is opened or read for it. Always empty from a daemon older than IDX-13.
    pub views: Vec<ViewStatus>,
    /// The cached JARs; absent until they were looked through, and from a daemon older than 1.8.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub libraries: Option<LibrariesStatus>,
    /// The Gradle models; absent from a daemon that serves no views, and from one older than 1.9.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub models: Option<ModelsStatus>,
}

/// `jfl/sync` params.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncParams {
    /// The file or worktree to sync; `null` for every open view.
    pub uri: Option<DocumentUri>,
}

/// `jfl/sync` result: the generations published once the barrier passed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SyncResult {
    /// [`SCHEMA_VERSION`] when made by this build.
    pub schema_version: Version,
    /// The synced views.
    pub views: Vec<WireView>,
}

/// `jfl/stop` params: none. Written `{}`; read from `{}` (members ignored), `null` or an omitted
/// `params`, so a proxy of any major can stop a daemon of any other (the frozen cross-major
/// contract, module documentation).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
pub struct StopParams {}

impl<'de> Deserialize<'de> for StopParams {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Nothing;

        impl<'de> Visitor<'de> for Nothing {
            type Value = StopParams;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("an object or null")
            }

            fn visit_unit<E: de::Error>(self) -> Result<StopParams, E> {
                Ok(StopParams {})
            }

            fn visit_none<E: de::Error>(self) -> Result<StopParams, E> {
                Ok(StopParams {})
            }

            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<StopParams, A::Error> {
                while map.next_entry::<IgnoredAny, IgnoredAny>()?.is_some() {}
                Ok(StopParams {})
            }
        }

        deserializer.deserialize_any(Nothing)
    }
}

/// `jfl/stop` result: none (`{}`), sent before the daemon exits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct StopResult {}

/// What a document's file was like on disk when its client said a text, so that the daemon can tell
/// whether the disk was written since (plan §4.4). Only ever compared for equality.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct DiskSeen {
    /// Its modification time in nanoseconds since the Unix epoch; left out when there was no file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mtime_ns: Option<i64>,
}

/// `jfl/didOpen` params.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DidOpenParams {
    /// The document.
    pub uri: DocumentUri,
    /// Its version; later changes increase it.
    pub version: i32,
    /// Its full text.
    pub text: String,
    /// The file as it was when the client said this text. Additive (protocol 1.3): a daemon that is
    /// not told looks at the file when the message arrives, which may be after a later write.
    ///
    /// Pinned by: `tests/compat.rs::should_read_documents_without_the_disk_seen_when_a_proxy_of_1_2_sends_them`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disk: Option<DiskSeen>,
}

/// One edit: a range replaced by `text`, or the whole text when `range` is `null`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentChange {
    /// The replaced range, in the params' `position_encoding`.
    pub range: Option<WireRange>,
    /// The new text.
    pub text: String,
}

/// `jfl/didChange` params.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DidChangeParams {
    /// The document.
    pub uri: DocumentUri,
    /// Its version after the changes.
    pub version: i32,
    /// The encoding of the changes' ranges.
    #[serde(with = "encoding")]
    pub position_encoding: PositionEncoding,
    /// The edits, applied in order.
    pub changes: Vec<ContentChange>,
    /// As [`DidOpenParams::disk`], for the text after the edits.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub disk: Option<DiskSeen>,
}

/// `jfl/didClose` params.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DidCloseParams {
    /// The document.
    pub uri: DocumentUri,
}

/// `$/cancelRequest` params.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CancelParams {
    /// The request to cancel.
    pub id: RequestId,
}

/// `jfl/watchDiagnostics` params.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchDiagnosticsParams {
    /// The encoding of the ranges the daemon publishes to this connection: the one the client
    /// negotiated, since only the daemon holds the text a range counts in (the disk's, when the
    /// disk has overtaken the overlay).
    #[serde(with = "encoding")]
    pub position_encoding: PositionEncoding,
}

/// `jfl/publishDiagnostics` params: one document's whole set of one input epoch (plan §3.2).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PublishDiagnosticsParams {
    /// The document, as the connection sent it in `jfl/didOpen`.
    pub uri: DocumentUri,
    /// The client's version whose text the diagnostics were computed from; `null` for the disk's
    /// content, newer than the overlay, and for the empty set a close publishes (plan §3.2).
    pub version: Option<i32>,
    /// How many document notifications of this connection (`jfl/didOpen`, `jfl/didChange`,
    /// `jfl/didClose`) the daemon had applied when the compile took its inputs (for a close's
    /// empty set: when it applied the close). A proxy that has since sent a newer notification of
    /// the document drops the publication: it was computed before the newer text arrived, and the
    /// change made a compile of that text pending, whose publication follows.
    pub seq: u64,
    /// The encoding of every range: the one `jfl/watchDiagnostics` asked for.
    #[serde(with = "encoding")]
    pub position_encoding: PositionEncoding,
    /// The diagnostics, in source order; empty clears the document's.
    pub diagnostics: Vec<WireDiagnostic>,
}

plain_payload!(
    PositionParams,
    ReferencesParams,
    CallsParams,
    SymbolsParams,
    DocumentSymbolsParams,
    DiagnosticsParams,
    StatusParams,
    SyncParams,
    StopParams,
    StopResult,
    DidOpenParams,
    DidChangeParams,
    DidCloseParams,
    CancelParams,
    WatchDiagnosticsParams,
    PublishDiagnosticsParams,
);

impl Payload for HandshakeParams {
    const VERSIONED: Option<(&'static str, Version)> = Some(("protocol", PROTOCOL_VERSION));

    fn version(&self) -> Option<Version> {
        Some(self.protocol)
    }
}

impl Payload for HandshakeResult {
    const VERSIONED: Option<(&'static str, Version)> = Some(("protocol", PROTOCOL_VERSION));

    fn version(&self) -> Option<Version> {
        Some(self.protocol)
    }
}

macro_rules! schema_payload {
    ($($ty:ty),* $(,)?) => {
        $(
            impl Payload for $ty {
                const VERSIONED: Option<(&'static str, Version)> =
                    Some(("schema_version", SCHEMA_VERSION));

                fn version(&self) -> Option<Version> {
                    Some(self.schema_version)
                }
            }
        )*
    };
}

schema_payload!(
    WireEnvelope,
    HoverResult,
    SymbolsResult,
    DocumentSymbolsResult,
    DiagnosticsResult,
    StatusResult,
    SyncResult,
);
