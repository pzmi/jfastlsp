//! The envelope's JSON form (plan §2.1, §2.4): what `jfl/definition`, `jfl/references`,
//! `jfl/implementations` and `jfl/calls` answer and what `jfl … --json` prints.
//!
//! ```json
//! {"schema_version":{"major":1,"minor":0},"position_encoding":"utf-16",
//!  "query":{"op":"refs","uri":"file:///repo/src/Billing.java","line":41,"col":17},
//!  "view":{"worktree":"file:///repo","head":"3f2c…","generation":118},
//!  "target":{"symbol":"com.acme.Billing#charge(Money)","status":"exact"},
//!  "exact":[{"uri":"…","range":[41,17,41,23]}],
//!  "possible":[{"uri":"…","range":[…],"reason":"receiver_type_unknown","why":"receiver type unknown (var in lambda)"}],
//!  "complete":false,"incomplete_because":["module :payments not indexed"],
//!  "freshness":{"synced_at":1763400000000,"pending_events":0}}
//! ```
//!
//! **Wire and domain are separate types, on purpose.** A [`WireEnvelope`] is made from a domain
//! [`Envelope`] ([`WireEnvelope::from_domain`]) or decoded from bytes, and there is no way back:
//! no conversion builds a `jfl_domain::Envelope` or a `jfl_domain::Completeness` from the wire.
//! In the domain, `complete=true` exists only as the output of `jfl_domain::completeness`, which
//! checked every visible module at the pinned generation (ADR 0014, IDX-02); a decoded `complete`
//! is only what a peer *claimed*, so it is held as a [`ClaimedCompleteness`], which a proxy can
//! forward or print and never passes off as a proof. Rejected: a `From<WireEnvelope>` for the
//! domain type (it would make a byte stream a second source of `complete=true`), and decoding
//! straight into the domain types (the same, plus the domain would depend on serde).
//! `tests/claims.rs::should_never_name_the_completeness_proof_when_the_wire_form_is_built` pins
//! that this crate names no domain constructor of completeness.
//!
//! **`complete` covers `exact` and `possible`**: a later minor may add members, but never one
//! that carries hits or changes what `complete=true` asserts, since a reader of an older minor
//! drops unknown members and would forward the claim over a union it no longer holds; that is a
//! new major (`crate::messages`, plan §6.6;
//! `tests/compat.rs::should_keep_the_members_complete_covers_when_a_minor_is_made`).
//!
//! `not_covered` is the one member that says less than `complete: true` did before it: what the answer
//! does not cover (ADR 0043). It could be a minor because the daemon never sends it with
//! `complete: true` to a peer that does not know it ([`WireEnvelope::for_peer`]).
//!
//! The view carries the worktree root as well as `HEAD` and the generation, so a reader can tell
//! which worktree a claim is about (IDX-09). Ranges are `[start line, start column, end line, end
//! column]`, 0-based, in `position_encoding`.

use alloc::string::{String, ToString};
use alloc::vec::Vec;
use core::fmt;

use jfl_domain::{
    Completeness, Envelope, LIKELY_REASONS, Location, MAX_LIKELY, ObjectId, PositionEncoding,
    PossibleHit, Proximity, Range, Reason, Target, TargetStatus, View,
};
use serde::de::{self, Visitor};
use serde::{Deserialize, Deserializer, Serialize, Serializer};

use crate::uri::DocumentUri;
use crate::version::{
    BUILD_UNCONFIRMED_SINCE, IMPORTED_BY_NAME_SINCE, NOT_COVERED_SINCE, SCHEMA_VERSION, Version,
};

/// A [`Range`] as `[start line, start column, end line, end column]`; a reversed one is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct WireRange(pub Range);

