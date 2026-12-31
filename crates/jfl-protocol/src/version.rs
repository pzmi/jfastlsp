//! Protocol and schema versions (plan §6.6, fnd §6).
//!
//! A version is a major and a minor. Minors are additive: a newer minor only adds optional fields,
//! new messages and new enum values. An older reader ignores the first two and reads a new value as
//! `other`. The closed request enums have no `other` (`crate::messages`): there a minor adds a
//! value the daemon reads, which a proxy writes only to a daemon of that minor or a newer one. So
//! two peers of one major always understand each other. **A minor never adds a member that
//! `complete` covers** (hits, or anything else that changes what `complete=true` asserts): an older
//! reader would drop it unseen and still pass `complete=true` on, which would then be wrong for it
//! (ADR 0014), unless the daemon withholds `complete` from such a reader, as for `not_covered`
//! ([`NOT_COVERED_SINCE`]). Such a change is otherwise a new major (`crate::messages` documents the rule and the test that
//! pins today's covered members). A different major is refused loudly ([`Version::check`]), never
//! misread: the handshake refuses it on connect, and every versioned result is checked before it is
//! used ([`crate::codec::decode_versioned`]).

use core::fmt;

use serde::{Deserialize, Serialize};

/// A `major.minor` version, `{"major":1,"minor":0}` on the wire.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub struct Version {
    /// Bumped by a rename, removal or retyped field: a new major and an ADR (plan §6.6).
    pub major: u16,
    /// Bumped by an added optional field, message or enum value.
    pub minor: u16,
}

/// The protocol a proxy and the daemon speak, checked by the handshake (`jfl/handshake`).
///
/// - 1.0: protocol v1 (IDX-03), and the optional members and messages added to it before any
///   release (LSP-02 to LSP-04, LSP-07), each documented as additive where it is declared.
/// - 1.1 (IDX-27): `type` read as [`SymbolFilter::Type`](crate::messages::SymbolFilter).
/// - 1.2 (LSP-11): [`ReferenceSummary::reasons`](crate::messages::ReferenceSummary::reasons).
/// - 1.3 (LSP-16): [`DidOpenParams::disk`](crate::messages::DidOpenParams::disk) and `DidChangeParams`'.
/// - 1.4 (LSP-09): [`PositionParams::whole`](crate::messages::PositionParams::whole) and
///   [`ErrorCode::Indexing`](crate::rpc::ErrorCode::Indexing) and
///   [`ErrorCode::NoList`](crate::rpc::ErrorCode::NoList), which only its answers have.
/// - 1.5 (LSP-21): [`SymbolsParams::whole`](crate::messages::SymbolsParams::whole) and
///   [`DocumentSymbolsParams::whole`](crate::messages::DocumentSymbolsParams::whole).
/// - 1.6 (PREC-04): [`WireExact::evidence`](crate::envelope::WireExact::evidence) and its `why`. An older proxy
///   drops both and reads such a hit as plain `exact`; `complete` does not rest on them.
/// - 1.7 (IDX-52): `not_covered` ([`NOT_COVERED_SINCE`]).
/// - 1.8 (PROJ-11): [`StatusResult::libraries`](crate::messages::StatusResult::libraries).
/// - 1.9 (PROJ-01): [`StatusResult::models`](crate::messages::StatusResult::models).
/// - 1.10 (PREC-21): the reason `build_unconfirmed` ([`BUILD_UNCONFIRMED_SINCE`]); `evidence` is no longer sent.
///   Two effects last as long as an older peer does. An older proxy's limit on `possible` counts these uses and can cut
///   them, which it was sent as `exact` before. And what a daemon of 1.6 to 1.9 sends with `evidence` is passed on as
///   `exact`, as that daemon means it: it says so of the hits alone, and not where such a type is the target of a list
///   or is hovered over, so a newer proxy could take back only a part.
/// - 1.11 (PREC-29): [`LibrariesStatus::named`](crate::messages::LibrariesStatus::named) and
///   [`LibrariesStatus::unread_aars`](crate::messages::LibrariesStatus::unread_aars).
/// - 1.12 (PROJ-02): [`HoverResult::to_confirm`](crate::messages::HoverResult::to_confirm).
/// - 1.13 (PREC-27): the reason `imported_by_name` ([`IMPORTED_BY_NAME_SINCE`]).
/// - 1.14 (PREC-25): [`ViewStatus::syntax_errors`](crate::messages::ViewStatus::syntax_errors).
/// - 1.15 (LSP-23): [`ReferenceSummary::unread`](crate::messages::ReferenceSummary::unread) and
///   [`ReferenceSummary::unconfirmed`](crate::messages::ReferenceSummary::unconfirmed).
///
/// A raise adds its line, with its card: two branches that take one number then conflict there, where the number alone
/// would merge (FND-21). Pinned by: `version::tests::should_end_in_this_version_and_its_card_when_a_history_is_read`.
///
/// Pinned by: `tests/compat.rs::should_decode_the_messages_of_protocol_1_0_when_this_build_speaks_a_newer_minor`.
pub const PROTOCOL_VERSION: Version = Version {
    major: 1,
    minor: 15,
};

