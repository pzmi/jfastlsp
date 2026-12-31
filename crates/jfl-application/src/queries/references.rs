//! `jfl refs` (IDX-11; plan §2.1, §2.2; ADR 0014): every place the target of a position is used,
//! over the pinned generation.
//!
//! **`possible` is a superset by name, never by proof.** The candidates are every reference site
//! of the view (the request's whole worktree before M3, plan §2.1) whose simple name is the
//! target's, read from each indexed summary's own sites (never from a name list: IDX-08's
//! store keeps one beside declarations-only summaries for the large tier, and it is not checked
//! against the sites, so nothing here reads it). Comments and string literals hold no site (the
//! extractor's rule), so they never appear. Only what Java rules out with no name resolution is
//! left out, each rule one line in the language's `may_use` and `reach`
//! ([`NameResolver::may_use`], [`NameResolver::reach`]; Java's in `jfl-lang-java`'s `references.rs`):
//! - a site whose shape cannot use the target's kind (a call of a type or a field, `new` of a
//!   method or a field, a type use or an annotation of a method);
//! - a call or creation whose argument count no parameter list of the target accepts (JLS
//!   15.12.2: no default arguments; a variable-arity method takes all but its last or more);
//! - any site outside the file of a `private` target (JLS 6.6.1: only within the top-level type
//!   around the declaration, which is in that file), and outside the package of a
//!   package-private one (no access modifier written or implied).
//!
//! A type is also named in imports, as its file's language reads them
//! ([`NameResolver::imports_naming`]; Java: the segments of an import before its last,
//! `import a.Outer.Inner;`, `import static a.Type.member;`, which the extractor keeps no site
//! for): such an import of the name is a candidate, its segments found in its text (javac binds
//! them; the differential found the gap).
//!
//! A site the syntax-tree resolver proves bound to the target ([`NameResolver::prove`], the allowlist of
//! IDX-10, checked against javac) is `exact`; every other candidate is `possible` with its reason,
//! including a site proved bound to another declaration: the superset does not lean on the proofs. One that is bound
//! to it given a premise about the build ([`Snapshot::unconfirmed`]) is `possible`, and its reason says so. Pinned by
//! `jfl-composition`'s `tests/definitions/layout.rs::should_list_a_use_as_possible_when_the_layout_alone_binds_it`.
//! A proof cut short by the deadline only leaves the site `possible`, saying so in its reason
//! ("the deadline cut its proof short"), so it costs precision, never completeness: the
//! implementations query follows the same rule. The proofs have an allowance of their own
//! ([`QueryConfig::proofs_allowance`]), spent on the nearest files first: a site of a file it does not reach is
//! `possible` too, and says so ("not checked: nearer files used up the allowance for proofs"). Pinned by
//! `jfl-composition`'s `tests/definitions/references.rs::should_keep_a_site_possible_saying_why_when_the_deadline_cuts_its_proof`.
//!
//! **A field's generated accessors** (Lombok's): their calls are in no name of the field's, so they are looked for by theirs, and each that
//! a definition leads to the field from is `possible` (`accessor_calls.rs`). LSP sends them
//! before the field's own uses that are not proved (`jfl-adapter-lsp`'s `translate::references`).
//!
//! **`complete`** (plan §2.1) starts from the pin (every file of the worktree indexed and fresh,
//! no pending change, a watched view) and is withdrawn, each with its reason, when:
//! - the target is not one declaration (`TargetUnresolved`: the cursor's binding is not proved;
//!   every site of the name is then `possible`), or bound given a premise about the build
//!   (`TargetUnconfirmed`, ADR 0049: the list is then of the likely target, and nothing in it is `exact`);
//! - the target may be used without its name (`ImplicitUses`, [`NameResolver::implicit_uses`]; any method when a file
//!   may put an interface on an object, [`Snapshot::makes_proxies`]): a method a type
//!   outside the index may declare too (a library supertype's, `Object`'s: implicit calls,
//!   callers outside the view) or that a type below lends to another supertype (IDX-53), a record component or its accessor (record patterns), a
//!   constructor a zero-argument call reaches (a subclass's implicit `super()`) or of an enum
//!   (its constants), an annotation's `value` element;
//! - the target is a field with generated accessors, whose uses are not all found (`AccessorUses`), with their names;
//! - files of other JVM languages can see the target and may use it where no name of theirs says so
//!   (`OtherLanguageSources`, IDX-34), among them every file that names a type a method is inherited by, since
//!   a class of its own may lend the method to another supertype ([`NameResolver::heirs`], IDX-55): the syntax index reads only `.java` (plan §1.4), so such a use is
//!   in neither list. A use a Kotlin, Groovy or Scala file does name is `possible`, at each place of the
//!   name (`others.rs`); [`crate::other_names`] says which files are which, and build scripts and
//!   `buildSrc`'s sources count only for a target in build logic;
//! - a tool of the build may change classes of the view while they are compiled, and what the target is does not say that
//!   every use of it is written all the same (`ClassesMayBeChanged`, PREC-22; [`written_in_an_altered_view`]);
//! - code that a known annotation processor generates may use the target itself, which no file of
//!   the view would show (`GeneratedSourcesUnknown`; `generators.rs` says when). Any other
//!   target of a view with such a processor has it said beside the answer
//!   ([`jfl_domain::NotCovered`]), since `complete` covers the view's files (ADR 0043);
//! - the target's top-level type is declared twice in the view (`TargetDeclaredTwice`): source
//!   sets are not told apart, so its `exact` sites are left `possible` too;
//! - the scan, the reads or the search for uses without a name passed the deadline (`deadline`; the last leaves
//!   no hit out, so a carrier still sends the list: [`Missed`]), a candidate's file moved on since the
//!   pin (`ModuleStale`), more sites matched than [`QueryConfig::references_limit`]
//!   (`ResultsCapped`), or `possible` was left out on request (`PossibleLeftOut`).
//!
//! A file of the view that had a syntax error when summarised (`FileSummary::syntax_errors`,
//! kept in the store too) withdraws it as well (`SyntaxErrors`): the parser's error recovery may
//! have lost its sites.
//!
//! **Proximity** (LSP-07): asked with [`ReferencesQuery::proximity`], each `possible` hit says how
//! near its file is to the asked one ([`Proximity`]), for a carrier that sends only the nearest;
//! asked for or not, the proofs are made in that order;
//! an order, never a filter (`Near`); a hit in another language's file comes after every Java one. Pinned by `jfl-composition`'s
//! `tests/definitions/references.rs::should_rank_possible_references_by_proximity_when_asked`.
//!
//! Pinned by: `jfl-composition`'s `tests/definitions/references.rs` (javac's bindings of the
//! fixture projects within `exact ∪ possible`, `exact` within them; and the completeness oracle of
//! ver §7.2) and `jfl-lang-java`'s `tests/queries.rs` (each reason, the goldens).