impl Serialize for WireRange {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let Self(range) = self;
        [
            range.start().line(),
            range.start().column(),
            range.end().line(),
            range.end().column(),
        ]
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for WireRange {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let [start_line, start_column, end_line, end_column] =
            <[u32; 4]>::deserialize(deserializer)?;
        Range::new(
            jfl_domain::Position::new(start_line, start_column),
            jfl_domain::Position::new(end_line, end_column),
        )
        .map(Self)
        .map_err(de::Error::custom)
    }
}

/// `position_encoding`: LSP's `utf-8`, `utf-16` or `utf-32` (plan §2.3).
pub mod encoding {
    use super::{Deserializer, PositionEncoding, Serializer, Visitor, de, fmt};

    /// Writes the encoding's LSP name.
    pub fn serialize<S: Serializer>(
        encoding: &PositionEncoding,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(encoding.lsp_name())
    }

    /// Reads an LSP name; any other is refused.
    pub fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<PositionEncoding, D::Error> {
        struct NameVisitor;

        impl Visitor<'_> for NameVisitor {
            type Value = PositionEncoding;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("utf-8, utf-16 or utf-32")
            }

            fn visit_str<E: de::Error>(self, name: &str) -> Result<PositionEncoding, E> {
                PositionEncoding::from_lsp_name(name)
                    .ok_or_else(|| E::invalid_value(de::Unexpected::Str(name), &self))
            }
        }

        deserializer.deserialize_str(NameVisitor)
    }
}

/// `head`: a Git object id in lower-case hexadecimal, or `null` on an unborn branch.
mod head {
    use super::{Deserializer, ObjectId, Serializer, Visitor, de, fmt};

    pub(super) fn serialize<S: Serializer>(
        head: &Option<ObjectId>,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        match head {
            Some(id) => serializer.collect_str(id),
            None => serializer.serialize_none(),
        }
    }

    pub(super) fn deserialize<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<ObjectId>, D::Error> {
        struct HeadVisitor;

        impl<'de> Visitor<'de> for HeadVisitor {
            type Value = Option<ObjectId>;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("40 or 64 hexadecimal digits, or null")
            }

            fn visit_none<E: de::Error>(self) -> Result<Self::Value, E> {
                Ok(None)
            }

            fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
                Ok(None)
            }

            fn visit_some<D: Deserializer<'de>>(self, inner: D) -> Result<Self::Value, D::Error> {
                inner.deserialize_str(self)
            }

            fn visit_str<E: de::Error>(self, hex: &str) -> Result<Self::Value, E> {
                ObjectId::parse(hex).map(Some).map_err(E::custom)
            }
        }

        deserializer.deserialize_option(HeadVisitor)
    }
}

/// `view`: the worktree, its `HEAD` and the generation the answer was computed at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireView {
    /// The worktree root: which worktree the answer and its completeness are about.
    pub worktree: DocumentUri,
    /// Its `HEAD`; `null` on an unborn branch.
    #[serde(with = "head")]
    pub head: Option<ObjectId>,
    /// The generation the request pinned.
    pub generation: u64,
}

impl From<&View> for WireView {
    fn from(view: &View) -> Self {
        Self {
            worktree: DocumentUri::from(&view.worktree),
            head: view.head,
            generation: view.generation.0,
        }
    }
}

/// A place in a file: `{"uri":…,"range":[…]}`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct WireLocation {
    /// The file.
    pub uri: DocumentUri,
    /// The range, in the answer's `position_encoding`.
    pub range: WireRange,
}

impl From<&Location> for WireLocation {
    fn from(location: &Location) -> Self {
        Self {
            uri: DocumentUri::from(&location.uri),
            range: WireRange(location.range),
        }
    }
}

/// An `exact` hit: its place and, where its proof rests on more than the sources and the language's rules,
/// the `evidence`'s stable code and the `why` in words, both absent otherwise. This build sends neither: what
/// a daemon of protocol 1.6 to 1.9 sent here as `standard_source_layout` is `possible` now (ADR 0049).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireExact {
    /// The place.
    #[serde(flatten)]
    pub location: WireLocation,
    /// The code, kept as sent.
    ///
    /// Pinned by: `tests/compat.rs::should_read_evidence_as_absent_when_an_older_daemon_sends_none_and_keep_a_code_it_does_not_know`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
    /// The evidence in words: `standard source layout`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub why: Option<String>,
}