/// The first protocol whose peers read `not_covered`
/// ([`WireEnvelope::not_covered`](crate::WireEnvelope::not_covered)); an older one is sent
/// `complete: false` instead ([`WireEnvelope::for_peer`](crate::WireEnvelope::for_peer)).
pub const NOT_COVERED_SINCE: Version = Version { major: 1, minor: 7 };

/// The first protocol whose peers know the reason `build_unconfirmed`; an older one is sent another
/// ([`WireEnvelope::for_peer`](crate::WireEnvelope::for_peer)).
pub const BUILD_UNCONFIRMED_SINCE: Version = Version {
    major: 1,
    minor: 10,
};

/// The first protocol whose peers know the reason `imported_by_name`; an older one is sent another
/// ([`WireEnvelope::for_peer`](crate::WireEnvelope::for_peer)).
pub const IMPORTED_BY_NAME_SINCE: Version = Version {
    major: 1,
    minor: 13,
};

/// The `schema_version` of every result a carrier prints (`--json`, plan §2.4): the envelope,
/// hover, symbols, diagnostics, status and sync. A reason's words (`why`, `incomplete_because`)
/// are text, not schema: rewording one moves its goldens and leaves this version alone.
///
/// - 1.0 (IDX-03): and the members added before the first carrier prints a result (the CLI, M2).
///
/// A raise adds its line, as [`PROTOCOL_VERSION`]'s does.
pub const SCHEMA_VERSION: Version = Version { major: 1, minor: 0 };

/// A peer's version whose major is not ours.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("version {theirs} is not compatible with {ours} (another major): restart the daemon")]
pub struct MajorMismatch {
    /// The version this build speaks.
    pub ours: Version,
    /// The version the peer sent.
    pub theirs: Version,
}

impl Version {
    /// `Ok` when `theirs` has our major, whatever its minor; a different major is refused.
    ///
    /// Pinned by: `version::tests::should_accept_any_minor_when_the_major_matches` and
    /// `version::tests::should_refuse_a_peer_when_its_major_differs`.
    pub const fn check(self, theirs: Self) -> Result<(), MajorMismatch> {
        if self.major == theirs.major {
            Ok(())
        } else {
            Err(MajorMismatch { ours: self, theirs })
        }
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use alloc::format;
    use alloc::vec::Vec;

    #[test]
    fn should_end_in_this_version_and_its_card_when_a_history_is_read() {
        // given: the documentation of each constant that numbers a contract
        let source = include_str!("version.rs");
        for (name, now) in [
            ("PROTOCOL_VERSION", PROTOCOL_VERSION),
            ("SCHEMA_VERSION", SCHEMA_VERSION),
        ] {
            let (before, _) = source.split_once(&format!("\npub const {name}: ")).unwrap();
            let (_, documentation) = before.rsplit_once("\n\n").unwrap();
            // when: `- 1.7 (IDX-52): …`
            let history: Vec<(Version, &str)> = documentation
                .lines()
                .filter_map(|line| line.strip_prefix("/// - ")?.split_once(' '))
                .filter_map(|(version, rest)| {
                    let (major, minor) = version.trim_end_matches(':').split_once('.')?;
                    let version = Version {
                        major: major.parse().ok()?,
                        minor: minor.parse().ok()?,
                    };
                    Some((version, rest))
                })
                .collect();
            // then
            let (last, rest) = history.last().unwrap();
            let card = rest.strip_prefix('(').and_then(|rest| rest.split_once(')'));
            assert_eq!(*last, now, "{name} was raised without a line for it");
            assert!(card.is_some_and(|(id, _)| id.contains('-')), "{rest}");
            assert!(history.is_sorted_by(|a, b| a.0 < b.0), "{history:?}");
        }
    }

    #[test]
    fn should_accept_any_minor_when_the_major_matches() {
        // given
        let ours = Version { major: 1, minor: 0 };
        let newer = Version { major: 1, minor: 7 };

        // when
        let checked = ours.check(newer);

        // then
        assert_eq!(checked, Ok(()));
    }

    #[test]
    fn should_refuse_a_peer_when_its_major_differs() {
        // given
        let ours = Version { major: 1, minor: 3 };
        let theirs = Version { major: 2, minor: 0 };

        // when
        let checked = ours.check(theirs);

        // then
        assert_eq!(checked, Err(MajorMismatch { ours, theirs }));
    }
}