use std::collections::BTreeMap;
use std::sync::Arc;

use jfl_domain::{
    ALLOWANCE_CUT_PROOF, AccessorUses, ByteRange, Completeness, DEADLINE_CUT_PROOF, DeclKind,
    Declaration, Envelope, EnvelopeParts, IncompleteReason, Language, Location, Modifiers,
    ModuleName, NotCovered, Position, PositionEncoding, PossibleHit, Premise, Progress, Proximity,
    Reason, RefShape, ReferenceSite, Target, TargetStatus, Why,
};

use super::accessor_calls::Calls;
use super::generators;
use super::others::Look;
use super::snapshot::{Cursor, Hit, ListCounts, Lookup, Outcome, Snapshot};
use super::{
    Bind, Bound, Deadline, Facts, FileText, Pinned, QueryCache, QueryConfig, QueryError,
    READS_IN_FLIGHT, Sources, Unbound, bind, convert, facts_of,
};
use crate::other_names::{TypeNames, is_method};
use crate::resolver::{Heirs, NameResolver, NameResolvers, Proof, Reach};
use crate::source_tree::Lenders;
use crate::view_service;

/// What a references query asks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ReferencesQuery {
    /// Where: the declaration's name, or a use of it.
    pub position: Position,
    /// Leave `possible` out (`jfl refs --exact-only`); the answer then says how many were left
    /// out (`PossibleLeftOut`), since `exact` alone holds every reference only by chance.
    pub exact_only: bool,
    /// List the target's own declaration in `exact` too (LSP's `includeDeclaration`).
    pub include_declaration: bool,
    /// Say how near each `possible` hit's file is to the asked position ([`Proximity`]), for a
    /// carrier that sends only the nearest (LSP-07's `referencesLimit`).
    pub proximity: bool,
}

/// A declaration's reference summary for hover (plan §2.2): `12 exact, 3 possible, complete`. Hover checks the candidates in the
/// declaration's own file alone, unless it can say the numbers of a list that was asked for before.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReferenceCounts {
    /// References bound with evidence.
    pub exact: u32,
    /// Other candidates.
    pub possible: u32,
    /// Those of `possible` in other files, which nobody checked.
    pub unread: u32,
    /// Those of `possible` that only the build has to confirm, of the checked ones.
    pub unconfirmed: u32,
    /// Whether `exact ∪ possible` holds every reference.
    pub complete: bool,
    /// Why not, when not: the counts' own reasons, which the definition's (hover's status line) may
    /// lack. A module they name is the hover's own, since before the project model a view is one.
    pub reasons: Vec<CountsReason>,
    /// What the counts do not cover, whether `complete` or not.
    pub not_covered: Vec<NotCovered>,
}

/// One reason a declaration's counts are incomplete.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountsReason {
    /// The reason.
    pub reason: IncompleteReason,
    /// Whether asking again soon may settle it ([`IncompleteReason::passes`]).
    pub passing: bool,
}

impl ReferenceCounts {
    /// The counts of a references answer, from a view with this `progress`
    /// ([`crate::view_service::Answer::progress`]).
    ///
    /// Pinned by: `jfl-lang-java`'s `tests/queries.rs::should_say_which_reasons_pass_when_the_counts_are_incomplete`
    /// and `::should_call_unseen_changes_lasting_when_the_view_cannot_be_certified`.
    #[must_use]
    pub fn of(envelope: &Envelope, progress: Progress) -> Self {
        let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        Self {
            exact: count(envelope.exact().len()),
            possible: count(envelope.possible().len()),
            unread: 0,
            unconfirmed: count(waiting(envelope.possible())),
            complete: envelope.complete(),
            reasons: envelope
                .incomplete_because()
                .iter()
                .map(|reason| CountsReason {
                    passing: reason.passes(envelope.incomplete_because(), progress),
                    reason: reason.clone(),
                })
                .collect(),
            not_covered: envelope.not_covered().to_vec(),
        }
    }
}

/// How many of the hits only the build has to confirm.
fn waiting(possible: &[PossibleHit]) -> usize {
    let waits = |hit: &&PossibleHit| hit.why.reason() == Reason::BuildUnconfirmed;
    possible.iter().filter(waits).count()
}

impl core::fmt::Display for ReferenceCounts {
    /// `12 exact, 3 possible, complete` or `… incomplete`.
    ///
    /// Pinned by: `jfl-lang-java`'s `tests/queries.rs::should_count_a_declaration_s_references_when_hovering_its_name`.
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        write!(
            f,
            "{} exact, {} possible, {}",
            self.exact,
            self.possible,
            if self.complete {
                "complete"
            } else {
                "incomplete"
            }
        )
    }
}

/// `jfl refs` (plan §2.2): the references of what the name at `position` of the request's file
/// binds to (module documentation).
///
/// Pinned by `jfl-lang-java`'s `tests/queries.rs` and `jfl-composition`'s `tests/definitions/references.rs`.
pub async fn references<S: Sources, D: Deadline>(
    pinned: &Pinned<'_>,
    sources: &S,
    query: ReferencesQuery,
    encoding: PositionEncoding,
    config: &QueryConfig,
    deadline: &D,
    cache: &QueryCache,
) -> Result<Envelope, QueryError> {
    references_listed(pinned, sources, query, encoding, config, deadline, cache)
        .await
        .map(|listed| listed.envelope)
}

/// [`references`], and what its lists are known to miss.
pub async fn references_listed<S: Sources, D: Deadline>(
    pinned: &Pinned<'_>,
    sources: &S,
    query: ReferencesQuery,
    encoding: PositionEncoding,
    config: &QueryConfig,
    deadline: &D,
    cache: &QueryCache,
) -> Result<Listed, QueryError> {
    let position = query.position;
    match bind(pinned, sources, position, encoding, config, deadline, cache).await? {
        Bind::Bound(bound) => {
            let asked = Asked {
                query,
                counts_only: false,
            };
            let found = collect(pinned, sources, encoding, config, asked, deadline, &bound).await;
            Ok(Listed {
                envelope: found.envelope,
                missed: found.missed,
            })
        }
        Bind::Early(completeness, _, why) => Ok(Listed {
            envelope: Envelope::new(parts(pinned, encoding, completeness)),
            missed: Missed::Unbound(why),
        }),
    }
}