/// A `possible` hit: its place, a stable `reason` code and the `why` in words.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WirePossible {
    /// The file.
    pub uri: DocumentUri,
    /// The range.
    pub range: WireRange,
    /// The reason's code ([`reason_code`]); a code this build does not know is kept as sent.
    pub reason: String,
    /// The reason and its detail in words: `receiver type unknown (var in lambda)`.
    pub why: String,
    /// How near the hit's file is to the asked position ([`proximity_code`]), when the request
    /// asked (`ReferencesParams::proximity`); a code this build does not know is kept as sent.
    /// Additive (LSP-07): written only when present.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proximity: Option<String>,
}

impl WirePossible {
    /// The hit's [`Proximity`], when it carries a code this build knows.
    ///
    /// Pinned by: `envelope::tests::should_read_back_every_proximity_code_when_codes_are_listed`.
    #[must_use]
    pub fn proximity(&self) -> Option<Proximity> {
        let code = self.proximity.as_deref()?;
        PROXIMITIES
            .iter()
            .copied()
            .find(|p| proximity_code(*p) == code)
    }
}

impl From<&PossibleHit> for WirePossible {
    fn from(hit: &PossibleHit) -> Self {
        Self {
            uri: DocumentUri::from(&hit.location.uri),
            range: WireRange(hit.location.range),
            reason: reason_code(hit.why.reason()).into(),
            why: hit.why.to_string(),
            proximity: hit.proximity.map(|p| proximity_code(p).into()),
        }
    }
}

/// Every [`Proximity`], nearest first.
const PROXIMITIES: [Proximity; 5] = [
    Proximity::SameFile,
    Proximity::SamePackage,
    Proximity::ImportsDeclaringType,
    Proximity::Elsewhere,
    Proximity::OtherLanguage,
];

/// The stable code of a [`Proximity`]: `same_file`, `same_package`, `imports_declaring_type`,
/// `elsewhere`, `other_language`.
///
/// Pinned by: `envelope::tests::should_read_back_every_proximity_code_when_codes_are_listed`.
#[must_use]
pub const fn proximity_code(proximity: Proximity) -> &'static str {
    match proximity {
        Proximity::SameFile => "same_file",
        Proximity::SamePackage => "same_package",
        Proximity::ImportsDeclaringType => "imports_declaring_type",
        Proximity::Elsewhere => "elsewhere",
        Proximity::OtherLanguage => "other_language",
    }
}

/// The stable code of a [`Reason`]: `receiver_type_unknown`, `overload_not_proved`, ….
///
/// Pinned by: `envelope::tests::should_give_every_reason_a_distinct_code_when_codes_are_listed`.
#[must_use]
pub const fn reason_code(reason: Reason) -> &'static str {
    match reason {
        Reason::ReceiverTypeUnknown => "receiver_type_unknown",
        Reason::OverloadNotProved => "overload_not_proved",
        Reason::NameAndArity => "name_and_arity",
        Reason::MethodReference => "method_reference",
        Reason::ImportUnresolved => "import_unresolved",
        Reason::GeneratedMember => "generated_member",
        Reason::NoClasspath => "no_classpath",
        Reason::SyntaxError => "syntax_error",
        Reason::SupertypeNotIndexed => "supertype_not_indexed",
        Reason::OtherLanguage => "other_language",
        Reason::BuildUnconfirmed => "build_unconfirmed",
        Reason::ImportedByName => "imported_by_name",
    }
}

/// How well a target is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WireTargetStatus {
    /// Bound with evidence.
    Exact,
    /// The owner type is proved, not the overload.
    Ambiguous,
    /// A status this build does not know (a newer minor's).
    #[serde(other)]
    Other,
}

