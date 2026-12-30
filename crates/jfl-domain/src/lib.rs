#![no_std]
//! Paths and URIs, positions and encodings, symbols, file summaries, cache keys, the result
//! envelope and generation policies: pure data and functions with no I/O. Role: pure.
//!
//! - [`path`], [`uri`], [`text`] (IDX-01): worktree-relative paths, `file://` URIs, and byte
//!   offsets, positions, encodings and the [`LineIndex`] that converts between them (plan §2.3).
//! - [`language`] (IDX-17): the [`Language`] every summary is tagged with.
//! - [`symbol`] (IDX-02): declaration kinds and the [`SymbolId`] text form (plan §2.1).
//! - [`summary`] (IDX-02): the compact per-file [`FileSummary`] the syntax index keeps.
//! - [`digest`] and [`keys`] (IDX-02): caller-supplied digests and the cache keys of plan §5.4.
//! - [`raised`] (FND-21): the version of a kept record, [`RaisedBy`] a card.
//! - [`envelope`] (IDX-02): the result [`Envelope`] and the [`completeness`] function (plan §2.1,
//!   ADR 0014); `complete=true` is never wrong.
//!
//! Every refusal is a typed value (fnd §4.3).

extern crate alloc;

pub mod digest;
pub mod envelope;
pub mod keys;
pub mod language;
pub mod path;
pub mod raised;
pub mod summary;
pub mod symbol;
pub mod text;
pub mod uri;

pub use digest::{Digest, KeyHasher};
pub use envelope::{
    ALLOWANCE_CUT_PROOF, AccessorUses, CLASSES_MAY_BE_CHANGED, Completeness, DEADLINE_CUT_PROOF,
    Envelope, EnvelopeParts, Evidence, Freshness, Generation, IncompleteReason, IndexState,
    IndexStateError, LIKELY_REASONS, LOCAL_CLASSES_UNFOLLOWED, Location, MAX_LIKELY,
    MEMBERS_UNPLACED, ModuleIndex, ModuleName, ModuleNameError, NAMED_IN_UNINDEXABLE,
    NOT_SEARCHED_YET, NotCovered, ObjectId, ObjectIdError, PossibleHit, Premise, Progress,
    Proximity, RESULTS_CAPPED, Reason, SYMBOLS_UNADDRESSED, Target, TargetStatus, UnheardKind,
    UnixMillis, View, Why, completeness,
};
pub use keys::{
    EnvironmentInputs, EnvironmentKey, JdkIdentity, SemanticKey, SyntaxInputs, SyntaxKey,
};
pub use language::Language;
pub use path::{PathError, RelPath};
pub use raised::RaisedBy;
pub use summary::{
    Arity, DeclId, Declaration, DeclarationInput, FileSummary, Import, ListRef, LocalType,
    Modifiers, RefShape, ReferenceSite, Span, StrId, SummaryBuilder, SummaryError, SummaryParts,
    last_segment,
};
pub use symbol::{
    DeclKind, MemberId, SymbolError, SymbolId, TypeParam, erase_parameter_type,
    erase_parameter_type_with, parameter_type_base,
};
pub use text::{
    ByteOffset, ByteRange, CliPosition, CliPositionError, LineIndex, Position, PositionEncoding,
    PositionError, Range, Sweep,
};
pub use uri::{FileUri, UriError};

/// A trial of a red candidate: this file is not formatted on purpose.
const   _TRIAL_OF_A_RED_CANDIDATE :  ()  =  ( ) ;