/// What the references of a position can be looked for by ([`references_name`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ListName {
    /// The simple name that every reference is written with: a file that does not write it holds none
    /// ([`crate::ViewService::unread_naming`]).
    Name(String),
    /// A field's that may have generated accessors: any file may hold one. A call of an accessor is a reference only where its
    /// definition leads to the field, and what that takes (the types above the class, those below, the one that gives a value its
    /// type) is written in files that name neither the field nor an accessor.
    Accessed {
        /// The field's own name, where another file can use the field itself.
        field: Option<String>,
        /// The names of the accessors that another file can call, once every file is read.
        accessors: Vec<String>,
    },
    /// No file but the declaration's can hold one (a `private` target that has no accessor for others).
    FileOnly,
    /// Not known, and why: any file may hold one.
    Unknown(Unbound),
}

impl ListName {
    /// What a list of `exact` hits alone is looked for by: a call of an accessor is never one, so nothing waits for those.
    ///
    /// Pinned by: `jfl-composition`'s
    /// `daemon::views::tests::should_wait_for_every_file_when_the_references_of_a_field_with_accessors_are_asked`.
    #[must_use]
    pub fn of_exact(self) -> Self {
        match self {
            Self::Accessed { field, .. } => field.map_or(Self::FileOnly, Self::Name),
            name => name,
        }
    }
}

/// What the references of what is at `position` are looked for by.
///
/// Pinned by: `jfl-lang-java`'s `tests/queries.rs::should_name_what_other_files_write_when_references_are_asked_at_a_position`.
pub async fn references_name<S: Sources, D: Deadline>(
    pinned: &Pinned<'_>,
    sources: &S,
    position: Position,
    encoding: PositionEncoding,
    config: &QueryConfig,
    deadline: &D,
    cache: &QueryCache,
) -> Result<ListName, QueryError> {
    let bound = match bind(pinned, sources, position, encoding, config, deadline, cache).await? {
        Bind::Bound(bound) => bound,
        Bind::Early(_, _, why) => return Ok(ListName::Unknown(why)),
    };
    let (target, name) = target_name(&bound);
    let snapshot = &*bound.snapshot;
    let rules = target
        .and_then(|hit| snapshot.file(hit.file))
        .and_then(|f| bound.resolvers.resolver(f.summary.language()));
    let lookup = Lookup::new(snapshot, None);
    let known = target.zip(rules);
    let only_here = known.is_some_and(|(hit, rules)| rules.reach(&lookup, hit) == Reach::File);
    let accessors = known.map(|(hit, rules)| lookup.granting(|given| rules.accessors(given, hit)));
    Ok(match accessors.filter(|accessors| accessors.possible) {
        Some(accessors) => ListName::Accessed {
            field: (!only_here).then_some(name),
            accessors: super::accessor_calls::names_elsewhere(&accessors.members),
        },
        None if only_here => ListName::FileOnly,
        None => ListName::Name(name),
    })
}

/// The target: the declaration under the cursor, or what a use is proved bound to, or would be if the build confirmed it
/// ([`Bound::unconfirmed`]), and the name its references are written with (the use's own when there is none).
fn target_name(bound: &Bound) -> (Option<Hit>, String) {
    let snapshot = &*bound.snapshot;
    let at = |hit: Hit| {
        snapshot
            .file(hit.file)
            .zip(snapshot.decl(hit))
            .map(|(f, d)| (hit, f.summary.str(d.name).to_owned()))
    };
    // A binding names a declaration of the snapshot it was made over; were it not there, the use's own
    // name is still what to look for.
    let target = match (bound.cursor, &bound.outcome) {
        (Cursor::Declaration(decl), _) => at(Hit {
            file: bound.request_file,
            decl,
        }),
        (Cursor::Site(_), Outcome::Exact(hit)) => at(*hit),
        (Cursor::Site(_), _) => bound.unconfirmed().and_then(|(hit, _)| at(hit)),
    };
    match (target, bound.cursor) {
        (Some((hit, name)), _) => (Some(hit), name),
        (None, Cursor::Site(site)) => {
            let file = snapshot.file(bound.request_file);
            let name = file.map(|f| f.summary.str(site.name).to_owned());
            (None, name.unwrap_or_default())
        }
        (None, Cursor::Declaration(_)) => (None, String::new()),
    }
}

/// What a list query found: the answer, and why its lists miss hits, for a carrier that shows the lists
/// alone (`jfl lsp`, LSP-09).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    /// The answer.
    pub envelope: Envelope,
    /// What its lists miss.
    pub missed: Missed,
}

/// What a list misses that it knows of. The answer's reasons say more: what is only not certain to be
/// whole (a partly indexed view, implicit uses, files of other languages) leaves nothing out that is known.
/// No default: each way out of a list query says which it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Missed {
    /// Nothing: every file that holds a hit was scanned and read.
    Nothing,
    /// The deadline passed before every file that holds a hit was scanned or read.
    Deadline,
    /// How many files that hold a hit moved on since the pin.
    Stale(u32),
    /// Everything: what the position names was not bound, so nothing was looked for.
    Unbound(Unbound),
    /// Everything: what the position names is declared in no indexed source, and nothing was found by its
    /// name (implementations).
    NotDeclared,
    /// No implementation was found, and so many files of other languages are seen to extend a type of the name asked
    /// about, or of one below it: "none" would probably be wrong (LSP-22).
    OtherLanguages(u32),
    /// A search did not find the very name asked for, and files not read yet may declare it (LSP-21).
    Unindexed,
    /// A search found nothing, and so many files that are not searched, or not in full, may write the name:
    /// they are in another language, do not parse or cannot be indexed (LSP-21).
    Unsearched(u32),
    /// Everything: so many declarations match, and none has a symbol identity to list it by (LSP-21).
    Unaddressed(u32),
    /// Everything: the query is over [`MAX_QUERY_BYTES`](super::MAX_QUERY_BYTES), and nothing is matched with
    /// it (LSP-21).
    QueryTooLong,
}

impl Missed {
    /// What a query that looked for hits missed: the deadline left hits out (`hits_missing`), `stale` files
    /// moved on.
    pub(super) const fn of(hits_missing: bool, stale: u32) -> Self {
        match (hits_missing, stale) {
            (true, _) => Self::Deadline,
            (false, 0) => Self::Nothing,
            (false, stale) => Self::Stale(stale),
        }
    }
}

pub(super) fn parts(
    pinned: &Pinned<'_>,
    encoding: PositionEncoding,
    completeness: Completeness,
) -> EnvelopeParts {
    EnvelopeParts {
        view: pinned.view(),
        target: None,
        exact: Vec::new(),
        possible: Vec::new(),
        completeness,
        freshness: pinned.freshness,
        position_encoding: encoding,
    }
}

/// How often the scan reads the deadline, in files.
const SCAN_DEADLINE_EVERY: usize = 256;