/// `target`: the symbol the query resolved to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireTarget {
    /// The `SymbolId` text: `com.acme.Billing#charge(Money)`.
    pub symbol: String,
    /// How well it is known.
    pub status: WireTargetStatus,
    /// How many overloads, when ambiguous; left out otherwise.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub overloads: Option<u32>,
}

impl From<&Target> for WireTarget {
    fn from(target: &Target) -> Self {
        let (status, overloads) = match target.status {
            TargetStatus::Exact => (WireTargetStatus::Exact, None),
            TargetStatus::Ambiguous { overloads } => (WireTargetStatus::Ambiguous, Some(overloads)),
        };
        Self {
            symbol: target.symbol.to_string(),
            status,
            overloads,
        }
    }
}

/// `freshness`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireFreshness {
    /// When the pinned generation's last reconcile finished, in milliseconds since the Unix
    /// epoch; `null` before the first.
    pub synced_at: Option<u64>,
    /// Changes seen and not yet in a published generation.
    pub pending_events: u32,
}

/// `complete` and `incomplete_because` as a peer stated them: data, not a proof (module
/// documentation). `incomplete_because` is non-empty exactly when `complete` is false; a
/// message that breaks that is refused.
///
/// Pinned by: `envelope::tests::should_refuse_a_claim_when_complete_and_reasons_disagree`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(try_from = "RawClaim")]
pub struct ClaimedCompleteness {
    complete: bool,
    incomplete_because: Vec<String>,
}

#[derive(Deserialize)]
struct RawClaim {
    complete: bool,
    #[serde(default)]
    incomplete_because: Vec<String>,
}

/// Why a claim is refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ClaimError {
    /// `complete` is false and no reason is given.
    #[error("complete is false and incomplete_because is empty")]
    NoReason,
    /// `complete` is true and reasons are given.
    #[error("complete is true and incomplete_because is not empty")]
    CompleteWithReasons,
}

impl TryFrom<RawClaim> for ClaimedCompleteness {
    type Error = ClaimError;

    fn try_from(raw: RawClaim) -> Result<Self, ClaimError> {
        match (raw.complete, raw.incomplete_because.is_empty()) {
            (true, false) => Err(ClaimError::CompleteWithReasons),
            (false, true) => Err(ClaimError::NoReason),
            _ => Ok(Self {
                complete: raw.complete,
                incomplete_because: raw.incomplete_because,
            }),
        }
    }
}

impl ClaimedCompleteness {
    /// Whether the peer claimed every reference is in `exact ∪ possible`.
    #[must_use]
    pub const fn complete(&self) -> bool {
        self.complete
    }

    /// The reasons stated, in words; empty exactly when complete.
    #[must_use]
    pub fn incomplete_because(&self) -> &[String] {
        &self.incomplete_because
    }

    /// A claim that is not complete, for `first` and `more`.
    #[must_use]
    pub fn incomplete(first: &str, more: impl IntoIterator<Item = String>) -> Self {
        Self {
            complete: false,
            incomplete_because: [String::from(first)].into_iter().chain(more).collect(),
        }
    }
}

/// The claim a domain [`Completeness`] makes: the only source of a complete one besides decoding.
impl From<&Completeness> for ClaimedCompleteness {
    fn from(completeness: &Completeness) -> Self {
        Self {
            complete: completeness.is_complete(),
            incomplete_because: completeness
                .reasons()
                .iter()
                .map(ToString::to_string)
                .collect(),
        }
    }
}

/// The operation a query ran.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Operation {
    /// `jfl def`.
    Def,
    /// `jfl refs`.
    Refs,
    /// `jfl hover`.
    Hover,
    /// `jfl impls`.
    Impls,
    /// `jfl calls`.
    Calls,
    /// An operation this build does not know (a newer minor's).
    #[serde(other)]
    Other,
}