/// One candidate: its file in the snapshot and what was found there.
#[derive(Debug, Clone, Copy)]
struct Candidate {
    file: u32,
    found: Found,
}

/// What a candidate is.
#[derive(Debug, Clone, Copy)]
enum Found {
    /// A reference site of the name.
    Site(ReferenceSite),
    /// An import that may name the target in a segment ([`NameResolver::imports_naming`];
    /// Java: `import a.Outer.Inner;`, `import static a.Type.member;`): the extractor keeps only an
    /// import's last segment as a site, so this is the whole import and the segments are found
    /// in its text.
    Import(ByteRange),
}

/// What the proofs of one candidate file gave: per candidate of it (in order) the declaration the
/// resolver proved.
struct Proved {
    file: u32,
    proofs: Vec<Option<Proof>>,
    /// Per candidate (in order), what kept it from being checked for a proof, as its detail says it.
    cut_proofs: Vec<Option<&'static str>>,
}

/// Whether every use of `target` stands in a file under its name though AspectJ may give classes of the view members and
/// supertypes ([`Snapshot::is_altered`]). `false` for every doubt, a kind of declaration that is not named here and any other
/// tool: a plugin of javac may put a use anywhere.
///
/// **What has to hold:** a file writes the target's name wherever the target is used, and nothing uses it unwritten. The first
/// is so of whatever Java has a name for, but for what the woven code itself calls (a `@DeclareMixin` factory, the class of a
/// `defaultImpl`: plan §2.1): the aspect that adds is a file of the view too, one in AspectJ's own syntax withdraws
/// `complete` by itself, and that a site means something else is proved by no class that may be changed. The second can fail in
/// two ways, both by a class that comes to be below the target's type, or is and gets one more type above it:
/// - `class Job extends Base {}` made to implement `AutoCloseable` lends it `Base.close()`, which `try` then calls
///   (`lent.rs` finds what the files show of this);
/// - the `super(1)` of a class made to extend `Base` calls `Base(int)`, by another class's name.
///
/// So it holds of a type, a field, an enum constant and an annotation's element, which has no body to lend, all used by name
/// alone (`@A(x)` apart, as in any view); of a method that no other type has as its
/// own, `static` or `private`; and of any method and constructor of a type that no class can be below, unless that type is
/// itself one that may be changed. A type above that one is looked at by [`NameResolver::implicit_uses`].
///
/// Pinned by: `jfl-composition`'s
/// `tests/definitions/class_tools.rs::should_keep_a_list_complete_when_every_use_is_written_though_aspectj_changes_classes`.
fn written_in_an_altered_view(snapshot: &Snapshot, target: Hit) -> bool {
    let Some(d) = snapshot.decl(target) else {
        return false;
    };
    if !snapshot.altered_by_aspectj_alone() {
        return false;
    }
    let none_below = || {
        let owner = d
            .parent
            .and_then(|decl| snapshot.decl(Hit { decl, ..target }));
        !snapshot.is_altered(target.file)
            && owner.is_some_and(|owner| {
                matches!(owner.kind, DeclKind::Enum | DeclKind::Record)
                    || (owner.kind == DeclKind::Class && owner.modifiers.contains(Modifiers::FINAL))
            })
    };
    match d.kind {
        DeclKind::Class
        | DeclKind::Interface
        | DeclKind::Enum
        | DeclKind::Record
        | DeclKind::Annotation
        | DeclKind::Field
        | DeclKind::EnumConstant
        | DeclKind::AnnotationElement => true,
        DeclKind::Method => {
            d.modifiers.contains(Modifiers::STATIC)
                || d.modifiers.contains(Modifiers::PRIVATE)
                || none_below()
        }
        DeclKind::Constructor => none_below(),
        DeclKind::RecordComponent => false,
    }
}

/// The references of `bound`'s target (module documentation).
pub(super) async fn collect<S: Sources, D: Deadline>(
    pinned: &Pinned<'_>,
    sources: &S,
    encoding: PositionEncoding,
    config: &QueryConfig,
    asked: Asked,
    deadline: &D,
    bound: &Bound,
) -> Collected {
    let Asked { query, counts_only } = asked;
    let snapshot = &*bound.snapshot;
    let completeness = super::syntax_errors(pinned.answer.completeness.clone(), snapshot);
    let mut completeness = bound.of_a_list(completeness);
    let (target, name) = target_name(bound);
    if !target.is_some_and(|hit| written_in_an_altered_view(snapshot, hit)) {
        completeness = super::class_tools(completeness, snapshot);
    }
    let declaration: Option<&Declaration> = target.and_then(|hit| snapshot.decl(hit));
    if target.is_none() {
        completeness = completeness.and(IncompleteReason::TargetUnresolved);
    }
    let resolvers: &dyn NameResolvers = &*bound.resolvers;
    // The target's language: its access rules, its shapes and argument counts, its implicit uses.
    let rules: Option<&dyn NameResolver> = target
        .and_then(|hit| snapshot.file(hit.file))
        .and_then(|f| resolvers.resolver(f.summary.language()));
    let lookup = Lookup::new(snapshot, Some(deadline));
    // The scan: every site of the name the target's kind and parameters allow.
    let mut candidates: Vec<Candidate> = Vec::new();
    let mut capped = false;
    // Set only where the deadline leaves hits out of the list, which a carrier then refuses to send
    // ([`Missed::of`]); a deadline that only leaves an answer less certain has a flag of its own.
    let mut hits_missing = false;
    // Whether the deadline cut the search for uses without a name: the list has every hit there is, and
    // whether it is all of the target's uses is not known.
    let mut unnamed_unknown = false;
    // The resolver that reads imports, looked up once per run of files of one language rather
    // than once per file.
    let mut readers: Option<(Language, Option<&dyn NameResolver>)> = None;
    let reach = match (target, declaration, rules) {
        (Some(hit), Some(_), Some(rules)) => rules.reach(&lookup, hit),
        _ => Reach::View,
    };
    let only_file = match (target, reach) {
        (Some(hit), Reach::File) => Some(hit.file),
        _ => None,
    };
    let only_package: Option<&str> = match (target, reach) {
        (Some(hit), Reach::Package) => Some(
            snapshot
                .file(hit.file)
                .and_then(|f| f.summary.package())
                .unwrap_or(""),
        ),
        _ => None,
    };
    // The calls of the accessors that generated code gives a field, by their names; hover counts none, and none is `exact`.
    let mut calls = match (target, declaration, rules) {
        (Some(hit), Some(_), Some(rules)) => {
            Calls::of(rules, &Lookup::new(snapshot, Some(deadline)), hit)
        }
        _ => None,
    };
    let accessors = calls.as_ref().map(Calls::names);
    let has_accessors = accessors.is_some();
    let called_elsewhere = calls.as_ref().map_or_else(Vec::new, Calls::names_elsewhere);
    let left_out = counts_only || query.exact_only;
    if left_out {
        calls = None;
    }
    'files: for (at, f) in snapshot.files().iter().enumerate() {
        if at % SCAN_DEADLINE_EVERY == SCAN_DEADLINE_EVERY - 1 && deadline.passed() {
            hits_missing = true;
            break;
        }
        let Ok(file) = u32::try_from(at) else {
            break;
        };
        if let Some(looked_for) = &mut calls {
            looked_for.scan(file, f);
        }
        if only_file.is_some_and(|only| only != file)
            || only_package.is_some_and(|only| f.summary.package().unwrap_or("") != only)
        {
            continue;
        }
        for site in f.summary.references() {
            if f.summary.str(site.name) != name {
                continue;
            }
            if let (Some(hit), Some(_)) = (target, declaration)
                && rules.is_some_and(|rules| !rules.may_use(&lookup, hit, site))
            {
                continue;
            }
            if candidates.len() == config.references_limit {
                capped = true;
                break 'files;
            }
            candidates.push(Candidate {
                file,
                found: Found::Site(*site),
            });
        }
        // A type is also named in imports, as the file's language reads them (Java: by their
        // qualifiers, which javac binds). A file with no resolver has no import read: its facts
        // are unknown, so the answer is incomplete anyway (`Generator::Unknown`).
        let reader = if declaration.is_none_or(|d| d.kind.is_type()) {
            let language = f.summary.language();
            match readers {
                Some((seen, reader)) if seen == language => reader,
                _ => {
                    let reader = resolvers.resolver(language);
                    readers = Some((language, reader));
                    reader
                }
            }
        } else {
            None
        };
        if let Some(reader) = reader {
            for range in reader.imports_naming(&f.summary, &name) {
                if candidates.len() == config.references_limit {
                    capped = true;
                    break 'files;
                }
                candidates.push(Candidate {
                    file,
                    found: Found::Import(range),
                });
            }
        }
    }
    // The files of other languages that name the target: their places are candidates too.
    let subject = target
        .and_then(|hit| snapshot.file(hit.file))
        .map_or(&pinned.answer.path, |f| &f.path);
    let mention = target
        .and_then(|hit| snapshot.file(hit.file))
        .zip(declaration)
        .map(|(f, d)| super::named_target(&f.summary, d));
    let room = config.references_limit.saturating_sub(candidates.len());
    // Per file: its text (the request's own already read), and the proofs of its provable sites.
    // Counting for hover reads only the request's own file: the others' candidates are counted
    // as `possible` unread.
    let read_here = |file: u32| !counts_only || file == bound.request_file;
    let mut unread = candidates.iter().filter(|c| !read_here(c.file)).count();
    candidates.retain(|c| read_here(c.file));
    let mut by_file: BTreeMap<u32, Vec<ReferenceSite>> = BTreeMap::new();
    for c in &candidates {
        let sites = by_file.entry(c.file).or_default();
        if let Found::Site(site) = c.found {
            sites.push(site);
        }
    }
    if let Some(hit) = target
        && read_here(hit.file)
    {
        by_file.entry(hit.file).or_default();
    }
    let root = &pinned.answer.view;
    let job = Job {
        snapshot,
        sources,
        deadline,
        bound,
        root,
        target,
    };
    // Every text first, then the places in other languages' files, and the proofs with the time that is
    // left: a text not read loses hits, a proof not made only leaves one `possible` (LSP-09).
    let wanted = by_file.keys().filter(|file| **file != bound.request_file);
    let wanted = wanted.filter_map(|&file| {
        let f = snapshot.file(file)?;
        Some((usize::try_from(file).ok()?, &f.path, &f.key))
    });
    let (read, mut stale, unread_texts) =
        super::read_texts(root, wanted.collect(), sources, deadline).await;
    hits_missing |= unread_texts;
    let mut texts: BTreeMap<u32, Arc<FileText>> = read
        .into_iter()
        .filter_map(|(file, text)| Some((u32::try_from(file).ok()?, text)))
        .collect();
    if by_file.contains_key(&bound.request_file) {
        texts.insert(bound.request_file, Arc::clone(&bound.own));
    }
    let mut elsewhere = Vec::new();
    if let Some(mention) = &mention {
        let others = snapshot.others().seeing(subject);
        if counts_only {
            let named = others.map(|file| file.names().places(mention));
            let named = named.fold(0, u32::saturating_add);
            let named = usize::try_from(named).unwrap_or(usize::MAX);
            capped |= named > room;
            unread = unread.saturating_add(named.min(room));
        } else {
            let look = Look {
                root,
                encoding,
                sources,
                deadline,
                ranked: query.proximity,
            };
            let found = look.places(others, mention, room).await;
            elsewhere = found.hits;
            stale = stale.saturating_add(found.stale);
            hits_missing |= found.cut;
            capped |= found.capped;
        }
    }
    let near = Near::new(snapshot, resolvers, bound.request_file, target);
    let ranks: BTreeMap<u32, Proximity> = by_file
        .keys()
        .filter_map(|&file| Some((file, near.of(file)?)))
        .collect();
    let proximity = |file: u32| ranks.get(&file).copied().filter(|_| query.proximity);
    let mut work: Vec<Work> = by_file
        .into_iter()
        .map(|(file, sites)| job.work(file, texts.get(&file), sites))
        .collect();
    work.sort_by_key(|work| (ranks.get(&work.file).copied(), work.file));
    let sizes = work
        .iter()
        .map(|work| Some(work.provable.as_ref()?.0.text.len()));
    let (reached, spent) = within(sizes, config.proofs_allowance);
    for (work, reached) in work.iter_mut().zip(reached) {
        work.reached = reached;
    }
    let proved = view_service::bounded(READS_IN_FLIGHT, work, |work| job.prove(work)).await;
    let mut proofs: BTreeMap<u32, Vec<Option<Proof>>> = BTreeMap::new();
    let mut cut_proofs: BTreeMap<u32, Vec<Option<&'static str>>> = BTreeMap::new();
    for r in proved {
        proofs.insert(r.file, r.proofs);
        cut_proofs.insert(r.file, r.cut_proofs);
    }
    // The calls of a field's accessors, with what the proofs left of the time and the allowance.
    let led = match calls {
        Some(calls) => {
            let allowance = config.proofs_allowance.saturating_sub(spent);
            let near = &near;
            let bounds = (allowance, room);
            job.led(calls, &mut texts, |file| near.of(file), bounds)
                .await
        }
        None => super::accessor_calls::Found::default(),
    };
    stale = stale.saturating_add(led.stale);
    capped |= led.capped;
    let mut files_calling = 0;
    if let Some(members) = accessors {
        if !left_out {
            files_calling = snapshot.others().calling(subject, &called_elsewhere);
        }
        let missing = if left_out {
            AccessorUses::All
        } else {
            AccessorUses::Unclear { unread: led.unread }
        };
        completeness = completeness.and(IncompleteReason::AccessorUses { members, missing });
    }
    if led.late {
        // The field's own uses are all there, so the list is still sent.
        completeness = completeness.deadline();
    }
    let twice = target.is_some_and(|hit| snapshot.declared_twice(hit));
    // The candidates, located: exact when proved bound to the target, else possible.
    let mut exact: Vec<Location> = Vec::new();
    // What keeps every hit from being `exact`: which declaration was asked about is itself not confirmed.
    let unconfirmed = bound.unconfirmed().map(|(_, premise)| premise);
    let mut possible: Vec<PossibleHit> = Vec::new();
    for call in led.calls {
        let at = locate(snapshot, root, &texts, call.file, call.site.range, encoding);
        possible.extend(at.map(|location| PossibleHit {
            location,
            why: Why::with_detail(Reason::GeneratedMember, &call.how),
            proximity: near.of(call.file).filter(|_| query.proximity),
        }));
    }
    let mut seen: BTreeMap<u32, usize> = BTreeMap::new();
    let mut unlocated = false;
    let mut imported: Option<(u32, ByteRange)> = None;
    for c in &candidates {
        let Found::Import(import) = c.found else {
            continue;
        };
        // One import may be here more than once; its text gives all of its segments at once.
        if imported.replace((c.file, import)) == Some((c.file, import)) {
            continue;
        }
        let Some(text) = texts.get(&c.file) else {
            continue;
        };
        let segments = resolvers
            .resolver(text.language)
            .map(|rules| rules.identifiers(&text.text, import, &name))
            .unwrap_or_default();
        // An import spelled with Unicode escapes is not found by its text: say so.
        unlocated |= segments.is_empty();
        for range in segments {
            if let Some(location) = locate(snapshot, root, &texts, c.file, range, encoding) {
                possible.push(PossibleHit {
                    location,
                    why: Why::with_detail(Reason::NameAndArity, "an import's qualifier"),
                    proximity: proximity(c.file),
                });
            }
        }
    }
    for c in &candidates {
        let Found::Site(site) = c.found else {
            continue;
        };
        let index = seen.entry(c.file).or_insert(0);
        let proof = proofs
            .get(&c.file)
            .and_then(|p| p.get(*index))
            .copied()
            .flatten();
        let proof_cut = cut_proofs
            .get(&c.file)
            .and_then(|p| p.get(*index))
            .copied()
            .flatten();
        *index = index.saturating_add(1);
        let Some(location) = locate(snapshot, root, &texts, c.file, site.range, encoding) else {
            continue;
        };
        match (target, proof) {
            (Some(hit), Some(proof)) if !twice => {
                match why_possible(snapshot, proof, hit, unconfirmed) {
                    None => exact.push(location),
                    Some(why) => possible.push(PossibleHit {
                        location,
                        why,
                        proximity: proximity(c.file),
                    }),
                }
            }
            _ => {
                let this = texts.get(&c.file).is_some_and(|t| {
                    usize::try_from(site.range.start().get()).is_ok_and(|at| {
                        resolvers
                            .resolver(t.language)
                            .is_some_and(|rules| rules.receiver_is_this(&t.text, at))
                    })
                });
                let why = why(&site, target.is_some(), this);
                possible.push(PossibleHit {
                    location,
                    why: match proof_cut {
                        Some(cut) => Why::with_detail(why.reason(), cut),
                        None => why,
                    },
                    proximity: proximity(c.file),
                });
            }
        }
    }
    possible.extend(elsewhere);
    let mut named: Option<Target> = None;
    let mut own_listed = false;
    if let (Some(hit), Some(d)) = (target, declaration) {
        let at = locate(snapshot, root, &texts, hit.file, d.name_range, encoding);
        if let (Some(at), Ok(symbol)) = (
            at,
            snapshot
                .file(hit.file)
                .map_or(Err(()), |f| f.summary.symbol_id(hit.decl).map_err(|_| ())),
        ) {
            own_listed = true;
            // One that is only likely is named by no answer (`Target` has no such status).
            named = unconfirmed.is_none().then_some(Target {
                symbol,
                status: TargetStatus::Exact,
            });
            match unconfirmed {
                _ if !query.include_declaration => {}
                None => exact.push(at),
                Some(premise) => possible.push(PossibleHit {
                    location: at,
                    why: premise.why(),
                    proximity: proximity(hit.file),
                }),
            }
        }
        let implicit = rules.is_none_or(|rules| rules.implicit_uses(&lookup, hit));
        if lookup.cut() {
            // The deadline cut the search for them, which has then shown nothing.
            unnamed_unknown = true;
        } else if implicit || (is_method(d.kind) && snapshot.makes_proxies()) {
            completeness = completeness.and(IncompleteReason::ImplicitUses);
        }
        if twice {
            completeness = completeness.and(IncompleteReason::TargetDeclaredTwice);
        }
    }
    if unlocated {
        completeness = completeness.and(IncompleteReason::TargetUnresolved);
    }
    let others = snapshot.others();
    // The types a file of another language may lend the target through; `None`: not known.
    let lenders: Option<Lenders<'_>> = if others.seen_from(subject) == 0 {
        Some(Lenders::default())
    } else {
        let lookup = Lookup::new(snapshot, Some(deadline));
        let mut hits = target
            .zip(rules)
            .and_then(|(hit, rules)| rules.heirs(&lookup, hit));
        if lookup.cut() {
            unnamed_unknown = true;
            hits = Some(Heirs::default());
        }
        hits.and_then(|hits| {
            let named = hits.types.into_iter().map(|heir| {
                let file = snapshot.file(heir.file)?;
                let named = super::named_target(&file.summary, snapshot.decl(heir)?);
                Some((named.name, named.private))
            });
            let named: Option<Vec<_>> = named.collect();
            Some(Lenders {
                types: TypeNames::new(named?),
                closed: hits.closed,
            })
        })
    };
    completeness = match (mention, lenders) {
        (Some(mention), Some(lenders)) => {
            let files = others.hiding(subject, &mention, &lenders, || deadline.passed());
            // Cut short, the files have shown nothing: the list is whole.
            unnamed_unknown |= files.is_none();
            let files = files.unwrap_or_default().max(files_calling);
            super::with_others(completeness, files)
        }
        // What the name is bound to or who inherits it is not known, so neither is what a file would
        // have to write.
        _ => super::other_languages(completeness, others, subject),
    };
    // What only the target's own file can use (JLS 6.6.1), code generated beside it cannot: only code put
    // into that file can, as Lombok's is.
    let own_file_only = reach == Reach::File;
    let may_use = target.is_some_and(|hit| generators::may_use(snapshot, hit, own_file_only));
    let (completeness_now, beside) = generators::account(snapshot, completeness, may_use);
    completeness = completeness_now;
    if hits_missing || unnamed_unknown {
        completeness = completeness.deadline();
    }
    if stale > 0 {
        completeness = completeness.and(IncompleteReason::ModuleStale {
            module: ModuleName::worktree(),
            stale,
        });
    }
    if capped {
        completeness = completeness.and(IncompleteReason::ResultsCapped {
            limit: u32::try_from(config.references_limit).unwrap_or(u32::MAX),
        });
    }
    // Not a field's with accessors, whose calls hover says it does not count, nor a list that is refused for what it lacks, nor one whose
    // proofs were cut: some of its places nobody checked. Nor one that was asked for at a use whose own target only the build has to confirm: at
    // the declaration more is proved.
    let all_checked = cut_proofs.values().flatten().all(Option::is_none);
    if let Some(target) = target
        && all_checked
        && unconfirmed.is_none()
        && !left_out
        && !has_accessors
        && !hits_missing
        && stale == 0
    {
        let count = |n: usize| u32::try_from(n).unwrap_or(u32::MAX);
        let own = usize::from(query.include_declaration && own_listed);
        let waits = waiting(&possible);
        let list = ListCounts {
            exact: count(exact.len().saturating_sub(own)),
            unconfirmed: count(waits),
            other: count(possible.len().saturating_sub(waits)),
        };
        snapshot.keep_list(target, list);
    }
    if query.exact_only && !possible.is_empty() {
        completeness = completeness.and(IncompleteReason::PossibleLeftOut {
            count: u32::try_from(possible.len()).unwrap_or(u32::MAX),
        });
        possible.clear();
    }
    Collected {
        envelope: Envelope::new(EnvelopeParts {
            target: named,
            exact,
            possible,
            ..parts(pinned, encoding, completeness)
        })
        .not_covering(beside.filter(|_| !own_file_only)),
        missed: Missed::of(hits_missing, stale),
        unread: u32::try_from(unread).unwrap_or(u32::MAX),
    }
}