/// `query`: what was asked, the URI as the client sent it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Query {
    /// The operation.
    pub op: Operation,
    /// The file, as the client wrote it.
    pub uri: DocumentUri,
    /// The 0-based line.
    pub line: u32,
    /// The 0-based column, in `position_encoding`.
    pub col: u32,
}

/// One navigation answer on the wire (module documentation).
///
/// Pinned by: `tests/golden.rs` (`jfl.definition.response.json` and the others) and
/// `tests/properties.rs::should_decode_what_it_encodes_when_envelopes_are_generated`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireEnvelope {
    /// [`SCHEMA_VERSION`] when made by this build.
    pub schema_version: Version,
    /// The encoding of every range.
    #[serde(with = "encoding")]
    pub position_encoding: PositionEncoding,
    /// What was asked; `null` when the carrier did not say.
    pub query: Option<Query>,
    /// The view and generation.
    pub view: WireView,
    /// The target; `null` when unresolved.
    pub target: Option<WireTarget>,
    /// Hits bound with evidence, by URI and range.
    pub exact: Vec<WireExact>,
    /// The other candidates, by URI and range.
    pub possible: Vec<WirePossible>,
    /// `complete` and `incomplete_because`.
    #[serde(flatten)]
    pub completeness: ClaimedCompleteness,
    /// What the answer does not cover even when `complete`, in words (`jfl_domain::NotCovered`):
    /// code a build generates (ADR 0043). Additive (protocol 1.7): left out when empty. It narrows
    /// what `complete: true` says, so a reader that would drop it is never sent both
    /// ([`WireEnvelope::for_peer`]).
    ///
    /// Pinned by: `tests/golden.rs` (`jfl.references.response.not-covered`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub not_covered: Vec<String>,
    /// How current the view was.
    pub freshness: WireFreshness,
}

impl WireEnvelope {
    /// The likely definition of a definition's envelope, by the rule of
    /// [`Envelope::likely_definition`]. A reason this build does not know is never likely.
    ///
    /// Pinned by: `envelope::tests::should_offer_the_domain_s_likely_definition_when_an_envelope_is_read`.
    #[must_use]
    pub fn likely_definition(&self) -> &[WirePossible] {
        let few = self.possible.get(..MAX_LIKELY).unwrap_or(&self.possible);
        let each_meant = |hit: &WirePossible| hit.reason == reason_code(Reason::ImportedByName);
        let likely = self.target.is_none()
            && self.exact.is_empty()
            && (few.len() == self.possible.len() || self.possible.iter().all(each_meant))
            && few.iter().all(|hit| {
                LIKELY_REASONS
                    .iter()
                    .any(|reason| reason_code(*reason) == hit.reason)
            });
        if likely { few } else { &[] }
    }

    /// The wire form of `envelope`, in its order and encoding, with the `query` it answered.
    ///
    /// Pinned by: `tests/golden.rs::should_match_the_golden_when_every_message_is_encoded`.
    #[must_use]
    pub fn from_domain(envelope: &Envelope, query: Option<Query>) -> Self {
        let freshness = envelope.freshness();
        Self {
            schema_version: SCHEMA_VERSION,
            position_encoding: envelope.position_encoding(),
            query,
            view: WireView::from(envelope.view()),
            target: envelope.target().map(WireTarget::from),
            exact: envelope
                .exact()
                .iter()
                .map(|hit| WireExact {
                    location: WireLocation::from(hit),
                    evidence: None,
                    why: None,
                })
                .collect(),
            possible: envelope.possible().iter().map(WirePossible::from).collect(),
            completeness: ClaimedCompleteness {
                complete: envelope.complete(),
                incomplete_because: envelope
                    .incomplete_because()
                    .iter()
                    .map(ToString::to_string)
                    .collect(),
            },
            not_covered: envelope
                .not_covered()
                .iter()
                .map(ToString::to_string)
                .collect(),
            freshness: WireFreshness {
                synced_at: freshness.synced_at.map(|at| at.0),
                pending_events: freshness.pending_events,
            },
        }
    }