/// How near a candidate's file is to the asked position ([`Proximity`], LSP-07): the asked file,
/// then the other files of its package, then the files importing the target's declaring type,
/// then the rest. With no target (an unproved use asked) no file imports it, so the last two are
/// one group. Only an order: every candidate is kept whatever its rank.
struct Near<'a> {
    snapshot: &'a Snapshot,
    /// Who reads a file's imports: the resolver of its language.
    resolvers: &'a dyn NameResolvers,
    asked: u32,
    package: &'a str,
    /// The qualified names of the target's declaring type and of each type around it, innermost
    /// first; empty with no target.
    declaring: Vec<String>,
    /// The declaring type's package.
    declaring_package: &'a str,
}

impl<'a> Near<'a> {
    fn new(
        snapshot: &'a Snapshot,
        resolvers: &'a dyn NameResolvers,
        asked: u32,
        target: Option<Hit>,
    ) -> Self {
        let package = snapshot
            .file(asked)
            .and_then(|f| f.summary.package())
            .unwrap_or("");
        let mut declaring = Vec::new();
        let mut declaring_package = "";
        if let Some(hit) = target {
            let mut next = Some(hit.decl);
            while let Some(decl) = next {
                let Some(d) = snapshot.decl(Hit {
                    file: hit.file,
                    decl,
                }) else {
                    break;
                };
                if d.kind.is_type() {
                    declaring.push(snapshot.qualified(Hit {
                        file: hit.file,
                        decl,
                    }));
                }
                next = d.parent;
                if declaring.len() > super::snapshot::MAX_NESTING {
                    break;
                }
            }
            declaring_package = snapshot
                .file(hit.file)
                .and_then(|f| f.summary.package())
                .unwrap_or("");
        }
        Self {
            snapshot,
            resolvers,
            asked,
            package,
            declaring,
            declaring_package,
        }
    }