    /// The envelope as a peer that speaks protocol `peer` is sent it. One below
    /// [`NOT_COVERED_SINCE`] drops `not_covered` and would pass `complete: true` on alone, as if
    /// it covered generated code: it gets those words as reasons, with `complete: false`.
    /// One below [`BUILD_UNCONFIRMED_SINCE`] would send no likely definition for a reason it does not know: it
    /// gets the code of a match by name, and the same words. And so one below [`IMPORTED_BY_NAME_SINCE`] with the members
    /// of a static import, which get the code of an unproved overload, as before.
    ///
    /// Pinned by: `tests/compat.rs::should_withhold_complete_when_a_proxy_of_1_6_would_drop_what_is_not_covered` and
    /// `tests/compat.rs::should_keep_a_definition_likely_when_an_older_proxy_does_not_know_its_reason`.
    #[must_use]
    pub fn for_peer(mut self, peer: Version) -> Self {
        if peer < NOT_COVERED_SINCE && !self.not_covered.is_empty() {
            self.completeness.complete = false;
            self.completeness
                .incomplete_because
                .append(&mut self.not_covered);
        }
        let known_since = [
            (
                BUILD_UNCONFIRMED_SINCE,
                Reason::BuildUnconfirmed,
                Reason::NameAndArity,
            ),
            (
                IMPORTED_BY_NAME_SINCE,
                Reason::ImportedByName,
                Reason::OverloadNotProved,
            ),
        ];
        for (_, newer, older) in known_since.iter().filter(|(since, ..)| peer < *since) {
            let newer = reason_code(*newer);
            for hit in self.possible.iter_mut().filter(|hit| hit.reason == newer) {
                hit.reason = reason_code(*older).into();
            }
        }
        self
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn should_give_every_reason_a_distinct_code_when_codes_are_listed() {
        // given
        let reasons = [
            Reason::ReceiverTypeUnknown,
            Reason::OverloadNotProved,
            Reason::NameAndArity,
            Reason::MethodReference,
            Reason::ImportUnresolved,
            Reason::GeneratedMember,
            Reason::NoClasspath,
            Reason::SyntaxError,
            Reason::SupertypeNotIndexed,
            Reason::OtherLanguage,
            Reason::BuildUnconfirmed,
            Reason::ImportedByName,
        ];

        // when
        let mut codes: Vec<&str> = reasons.iter().map(|r| reason_code(*r)).collect();
        codes.sort_unstable();
        codes.dedup();

        // then
        assert_eq!(codes.len(), reasons.len());
    }

    #[test]
    fn should_read_back_every_proximity_code_when_codes_are_listed() {
        // given
        let hit = |code: Option<&str>| WirePossible {
            uri: DocumentUri::parse("file:///w/A.java").unwrap(),
            range: WireRange(
                Range::new(
                    jfl_domain::Position::new(0, 0),
                    jfl_domain::Position::new(0, 1),
                )
                .unwrap(),
            ),
            reason: "name_and_arity".into(),
            why: "matched by name".into(),
            proximity: code.map(Into::into),
        };

        // when
        let read: Vec<Option<Proximity>> = PROXIMITIES
            .iter()
            .map(|p| hit(Some(proximity_code(*p))).proximity())
            .collect();

        // then: each code reads back as its rank; an unknown or absent one as none
        assert_eq!(read, PROXIMITIES.map(Some));
        assert_eq!(hit(Some("next_door")).proximity(), None);
        assert_eq!(hit(None).proximity(), None);
    }

    #[test]
    fn should_offer_the_domain_s_likely_definition_when_an_envelope_is_read() {
        // given: a definition's envelope with `possible` hits of these reasons, one per line
        let envelope = |target: &str, exact: &str, reasons: &[&str]| -> WireEnvelope {
            let possible: Vec<String> = reasons
                .iter()
                .enumerate()
                .map(|(line, reason)| {
                    alloc::format!(
                        r#"{{"uri":"file:///w/P.java","range":[{line},2,{line},4],"reason":"{reason}","why":"w"}}"#
                    )
                })
                .collect();
            serde_json::from_str(&alloc::format!(
                r#"{{"schema_version":{{"major":1,"minor":0}},"position_encoding":"utf-16","query":null,"view":{{"worktree":"file:///w","head":null,"generation":1}},"target":{target},"exact":[{exact}],"possible":[{}],"complete":false,"incomplete_because":["deadline"],"freshness":{{"synced_at":null,"pending_events":0}}}}"#,
                possible.join(",")
            ))
            .unwrap()
        };
        let bound = LIKELY_REASONS.map(reason_code);
        let hit = r#"{"uri":"file:///w/E.java","range":[5,0,5,3]}"#;
        let ambiguous = r#"{"symbol":"a.P#m()","status":"ambiguous","overloads":1}"#;
        let (bound, sixth) = bound.split_at(MAX_LIKELY);
        // when
        let likely = [bound, sixth].map(|reasons| envelope("null", "", reasons));
        let imported = reason_code(Reason::ImportedByName);
        let mut mixed = [imported; MAX_LIKELY + 2];
        mixed[MAX_LIKELY + 1] = "overload_not_proved";
        let others = [
            envelope("null", "", &["name_and_arity"; MAX_LIKELY + 1]),
            envelope("null", "", &["receiver_type_unknown"]),
            envelope("null", "", &["name_and_arity", "method_reference"]),
            envelope("null", "", &["a_newer_minor_s"]),
            envelope("null", hit, bound),
            envelope(ambiguous, "", bound),
            envelope("null", "", &mixed),
        ];
        let named = envelope("null", "", &[imported; MAX_LIKELY + 2]);
        // then
        for likely in likely {
            assert!(!likely.possible.is_empty());
            assert_eq!(likely.likely_definition(), likely.possible);
        }
        for other in others {
            assert!(other.likely_definition().is_empty(), "{other:?}");
        }
        // and of those that are all meant, the first
        assert_eq!(named.likely_definition(), &named.possible[..MAX_LIKELY]);
    }

    #[test]
    fn should_refuse_a_claim_when_complete_and_reasons_disagree() {
        // given
        let cases = [
            (
                r#"{"complete":true,"incomplete_because":["deadline"]}"#,
                false,
            ),
            (r#"{"complete":false,"incomplete_because":[]}"#, false),
            (r#"{"complete":false}"#, false),
            (r#"{"complete":true,"incomplete_because":[]}"#, true),
            (r#"{"complete":true}"#, true),
            (
                r#"{"complete":false,"incomplete_because":["deadline"]}"#,
                true,
            ),
        ];

        for (text, accepted) in cases {
            // when
            let claim = serde_json::from_str::<ClaimedCompleteness>(text);

            // then
            assert_eq!(claim.is_ok(), accepted, "{text}");
        }
    }

    #[test]
    fn should_refuse_a_range_when_it_is_reversed_or_not_four_numbers() {
        // given
        let cases = [
            "[1,0,0,0]",
            "[0,0,0]",
            "[0,0,0,0,0]",
            "[-1,0,0,0]",
            "[0,0,0,4294967296]",
        ];

        for text in cases {
            // when
            let range = serde_json::from_str::<WireRange>(text);

            // then
            assert!(range.is_err(), "{text}");
        }
    }

    #[test]
    fn should_refuse_a_head_when_it_is_not_an_object_id() {
        // given
        let text = r#"{"worktree":"file:///repo","head":"3f2c","generation":1}"#;

        // when
        let view = serde_json::from_str::<WireView>(text);

        // then
        assert!(view.is_err());
    }
}