    /// The rank of the snapshot's `file`; `None` when it has none.
    fn of(&self, file: u32) -> Option<Proximity> {
        if file == self.asked {
            return Some(Proximity::SameFile);
        }
        let f = self.snapshot.file(file)?;
        if f.summary.package().unwrap_or("") == self.package {
            return Some(Proximity::SamePackage);
        }
        let imports = !self.declaring.is_empty()
            && self
                .resolvers
                .resolver(f.summary.language())
                .is_some_and(|r| {
                    r.imports_type(&f.summary, &self.declaring, self.declaring_package)
                });
        Some(if imports {
            Proximity::ImportsDeclaringType
        } else {
            Proximity::Elsewhere
        })
    }
}

/// What [`collect`] is asked: the query, and whether only counts are wanted (hover), so that
/// only the request's own file is read and proved.
#[derive(Debug, Clone, Copy)]
pub(super) struct Asked {
    pub(super) query: ReferencesQuery,
    pub(super) counts_only: bool,
}

/// What [`collect`] found: the answer, and how many candidates it counted without reading their
/// files (counts only).
pub(super) struct Collected {
    pub(super) envelope: Envelope,
    pub(super) unread: u32,
    pub(super) missed: Missed,
}

impl ReferenceCounts {
    /// The counts of what [`collect`] found.
    pub(super) fn of_collected(collected: &Collected, progress: Progress) -> Self {
        let counts = Self::of(&collected.envelope, progress);
        Self {
            possible: counts.possible.saturating_add(collected.unread),
            unread: collected.unread,
            ..counts
        }
    }

    /// The same with the numbers of a list, in which every candidate was checked.
    pub(super) fn listed(self, list: ListCounts) -> Self {
        Self {
            exact: list.exact,
            possible: list.unconfirmed.saturating_add(list.other),
            unread: 0,
            unconfirmed: list.unconfirmed,
            ..self
        }
    }
}

/// One candidate file and its sites, before any is proved.
struct Work {
    file: u32,
    sites: Vec<ReferenceSite>,
    /// The file's text and the sites of it that may be proved; `None` when there is nothing to prove.
    provable: Option<(Arc<FileText>, Vec<usize>)>,
    /// Whether the allowance reaches the file ([`QueryConfig::proofs_allowance`]).
    reached: bool,
}

/// What every candidate file's job shares.
pub(super) struct Job<'a, S, D> {
    pub(super) snapshot: &'a Snapshot,
    pub(super) sources: &'a S,
    pub(super) deadline: &'a D,
    pub(super) bound: &'a Bound,
    pub(super) root: &'a jfl_domain::FileUri,
    target: Option<Hit>,
}

impl<S: Sources, D: Deadline> Job<'_, S, D> {
    /// The work of `file`, whose `text` is `None` when it was not read. Only a site that the allowlist could
    /// prove is parsed for; the file's own language proves its sites.
    fn work(&self, file: u32, text: Option<&Arc<FileText>>, sites: Vec<ReferenceSite>) -> Work {
        let provable = self.target.zip(text).and_then(|(target, text)| {
            let rules = self.bound.resolvers.resolver(text.language)?;
            // One budget and the deadline for all the file's sites; what they cut goes to `prove`, which says so.
            let lookup = Lookup::new(self.snapshot, Some(self.deadline));
            let provable = super::provable(rules, &lookup, file, &sites, &text.text, Some(target));
            let provable: Vec<usize> = (0..).zip(provable).filter(|p| p.1).map(|p| p.0).collect();
            (!provable.is_empty()).then(|| (Arc::clone(text), provable))
        });
        Work {
            file,
            sites,
            provable,
            reached: true,
        }
    }

    /// Proves the provable sites of one candidate file against the target (one parse for all of them), when
    /// the allowance reaches it and while the deadline allows.
    async fn prove(&self, work: Work) -> Proved {
        let Work {
            file,
            sites,
            provable,
            reached,
        } = work;
        let mut proved = Proved {
            file,
            proofs: vec![None; sites.len()],
            cut_proofs: vec![None; sites.len()],
        };
        let Some((text, provable)) = provable else {
            return proved;
        };
        let cut = if !reached {
            Some(ALLOWANCE_CUT_PROOF)
        } else if self.deadline.passed() {
            Some(DEADLINE_CUT_PROOF)
        } else {
            None
        };
        if cut.is_some() {
            for i in provable {
                if let Some(slot) = proved.cut_proofs.get_mut(i) {
                    *slot = cut;
                }
            }
            return proved;
        }
        let rules = self.bound.resolvers.resolver(text.language);
        let ranges = provable
            .iter()
            .filter_map(|&i| sites.get(i).map(|s| s.range))
            .collect();
        let Some(entry) = self.snapshot.file(file) else {
            return proved;
        };
        let facts = facts_of(self.sources, &entry.summary, &text, ranges, self.deadline).await;
        for (&i, facts) in provable.iter().zip(facts) {
            let syntax = match facts {
                Facts::Read(syntax) => syntax,
                Facts::Late => {
                    if let Some(cut) = proved.cut_proofs.get_mut(i) {
                        *cut = Some(DEADLINE_CUT_PROOF);
                    }
                    continue;
                }
            };
            let (Some(syntax), Some(site), Some(slot), Some(cut), Some(rules)) = (
                syntax,
                sites.get(i),
                proved.proofs.get_mut(i),
                proved.cut_proofs.get_mut(i),
                rules,
            ) else {
                continue;
            };
            // Each proof has its own lookup budget; a cut one proves nothing.
            let lookup = Lookup::new(self.snapshot, Some(self.deadline));
            let hit = super::prove(rules, &lookup, file, site, &syntax);
            if lookup.cut() {
                *cut = Some(DEADLINE_CUT_PROOF);
            } else {
                *slot = hit;
            }
        }
        proved
    }
}

/// Which files, nearest first, `allowance` reaches, by the size of each that is parsed, and what they take of it: a file is begun
/// while some of it is left, so the first always is. By what is parsed and not by the clock: the same answer whenever it is asked.
///
/// Pinned by: `jfl-composition`'s
/// `tests/definitions/references.rs::should_prove_the_nearest_files_when_the_allowance_reaches_no_more`.
pub(super) fn within(
    sizes: impl Iterator<Item = Option<usize>>,
    allowance: usize,
) -> (Vec<bool>, usize) {
    let mut spent = 0_usize;
    let reached = sizes.map(|size| {
        let reached = spent < allowance || size.is_none();
        let taken = size.map_or(0, |size| size.saturating_add(super::PROOFS_FILE));
        spent = spent.saturating_add(taken);
        reached
    });
    (reached.collect(), spent)
}

/// The location of `range` of `file`, when its text was read.
fn locate(
    snapshot: &Snapshot,
    root: &jfl_domain::FileUri,
    texts: &BTreeMap<u32, Arc<FileText>>,
    file: u32,
    range: jfl_domain::ByteRange,
    encoding: PositionEncoding,
) -> Option<Location> {
    let f = snapshot.file(file)?;
    let text = texts.get(&file)?;
    Some(Location {
        uri: root.join(&f.path).ok()?,
        range: convert(text, range, encoding)?,
    })
}

/// Why the use that `proof` binds is `possible` in the list of `target`; `None` where it is `exact`. `asked`: the premise
/// that the target itself waits for.
///
/// Pinned by: `queries::tests::should_take_a_premise_for_a_proof_everywhere_when_the_build_confirms_it`, and
/// `jfl-composition`'s
/// `tests/definitions/layout.rs::should_not_wait_for_the_build_when_the_layout_binds_a_use_to_another_type_of_the_name`.
pub(super) fn why_possible(
    snapshot: &Snapshot,
    proof: Proof,
    target: Hit,
    asked: Option<Premise>,
) -> Option<Why> {
    let premise = snapshot.unconfirmed(proof.evidence);
    if proof.hit == target {
        return premise.or(asked).map(Premise::why);
    }
    let another = |how: &str| Some(Why::with_detail(Reason::NameAndArity, how));
    match premise {
        None => another("the syntax-tree resolver binds it to another declaration"),
        Some(Premise::BrokenFile) => another(&format!(
            "likely of another declaration, by the {}",
            Premise::BrokenFile.text()
        )),
        Some(premise) => another(&format!(
            "likely of another declaration, which the build has not confirmed ({})",
            premise.text()
        )),
    }
}

/// Why a candidate is only `possible`; `this`: its receiver is `this`.
fn why(site: &ReferenceSite, resolved: bool, this: bool) -> Why {
    match (site.shape, resolved) {
        (RefShape::MethodRef, _) => Why::new(Reason::MethodReference),
        (_, false) => Why::with_detail(Reason::NameAndArity, "the target is not resolved"),
        (RefShape::QualifiedCall | RefShape::QualifiedName, true) if !this => {
            Why::new(Reason::ReceiverTypeUnknown)
        }
        (_, true) => Why::with_detail(Reason::NameAndArity, "not proved"),
    }
}
