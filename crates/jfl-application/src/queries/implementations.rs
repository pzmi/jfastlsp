//! `jfl impls` and LSP's `textDocument/implementation` (LSP-03; plan §2.2; ADR 0014): the
//! implementations of the type, method or annotation's element at a position, over the pinned generation.
//!
//! **What an implementation is here.** For a type: every class, interface, enum or record whose
//! `extends` or `implements` clause leads to it, directly or through others, including local
//! classes and records (which a summary leaves out, IDX-07), and every anonymous class and enum
//! constant body that does. For a method: every method of those types that overrides it, and every
//! local class, anonymous class or enum constant body among them (whose members the summary does
//! not hold, so the class itself is the candidate). A lambda or a method reference is not one (it
//! declares no class). A class that only inherits an implementation declares no method: the method it
//! inherits, of a class outside the hierarchy (`class Sub extends Base implements T {}`, `Base.m()`),
//! is the implementation (`lent_to`, IDX-53).
//!
//! **`possible` is a superset by name** (plan §2.1, §2.2): every type declaration of the view
//! whose supertype clause names, by its last segment, the target type or a type already found, to
//! a fixpoint; every `new N(…)` of those names unless its text plainly opens no class body
//! ([`NameResolver::opens_class_body`]: an unsure case stays); every other use of those names that the
//! code shows in a supertype clause of a class the summary does not hold, or does not show plainly
//! outside one ([`TypeUses::supertype_clause`]; Java's is an allowlist: only known non-clause contexts
//! are left out), and, in its file, the local and anonymous classes below such a local class, and
//! below every class the file declares outside the summary once a use there is not plain
//! ([`TypeUses::declared_names`]); every constant with a brace of a target enum or of an enum
//! found below it; for a method, every method of the name and parameter count those types declare,
//! a record's component among them, and for an interface's, those that the classes above them and
//! above the local classes declare (a local class above stands for its own methods). A field that a generated accessor is made
//! from ([`NameResolver::implemented_by`]) is there too, as a member that may be generated: it is no method, but the one place in the files
//! that says what the class answers with (PROJ-06).
//!
//! **`exact` only with evidence.** A type is `exact` when every edge of a chain from it to the
//! target is proved: the supertype is written as a simple name in its clause, and the
//! syntax-tree resolver ([`NameResolver::prove`]; Java's allowlist's `TypeInHeader`) proves every site of
//! that name in the type's own header bound to one and the same declaration, the next type of the
//! chain. A method is `exact` when its type is, the target is neither static nor private, it is
//! not static, its parameter types are proved the same as the target's
//! ([`NameResolver::same_parameters`]; Java's is the rule its member walks use), and the target is accessible
//! from it (JLS 8.4.8.1: public, protected or an interface's member, or package-private in the
//! subtype's own package). Local and anonymous classes and enum constants are never `exact`. A
//! proof the deadline cut short leaves its type (and the types below it) or its override
//! `possible`, saying so ("the deadline cut its proof short"): it costs precision, never
//! completeness, the rule of the references query.
//!
//! **A type the view does not declare** (`java.util.Comparator`) is looked for by the name the use writes, the
//! same way; every hit is then `possible`, and the reason says that the target is not indexed, or not proved. A type that
//! leads to it only through another undeclared one is not found: nothing in the view says so.
//!
//! These are the language's readings, reached through its resolver (the `NameResolver` port,
//! IDX-17): the query itself reads no language's syntax. A file of a language with no resolver
//! proves nothing, keeps every creation and use, and leaves its local classes unfollowed.
//!
//! **`complete`** starts from the pin and is withdrawn, each with its reason, when the target is
//! not one proved declaration (`TargetUnresolved`) or bound given a premise about the build (`TargetUnconfirmed`,
//! ADR 0049: the types below the likely target are looked for, and none is `exact`), a file had a syntax error (`SyntaxErrors`),
//! a file with a member outside any type may have the method, or a type below, in a place that is not known (`MembersUnplaced`),
//! a tool of the build may change classes of the view and what they extend (`ClassesMayBeChanged`, PREC-22),
//! files of other JVM languages can see the target and could name its type or one found below it
//! (`OtherLanguageSources`: a Kotlin class may extend it), the file of the target or of a type found below it uses a known annotation processor,
//! which may write one more (`GeneratedSourcesUnknown`; in other files it is only said beside the answer), the target
//! type is declared twice (`TargetDeclaredTwice`, its subtypes left `possible`), a scan, a read or
//! the local-class pass passed the deadline (`deadline`), a file moved on since the pin
//! (`ModuleStale`), a file with a use not plain has a Unicode escape that may spell a local
//! class (`LocalClassesUnfollowed`), or more subtypes, creations, uses or local classes matched
//! than [`QueryConfig::references_limit`] (`ResultsCapped`).
//!
//! Pinned by: `jfl-composition`'s `tests/definitions/implementations.rs` (the proofs over the
//! real parse; local classes in every shape the review probed, found enums' constants and the
//! package rule; one test per reason above but `TargetUnresolved`, and every reading of the
//! deadline in turn, a cut proof kept `possible`) and `jfl-lang-java`'s `tests/queries.rs`
//! (the superset without trees, and `TargetUnresolved`).

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use jfl_domain::{
    ByteRange, DEADLINE_CUT_PROOF, DeclKind, Declaration, Envelope, EnvelopeParts,
    IncompleteReason, Location, Modifiers, ModuleName, Position, PositionEncoding, PossibleHit,
    Premise, Reason, RefShape, ReferenceSite, Target, TargetStatus, Why, last_segment,
};

use super::generators::{self, Open};
use super::references::{Listed, Missed, parts};
use super::snapshot::{Cursor, Hit, Lookup, Outcome, Snapshot, Subtype, Unproved};
use super::{
    Bind, Bound, Deadline, FileText, Pinned, QueryCache, QueryConfig, QueryError, READS_IN_FLIGHT,
    Sources, bind, convert,
};
use crate::other_names::TypeNames;
use crate::resolver::{
    Accessed, Clause, NameResolver, NameResolvers, OVERRIDE_NOT_PROVED, TypeUses,
};
use crate::scope_facts::SiteSyntax;
use crate::view_service;

/// How often the scans read the deadline, in files.
const SCAN_DEADLINE_EVERY: usize = 256;

/// How often the local-class pass reads the deadline, in uses read.
const LOCAL_DEADLINE_EVERY: usize = 64;

/// `jfl impls` (plan §2.2): the implementations of what the name at `position` of the request's
/// file binds to (module documentation).
///
/// Pinned by `jfl-lang-java`'s `tests/queries.rs` and `jfl-composition`'s `tests/definitions/implementations.rs`.
pub async fn implementations<S: Sources, D: Deadline>(
    pinned: &Pinned<'_>,
    sources: &S,
    position: Position,
    encoding: PositionEncoding,
    config: &QueryConfig,
    deadline: &D,
    cache: &QueryCache,
) -> Result<Envelope, QueryError> {
    implementations_listed(pinned, sources, position, encoding, config, deadline, cache)
        .await
        .map(|listed| listed.envelope)
}

/// [`implementations`], and what its lists are known to miss.
pub async fn implementations_listed<S: Sources, D: Deadline>(
    pinned: &Pinned<'_>,
    sources: &S,
    position: Position,
    encoding: PositionEncoding,
    config: &QueryConfig,
    deadline: &D,
    cache: &QueryCache,
) -> Result<Listed, QueryError> {
    match bind(pinned, sources, position, encoding, config, deadline, cache).await? {
        Bind::Bound(bound) => {
            Ok(collect(pinned, sources, encoding, config, deadline, &bound).await)
        }
        Bind::Early(completeness, _, why) => Ok(Listed {
            envelope: Envelope::new(parts(pinned, encoding, completeness)),
            missed: Missed::Unbound(why),
        }),
    }
}

/// A type found below the targets, with the supertypes its clause writes that led to it.
#[derive(Debug, Default)]
struct Found {
    /// The written supertypes (as in the clause) whose last segment named a type of the closure.
    written: Vec<String>,
}

/// Whether the summary of `file` holds the type whose name is at `range`.
fn recorded(snapshot: &Snapshot, file: u32, range: ByteRange) -> bool {
    snapshot.file(file).is_some_and(|f| {
        f.summary
            .declarations()
            .any(|(_, d)| d.kind.is_type() && d.name_range == range)
    })
}

/// The supertypes the clause of the type at `hit` writes.
fn supertypes_of(snapshot: &Snapshot, hit: Hit) -> impl Iterator<Item = &str> {
    let clause = snapshot.file(hit.file).zip(snapshot.decl(hit));
    clause
        .into_iter()
        .flat_map(|(f, d)| f.summary.list(d.supertypes))
}

/// What classes outside the hierarchy may lend to an interface's method ([`lent_to`]).
#[derive(Debug, Default)]
struct Lent<'s> {
    /// The methods of the view's classes.
    methods: BTreeSet<Hit>,
    /// Per file, the names above its local types: a local class of the name may be the lender, and
    /// the summary does not hold its members.
    locals: BTreeMap<u32, BTreeSet<&'s str>>,
    /// Every name above the types of the hierarchy: a class of the name in another language's file may
    /// be the lender, and no summary holds it (IDX-55).
    above: BTreeSet<&'s str>,
    /// Code put into one of the classes may give it the method ([`generators::may_write`]).
    written: bool,
    /// More methods matched than were wanted.
    capped: bool,
}

/// Adds the local types of the view below those of `locals` to them: a local type is named only in
/// its file.
fn with_locals_below(snapshot: &Snapshot, locals: &mut BTreeSet<(u32, u32)>) {
    let mut by_file: BTreeMap<u32, Vec<u32>> = BTreeMap::new();
    for &(file, at) in locals.iter() {
        by_file.entry(file).or_default().push(at);
    }
    for (file, mut queue) in by_file {
        let Some(f) = snapshot.file(file) else {
            continue;
        };
        let types = f.summary.local_types();
        let mut below: HashMap<&str, Vec<u32>> = HashMap::new();
        for (at, l) in (0_u32..).zip(types) {
            for written in f.summary.list(l.supertypes) {
                below.entry(last_segment(written)).or_default().push(at);
            }
        }
        while let Some(at) = queue.pop() {
            let named = usize::try_from(at).ok().and_then(|at| types.get(at));
            let name = named.map_or("", |l| f.summary.str(l.name));
            // Once per name: every type of the name leads to the same ones.
            for at in below.remove(name).unwrap_or_default() {
                if locals.insert((file, at)) {
                    queue.push(at);
                }
            }
        }
    }
}

/// The methods a class outside the hierarchy may lend to the interface method `method`: `class Sub
/// extends Base implements T {}` implements `T.m()` by `Base.m()`. By name, as the rest of
/// `possible`: every class above a found type or above one of `locals`, none of the hierarchy, and
/// its public methods of the name and parameter count. A class's method is implemented only by the
/// classes below it, so it has none. At most `limit` methods.
///
/// Pinned by: `jfl-composition`'s
/// `tests/definitions/lent.rs::should_list_the_inherited_method_when_a_type_below_an_interface_declares_none`
/// and `should_list_what_a_local_class_inherits_when_an_interface_s_method_is_asked`.
fn lent_to<'s>(
    snapshot: &'s Snapshot,
    method: Hit,
    roots: &BTreeSet<Hit>,
    found: &BTreeMap<Hit, Found>,
    locals: &BTreeSet<(u32, u32)>,
    limit: usize,
    unsettled: generators::Unsettled<'_>,
) -> Lent<'s> {
    let mut out = Lent::default();
    let Some((m, f)) = snapshot.decl(method).zip(snapshot.file(method.file)) else {
        return out;
    };
    let of_interface = m
        .parent
        .and_then(|decl| {
            snapshot.decl(Hit {
                file: method.file,
                decl,
            })
        })
        .is_some_and(|o| matches!(o.kind, DeclKind::Interface | DeclKind::Annotation));
    if !of_interface
        || m.modifiers.contains(Modifiers::STATIC)
        || m.modifiers.contains(Modifiers::PRIVATE)
    {
        return out;
    }
    let name = f.summary.str(m.name);
    let mut queue: Vec<&str> = Vec::new();
    // Of a class that generated code declares, no file says whether it has the method.
    let generates = snapshot.reached().files() > 0;
    for &hit in found.keys() {
        for written in supertypes_of(snapshot, hit) {
            out.written |= generates && unsettled(Subtype::Declared(hit), written);
            queue.push(last_segment(written));
        }
    }
    // Up from the local types: a name above one is a local type's of its file, or the view's.
    let mut above_locals: Vec<(u32, u32)> = locals.iter().copied().collect();
    let mut by_name: BTreeMap<u32, HashMap<&str, Vec<u32>>> = BTreeMap::new();
    while let Some((file, at)) = above_locals.pop() {
        let Some((f, l)) = snapshot
            .file(file)
            .and_then(|f| Some((f, f.summary.local_types().get(usize::try_from(at).ok()?)?)))
        else {
            continue;
        };
        // An intersection is no class.
        if f.summary.str(l.name).is_empty() {
            continue;
        }
        let named = by_name.entry(file).or_insert_with(|| {
            let mut named: HashMap<&str, Vec<u32>> = HashMap::new();
            for (at, l) in (0_u32..).zip(f.summary.local_types()) {
                named.entry(f.summary.str(l.name)).or_default().push(at);
            }
            named
        });
        for written in f.summary.list(l.supertypes) {
            out.written |= generates && unsettled(Subtype::Local { file, at }, written);
            let above = last_segment(written);
            queue.push(above);
            if out.locals.entry(file).or_default().insert(above) {
                let types = named.get(above).into_iter().flatten();
                above_locals.extend(types.map(|&at| (file, at)));
            }
        }
    }
    while let Some(above) = queue.pop() {
        if !out.above.insert(above) {
            continue;
        }
        let declared = snapshot.types_named(above);
        for &class in declared {
            if roots.contains(&class)
                || found.contains_key(&class)
                || snapshot
                    .decl(class)
                    .is_none_or(|d| d.kind != DeclKind::Class)
            {
                continue;
            }
            for written in supertypes_of(snapshot, class) {
                out.written |= generates && unsettled(Subtype::Declared(class), written);
                queue.push(last_segment(written));
            }
            out.written |= generators::may_write(snapshot, class, name, m.params.len);
            for own in snapshot.children(class) {
                let Some((d, f)) = snapshot.decl(own).zip(snapshot.file(own.file)) else {
                    continue;
                };
                if d.kind != DeclKind::Method
                    || !d.modifiers.contains(Modifiers::PUBLIC)
                    || d.modifiers.contains(Modifiers::STATIC)
                    || d.params.len != m.params.len
                    || f.summary.str(d.name) != name
                {
                    continue;
                }
                if out.methods.len() == limit {
                    out.capped = true;
                    return out;
                }
                out.methods.insert(own);
            }
        }
    }
    out
}

/// What a name in a type's header is bound to, and the premise that the build has still to confirm for it; with none, it is
/// proved.
type Edge = (Hit, Option<Premise>);

/// What the proofs of one candidate file gave: per supertype name written in the header of a found type
/// of the file, the declarations its header's sites were proved bound to.
struct Proved {
    /// `(type, simple name) -> proofs`, one per site of that name in the type's header.
    proofs: Vec<(Hit, String, Option<Edge>)>,
    /// The found types of the file a proof of which the deadline cut short.
    cut_proofs: Vec<Hit>,
}

async fn collect<S: Sources, D: Deadline>(
    pinned: &Pinned<'_>,
    sources: &S,
    encoding: PositionEncoding,
    config: &QueryConfig,
    deadline: &D,
    bound: &Bound,
) -> Listed {
    let snapshot = &*bound.snapshot;
    let completeness = super::syntax_errors(pinned.answer.completeness.clone(), snapshot);
    let completeness = super::class_tools(completeness, snapshot);
    let mut completeness = bound.of_a_list(completeness);
    let (targets, resolved) = match (bound.cursor, &bound.outcome) {
        (Cursor::Declaration(decl), _) => (
            vec![Hit {
                file: bound.request_file,
                decl,
            }],
            true,
        ),
        (Cursor::Site(_), Outcome::Exact(hit)) => (vec![*hit], true),
        (Cursor::Site(_), Outcome::Unproved(hits, Unproved::Unconfirmed(_))) => {
            (hits.clone(), true)
        }
        (Cursor::Site(_), outcome) => {
            completeness = completeness.and(match outcome {
                Outcome::Outside => IncompleteReason::TargetNotIndexed,
                _ => IncompleteReason::TargetUnresolved,
            });
            (outcome_types(snapshot, outcome), false)
        }
    };
    // The targets' types (a method's owner), and the method targets.
    let mut roots: BTreeSet<Hit> = BTreeSet::new();
    // The files with a member in no type that may hide a hit ([`Snapshot::is_misread`]).
    let mut unplaced: BTreeSet<u32> = BTreeSet::new();
    let mut methods: Vec<Hit> = Vec::new();
    for &hit in &targets {
        let Some(d) = snapshot.decl(hit) else {
            continue;
        };
        // Every kind is named: one that is passed over has an empty answer, and that is `complete`.
        match d.kind {
            DeclKind::Class
            | DeclKind::Interface
            | DeclKind::Enum
            | DeclKind::Record
            | DeclKind::Annotation => {
                roots.insert(hit);
            }
            // An annotation's type is an interface (JLS 9.6), so a class may implement its elements.
            DeclKind::Method | DeclKind::AnnotationElement => {
                if let Some(decl) = d.parent {
                    roots.insert(Hit { decl, ..hit });
                    methods.push(hit);
                }
                // Whose method it is, is not known, and so not what is below.
                if snapshot.is_misread(hit.file) {
                    unplaced.insert(hit.file);
                }
            }
            // Nothing implements these. A record is final, so nothing overrides a component's accessor.
            DeclKind::Constructor
            | DeclKind::Field
            | DeclKind::EnumConstant
            | DeclKind::RecordComponent => {}
        }
    }
    // A type used but not declared in the view (`Comparator`): the types that write its name are possible,
    // and nothing leads to it by proof.
    let undeclared = match bound.cursor {
        Cursor::Site(site)
            if targets.is_empty() && matches!(site.shape, RefShape::TypeUse | RefShape::New) =>
        {
            snapshot
                .file(bound.request_file)
                .map(|f| f.summary.str(site.name))
        }
        _ => None,
    };
    let seeking = !roots.is_empty() || undeclared.is_some();
    let types_asked = undeclared.is_some()
        || targets
            .iter()
            .any(|&h| snapshot.decl(h).is_some_and(|d| d.kind.is_type()));
    // Set only where the deadline leaves hits out of the list, which a carrier then refuses to send
    // ([`Missed::of`]); a deadline that only leaves an answer less certain has a flag of its own.
    let mut hits_missing = false;
    let mut capped = false;
    // The types that write the undeclared type's name, which no table of the snapshot has.
    let mut below_undeclared: Vec<Hit> = Vec::new();
    if let Some(name) = undeclared {
        for (at, f) in snapshot.files().iter().enumerate() {
            if at % SCAN_DEADLINE_EVERY == SCAN_DEADLINE_EVERY - 1 && deadline.passed() {
                hits_missing = true;
                break;
            }
            let Ok(file) = u32::try_from(at) else {
                break;
            };
            let below = f.summary.declarations().filter(|(_, d)| {
                let mut clause = f.summary.list(d.supertypes);
                d.kind.is_type() && clause.any(|written| last_segment(written) == name)
            });
            below_undeclared.extend(below.map(|(decl, _)| Hit { file, decl }));
        }
    }
    // The closure by name, from the targets' types or the undeclared one.
    let name_of = |hit: Hit| -> Option<&str> {
        let f = snapshot.file(hit.file)?;
        Some(f.summary.str(snapshot.decl(hit)?.name))
    };
    let mut names: BTreeSet<&str> = roots
        .iter()
        .filter_map(|&h| name_of(h))
        .chain(undeclared)
        .collect();
    let mut queue: Vec<&str> = names.iter().copied().collect();
    let mut found: BTreeMap<Hit, Found> = BTreeMap::new();
    let mut local_types: BTreeSet<(u32, u32)> = BTreeSet::new();
    while let Some(name) = queue.pop() {
        let mut below: Vec<Hit> = snapshot
            .subtypes_named(name)
            .filter_map(|subtype| match subtype {
                Subtype::Declared(hit) => Some(hit),
                // Listed from its file's text below, with the local types a summary leaves out.
                Subtype::Local { file, at } => {
                    local_types.insert((file, at));
                    None
                }
            })
            .collect();
        if undeclared == Some(name) {
            below.append(&mut below_undeclared);
            below.sort_unstable();
        }
        // Once each, however many of its supertypes have the name.
        below.dedup();
        for hit in below {
            if roots.contains(&hit) {
                continue;
            }
            if !found.contains_key(&hit) && found.len() == config.references_limit {
                capped = true;
                continue;
            }
            found.entry(hit).or_default().written.extend(
                supertypes_of(snapshot, hit)
                    .filter(|written| last_segment(written) == name)
                    .map(str::to_owned),
            );
            if let Some(n) = name_of(hit)
                && names.insert(n)
            {
                queue.push(n);
            }
        }
    }
    // Instance creations of those names, which may be anonymous classes; and their other type
    // uses, which may be supertype clauses of local classes (never in a summary, IDX-07).
    let mut creations: Vec<(u32, ReferenceSite)> = Vec::new();
    let mut uses: Vec<(u32, ReferenceSite)> = Vec::new();
    if seeking && !hits_missing {
        'files: for (at, f) in snapshot.files().iter().enumerate() {
            if at % SCAN_DEADLINE_EVERY == SCAN_DEADLINE_EVERY - 1 && deadline.passed() {
                hits_missing = true;
                break;
            }
            let Ok(file) = u32::try_from(at) else {
                break;
            };
            for site in f.summary.references() {
                if !names.contains(f.summary.str(site.name)) {
                    continue;
                }
                let into = match site.shape {
                    RefShape::New => &mut creations,
                    RefShape::TypeUse => &mut uses,
                    _ => continue,
                };
                if into.len() == config.references_limit {
                    capped = true;
                    break 'files;
                }
                into.push((file, *site));
            }
        }
    }
    // The constants of a target enum or of one found below it, which may have class bodies.
    let constants: Vec<Hit> = roots
        .iter()
        .chain(found.keys())
        .filter(|&&h| snapshot.decl(h).is_some_and(|d| d.kind == DeclKind::Enum))
        .flat_map(|&owner| {
            snapshot
                .file(owner.file)
                .into_iter()
                .flat_map(move |f| f.summary.declarations())
                .filter(move |(_, d)| {
                    d.kind == DeclKind::EnumConstant && d.parent == Some(owner.decl)
                })
                .map(move |(decl, _)| Hit {
                    file: owner.file,
                    decl,
                })
        })
        .collect();
    let mut inherited: BTreeSet<Hit> = BTreeSet::new();
    let mut lenders: BTreeMap<u32, BTreeSet<&str>> = BTreeMap::new();
    let mut above: BTreeSet<&str> = BTreeSet::new();
    let mut written = false;
    if !methods.is_empty() {
        with_locals_below(snapshot, &mut local_types);
    }
    let lookup = super::snapshot::Lookup::new(snapshot, Some(deadline));
    let unsettled = |below: Subtype, written: &str| {
        let file = match below {
            Subtype::Declared(hit) => hit.file,
            Subtype::Local { file, .. } => file,
        };
        let language = snapshot.file(file).map(|f| f.summary.language());
        let rules = language.and_then(|language| bound.resolvers.resolver(language));
        rules.is_none_or(|rules| !rules.names_a_known_type(&lookup, below, written))
    };
    for &method in &methods {
        let room = config.references_limit.saturating_sub(inherited.len());
        let lent = lent_to(
            snapshot,
            method,
            &roots,
            &found,
            &local_types,
            room,
            &unsettled,
        );
        inherited.extend(lent.methods);
        capped |= lent.capped;
        written |= lent.written;
        above.extend(lent.above);
        for (file, names) in lent.locals {
            lenders.entry(file).or_default().extend(names);
        }
    }
    // In a file with a member in no type, any type may have any method: each of the name and the parameter count may be one
    // that a type below has, or a class above one.
    //
    // Pinned by: `jfl-composition`'s `tests/definitions/compact.rs::should_list_what_may_be_a_subtype_s_when_a_brace_is_misplaced`.
    let mut placeless: BTreeSet<Hit> = BTreeSet::new();
    'placeless: for &method in &methods {
        let (Some(m), Some(f)) = (snapshot.decl(method), snapshot.file(method.file)) else {
            continue;
        };
        let overridable = |d: &Declaration| {
            !d.modifiers.contains(Modifiers::STATIC) && !d.modifiers.contains(Modifiers::PRIVATE)
        };
        if !overridable(m) {
            continue;
        }
        let name = f.summary.str(m.name);
        for &file in snapshot.compact_files() {
            let Some(f) = snapshot.file(file) else {
                continue;
            };
            // What a type in a body has is not in the summary, and that type may be any, too.
            if f.summary.types_in_bodies() {
                unplaced.insert(file);
            }
            for (decl, d) in f.summary.declarations() {
                let hit = Hit { file, decl };
                let named = d.kind == DeclKind::Method
                    && d.params.len == m.params.len
                    && f.summary.str(d.name) == name
                    && overridable(d);
                // Those of a type found below are listed with it.
                let owner = d.parent.map(|decl| Hit { file, decl });
                if !named
                    || targets.contains(&hit)
                    || owner.is_some_and(|owner| found.contains_key(&owner))
                {
                    continue;
                }
                if placeless.len() == config.references_limit {
                    capped = true;
                    break 'placeless;
                }
                placeless.insert(hit);
            }
        }
    }
    // The fields whose generated accessors take the place of one of the methods in a type found below.
    let mut accessed: BTreeMap<Hit, (Accessed, Vec<Hit>)> = BTreeMap::new();
    let mut accessors_cut = false;
    'accessors: for &method in &methods {
        let language = snapshot.file(method.file).map(|f| f.summary.language());
        let Some(rules) = language.and_then(|language| bound.resolvers.resolver(language)) else {
            continue;
        };
        for &class in found.keys() {
            let lookup = Lookup::new(snapshot, Some(deadline));
            let by = super::led(&lookup, |lookup| {
                rules.implemented_by(lookup, class, method)
            });
            if lookup.cut() {
                accessors_cut = true;
                break 'accessors;
            }
            if let Some(by) = by {
                let evidence = by.evidence;
                let (led, classes) = accessed.entry(by.field).or_insert((by, Vec::new()));
                led.evidence = led.evidence.max(evidence);
                classes.push(class);
            }
        }
    }
    // The candidate files, each with its found types. Every text first, then the local classes, and the
    // proofs of the found types' header sites with the time that is left: a text not read or a use not
    // followed loses hits, a proof not made only leaves one `possible` (LSP-09, the references rule).
    let mut by_file: BTreeMap<u32, Vec<Hit>> = BTreeMap::new();
    for &hit in found.keys() {
        by_file.entry(hit.file).or_default().push(hit);
    }
    for &(file, _) in creations.iter().chain(&uses) {
        by_file.entry(file).or_default();
    }
    for hit in roots
        .iter()
        .chain(&constants)
        .chain(&targets)
        .chain(&inherited)
        .chain(&placeless)
        .chain(accessed.keys())
    {
        by_file.entry(hit.file).or_default();
    }
    for &file in lenders.keys() {
        by_file.entry(file).or_default();
    }
    let root_path = &pinned.answer.view;
    let wanted = by_file.keys().filter(|file| **file != bound.request_file);
    let wanted = wanted.filter_map(|&file| {
        let f = snapshot.file(file)?;
        Some((usize::try_from(file).ok()?, &f.path, &f.key))
    });
    let (read, stale, unread_texts) =
        super::read_texts(root_path, wanted.collect(), sources, deadline).await;
    hits_missing |= unread_texts;
    let mut texts: BTreeMap<u32, Arc<FileText>> = read
        .into_iter()
        .filter_map(|(file, text)| Some((u32::try_from(file).ok()?, text)))
        .collect();
    texts.insert(bound.request_file, Arc::clone(&bound.own));
    let locate_in = |file: u32, range: ByteRange| -> Option<Location> {
        let f = snapshot.file(file)?;
        let text = texts.get(&file)?;
        Some(Location {
            uri: root_path.join(&f.path).ok()?,
            range: convert(text, range, encoding)?,
        })
    };
    let anonymous = || {
        Why::with_detail(
            Reason::NameAndArity,
            "an anonymous class may extend the type",
        )
    };
    // Local classes: a type use in a class's supertype clause the summary does not hold, then,
    // in that file, the local and anonymous classes below them (a local class's name is seen only
    // in its file). A clause the code does not show plainly stays a candidate, and every class
    // the file declares outside the summary is then followed too, since that use may be its.
    let local = |detail| Why::with_detail(Reason::NameAndArity, detail);
    let unplain = "a use in a supertype clause the code does not show plainly";
    let mut uses_by_file: BTreeMap<u32, Vec<ReferenceSite>> = BTreeMap::new();
    for &(file, site) in &uses {
        uses_by_file.entry(file).or_default().push(site);
    }
    let mut locals: Vec<PossibleHit> = Vec::new();
    let mut listed: BTreeSet<(u32, u32)> = BTreeSet::new();
    let mut added = 0_usize;
    let mut unfollowed: BTreeSet<u32> = BTreeSet::new();
    let mut readings = 0_usize;
    'local: for (&file, sites) in &uses_by_file {
        let (Some(text), Some(f)) = (texts.get(&file), snapshot.file(file)) else {
            continue;
        };
        let (rules, code) = reading(&*bound.resolvers, text);
        let recorded = |range| recorded(snapshot, file, range);
        // A use in the header of a type the summary holds and the answer already lists: after
        // its name, before its first recorded member (the summary's bound, which a language's
        // reading cannot widen), with no block opened between (`opens_brace`, a contract case).
        let in_found_header = |at: usize| {
            found.keys().filter(|h| h.file == file).any(|&h| {
                snapshot.decl(h).is_some_and(|d| {
                    let first_member = snapshot
                        .children(h)
                        .filter_map(|c| snapshot.decl(c))
                        .map(|c| c.range.start())
                        .min()
                        .unwrap_or(d.range.end());
                    let (Ok(name_end), Ok(end)) = (
                        usize::try_from(d.name_range.end().get()),
                        usize::try_from(first_member.get()),
                    ) else {
                        return false;
                    };
                    (name_end..end).contains(&at) && !code.opens_brace(name_end, at)
                })
            })
        };
        let mut known: BTreeSet<String> = BTreeSet::new();
        let mut queue: Vec<String> = Vec::new();
        let mut followed_all = false;
        let mut by_name: Option<HashMap<&str, Vec<ReferenceSite>>> = None;
        let mut pending: Vec<ReferenceSite> = sites.clone();
        let mut below = false;
        loop {
            for site in pending.drain(..) {
                readings = readings.saturating_add(1);
                if readings.is_multiple_of(LOCAL_DEADLINE_EVERY) && deadline.passed() {
                    hits_missing = true;
                    break 'local;
                }
                let (Ok(start), Ok(end)) = (
                    usize::try_from(site.range.start().get()),
                    usize::try_from(site.range.end().get()),
                ) else {
                    continue;
                };
                let (range, why) = match site.shape {
                    RefShape::New => {
                        if rules.and_then(|r| r.opens_class_body(&text.text, end)) == Some(false) {
                            continue;
                        }
                        (site.range, anonymous())
                    }
                    RefShape::TypeUse => match code.supertype_clause(start) {
                        Clause::No => continue,
                        Clause::Of(range) => {
                            if recorded(range) {
                                continue;
                            }
                            if let Some(name) = slice(&text.text, range)
                                && known.insert(name.to_owned())
                            {
                                queue.push(name.to_owned());
                            }
                            let detail = if below {
                                "a local class below a local class of the type"
                            } else {
                                "a local class whose supertype clause names the type"
                            };
                            (range, local(detail))
                        }
                        Clause::Unsure => {
                            if in_found_header(start) {
                                continue;
                            }
                            if !followed_all {
                                followed_all = true;
                                match code.declared_names() {
                                    Some(names) => {
                                        for range in names {
                                            let Some(name) = slice(&text.text, range) else {
                                                continue;
                                            };
                                            if !recorded(range) && known.insert(name.to_owned()) {
                                                queue.push(name.to_owned());
                                            }
                                        }
                                    }
                                    None => {
                                        unfollowed.insert(file);
                                    }
                                }
                            }
                            (site.range, local(unplain))
                        }
                    },
                    _ => continue,
                };
                // One with a name may be a member that other files extend, if a brace put it into this body.
                if site.shape == RefShape::TypeUse
                    && snapshot.compact_files().binary_search(&file).is_ok()
                {
                    unplaced.insert(file);
                }
                if listed.insert((file, range.start().get())) {
                    if added == config.references_limit {
                        capped = true;
                        break 'local;
                    }
                    added = added.saturating_add(1);
                    if let Some(location) = locate_in(file, range) {
                        locals.push(PossibleHit {
                            location,
                            why,
                            proximity: None,
                        });
                    }
                }
            }
            let Some(name) = queue.pop() else {
                break;
            };
            below = true;
            let by_name = by_name.get_or_insert_with(|| {
                let mut map: HashMap<&str, Vec<ReferenceSite>> = HashMap::new();
                for site in f.summary.references() {
                    if matches!(site.shape, RefShape::New | RefShape::TypeUse) {
                        map.entry(f.summary.str(site.name)).or_default().push(*site);
                    }
                }
                map
            });
            pending = by_name.get(name.as_str()).cloned().unwrap_or_default();
        }
    }
    // The local classes above a local class of the type: the method it inherits may be one's.
    for (&file, names) in &lenders {
        let Some(text) = texts.get(&file) else {
            continue;
        };
        if deadline.passed() {
            hits_missing = true;
            break;
        }
        let (_, code) = reading(&*bound.resolvers, text);
        let Some(declared) = code.declared_names() else {
            unfollowed.insert(file);
            continue;
        };
        for range in declared {
            let lends = slice(&text.text, range).is_some_and(|name| names.contains(name))
                && !recorded(snapshot, file, range);
            if !lends || !listed.insert((file, range.start().get())) {
                continue;
            }
            if added == config.references_limit {
                capped = true;
                break;
            }
            added = added.saturating_add(1);
            if let Some(location) = locate_in(file, range) {
                locals.push(PossibleHit {
                    location,
                    why: local(
                        "a local class above a local class of the type, which may inherit its method",
                    ),
                    proximity: None,
                });
            }
        }
    }
    if !unplaced.is_empty() {
        completeness = completeness.and(IncompleteReason::MembersUnplaced {
            files: u32::try_from(unplaced.len()).unwrap_or(u32::MAX),
        });
    }
    if !unfollowed.is_empty() {
        completeness = completeness.and(IncompleteReason::LocalClassesUnfollowed {
            files: u32::try_from(unfollowed.len()).unwrap_or(u32::MAX),
        });
    }
    let job = Job {
        snapshot,
        sources,
        deadline,
        bound,
        found: &found,
        names: &names,
    };
    let to_prove = if roots.is_empty() {
        BTreeMap::new()
    } else {
        by_file
    };
    let proofs = view_service::bounded(READS_IN_FLIGHT, to_prove, |(file, types)| {
        job.prove(file, texts.get(&file).cloned(), types)
    })
    .await;
    let mut proved: HashMap<(Hit, String), Option<Edge>> = HashMap::new();
    let mut cut_proofs: BTreeSet<Hit> = BTreeSet::new();
    for r in proofs {
        cut_proofs.extend(r.cut_proofs);
        for (hit, name, proof) in r.proofs {
            // A name proved bound to one declaration at every site, or to nothing; given a premise, where one site needs it.
            proved
                .entry((hit, name))
                .and_modify(|seen| {
                    *seen = seen
                        .zip(proof)
                        .and_then(|((up, a), (other, b))| (up == other).then_some((up, a.max(b))));
                })
                .or_insert(proof);
        }
    }
    let twice = roots.iter().any(|&h| snapshot.declared_twice(h));
    // The proved chains: a type is exact once a proved edge leads from it to an exact one.
    let mut exact_types: BTreeSet<Hit> = if resolved && !twice {
        roots.clone()
    } else {
        BTreeSet::new()
    };
    loop {
        let before = exact_types.len();
        for (&hit, f) in &found {
            if exact_types.contains(&hit) {
                continue;
            }
            let up = f.written.iter().filter(|w| !w.contains('.')).any(|w| {
                proved
                    .get(&(hit, w.clone()))
                    .copied()
                    .flatten()
                    .is_some_and(|(p, premise)| premise.is_none() && exact_types.contains(&p))
            });
            if up {
                exact_types.insert(hit);
            }
        }
        if exact_types.len() == before {
            break;
        }
    }
    // The types whose chain lacks the build's word alone, each with the premise.
    let mut waiting: BTreeMap<Hit, Premise> = BTreeMap::new();
    loop {
        let before = waiting.len();
        for (&hit, f) in &found {
            if exact_types.contains(&hit) || waiting.contains_key(&hit) {
                continue;
            }
            let simple = f.written.iter().filter(|w| !w.contains('.'));
            let premise = simple
                .filter_map(|w| proved.get(&(hit, w.clone())).copied().flatten())
                .find_map(|(p, premise)| {
                    let above = waiting.get(&p).copied();
                    let leads = above.is_some() || exact_types.contains(&p);
                    premise.max(above).filter(|_| leads)
                });
            if let Some(premise) = premise {
                waiting.insert(hit, premise);
            }
        }
        if waiting.len() == before {
            break;
        }
    }
    // The types a proof of whose chain the deadline cut: their own, or one above them.
    loop {
        let before = cut_proofs.len();
        for (&hit, f) in &found {
            if cut_proofs.contains(&hit) {
                continue;
            }
            let up = f.written.iter().filter(|w| !w.contains('.')).any(|w| {
                proved
                    .get(&(hit, w.clone()))
                    .copied()
                    .flatten()
                    .is_some_and(|(p, _)| cut_proofs.contains(&p))
            });
            if up {
                cut_proofs.insert(hit);
            }
        }
        if cut_proofs.len() == before {
            break;
        }
    }
    let locate = |hit: Hit, range: ByteRange| locate_in(hit.file, range);
    let mut exact: Vec<Location> = Vec::new();
    let mut possible: Vec<PossibleHit> = locals;
    // Below a target that is only likely nothing is `exact`, whatever chain leads to it.
    let unconfirmed = bound.unconfirmed().map(|(_, premise)| premise);
    let mut add = |location: Option<Location>, why: Option<Why>| {
        let why = why.or_else(|| unconfirmed.map(Premise::why));
        if let Some(location) = location {
            match why {
                None => exact.push(location),
                Some(why) => possible.push(PossibleHit {
                    location,
                    why,
                    proximity: None,
                }),
            }
        }
    };
    if types_asked {
        for &hit in found.keys() {
            let Some(d) = snapshot.decl(hit) else {
                continue;
            };
            let why = (!exact_types.contains(&hit)).then(|| {
                let not_proved = || {
                    Why::with_detail(
                        Reason::NameAndArity,
                        if cut_proofs.contains(&hit) {
                            DEADLINE_CUT_PROOF
                        } else {
                            "its supertype clause names the type; the binding is not proved"
                        },
                    )
                };
                waiting
                    .get(&hit)
                    .map_or_else(not_proved, |premise| premise.why())
            });
            add(locate(hit, d.name_range), why);
        }
    }
    let lookup = Lookup::new(snapshot, Some(deadline));
    for &method in &methods {
        let (Some(m), Some(method_file)) = (snapshot.decl(method), snapshot.file(method.file))
        else {
            continue;
        };
        // The method's language decides when parameters are the same; with no resolver none is.
        let rules = bound.resolvers.resolver(method_file.summary.language());
        let name = name_of(method).unwrap_or_default();
        let overridable =
            !m.modifiers.contains(Modifiers::STATIC) && !m.modifiers.contains(Modifiers::PRIVATE);
        // JLS 8.4.8.1: a package-private method is overridden only from its own package; an
        // interface's members are public.
        let in_interface = m
            .parent
            .and_then(|parent| {
                snapshot.decl(Hit {
                    file: method.file,
                    decl: parent,
                })
            })
            .is_some_and(|o| matches!(o.kind, DeclKind::Interface | DeclKind::Annotation));
        let accessible_anywhere = in_interface
            || m.modifiers.contains(Modifiers::PUBLIC)
            || m.modifiers.contains(Modifiers::PROTECTED);
        let package_of = |file: u32| snapshot.file(file).and_then(|f| f.summary.package());
        for &owner in found.keys() {
            let Some(f) = snapshot.file(owner.file) else {
                continue;
            };
            let of_name: Vec<(Hit, &Declaration)> = snapshot
                .children(owner)
                .filter_map(|hit| Some((hit, f.summary.declaration(hit.decl)?)))
                .filter(|(_, c)| f.summary.str(c.name) == name && c.params.len == m.params.len)
                .collect();
            let declared = !snapshot.may_lack(owner.file)
                && of_name.iter().any(|(_, c)| c.kind == DeclKind::Method);
            for (hit, c) in of_name {
                // A record's component has an accessor of its name, unless the record declares it.
                let component = c.kind == DeclKind::RecordComponent;
                let accessor = component && overridable && !declared;
                if !accessor && c.kind != DeclKind::Method {
                    continue;
                }
                // What a file with a syntax error declares may be another type's.
                let overrides = overridable
                    && !component
                    && !snapshot.may_lack(owner.file)
                    && !snapshot.may_lack(method.file)
                    && (accessible_anywhere || package_of(owner.file) == package_of(method.file))
                    && (exact_types.contains(&owner) || waiting.contains_key(&owner))
                    && !c.modifiers.contains(Modifiers::STATIC)
                    && rules.is_some_and(|rules| rules.same_parameters(&lookup, hit, method))
                    && !lookup.cut();
                let why = if overrides {
                    waiting.get(&owner).map(|premise| premise.why())
                } else {
                    Some(Why::with_detail(
                        Reason::OverloadNotProved,
                        if component {
                            "a record component of the name, whose accessor may implement the method"
                        } else if lookup.cut() || cut_proofs.contains(&owner) {
                            DEADLINE_CUT_PROOF
                        } else {
                            "same name and parameter count in a subtype; the override is not proved"
                        },
                    ))
                };
                add(locate(hit, c.name_range), why);
            }
        }
    }
    for &hit in inherited.difference(&placeless) {
        let Some(d) = snapshot.decl(hit) else {
            continue;
        };
        add(
            locate(hit, d.name_range),
            Some(Why::with_detail(
                Reason::OverloadNotProved,
                "same name and parameter count in a class above a subtype, which may inherit it as its own",
            )),
        );
    }
    for &hit in &placeless {
        let Some(d) = snapshot.decl(hit) else {
            continue;
        };
        add(
            locate(hit, d.name_range),
            Some(Why::with_detail(
                Reason::OverloadNotProved,
                "same name and parameter count, in a file with a member outside any type: whose method it is, is not known",
            )),
        );
    }
    for (field, (mut led, classes)) in accessed {
        let Some(d) = snapshot.decl(field) else {
            continue;
        };
        // Found below the method's type by name, as a written method is.
        let below = classes.iter().any(|class| exact_types.contains(class));
        if !below && !led.how.ends_with(OVERRIDE_NOT_PROVED) {
            led.how.push_str(OVERRIDE_NOT_PROVED);
        }
        let how = super::how_led(snapshot, led);
        let why = Why::with_detail(Reason::GeneratedMember, how.as_str());
        add(locate(field, d.name_range), Some(why));
    }
    for &(file, site) in &creations {
        let Some(text) = texts.get(&file) else {
            continue;
        };
        let body = usize::try_from(site.range.end().get())
            .ok()
            .zip(bound.resolvers.resolver(text.language))
            .and_then(|(end, rules)| rules.opens_class_body(&text.text, end));
        if body == Some(false) {
            continue;
        }
        add(locate_in(file, site.range), Some(anonymous()));
    }
    for &constant in &constants {
        let (Some(d), Some(text)) = (snapshot.decl(constant), texts.get(&constant.file)) else {
            continue;
        };
        let body = usize::try_from(d.range.start().get())
            .ok()
            .zip(usize::try_from(d.range.end().get()).ok())
            .and_then(|(s, e)| text.text.get(s..e))
            .is_none_or(|t| t.contains('{'));
        if body {
            add(
                locate(constant, d.name_range),
                Some(Why::with_detail(
                    Reason::NameAndArity,
                    "an enum constant with a class body",
                )),
            );
        }
    }
    // The target, named only with its location.
    let named = match targets.as_slice() {
        [one] if resolved && unconfirmed.is_none() => snapshot
            .decl(*one)
            .and_then(|d| locate(*one, d.name_range))
            .and_then(|_| snapshot.file(one.file)?.summary.symbol_id(one.decl).ok())
            .map(|symbol| Target {
                symbol,
                status: TargetStatus::Exact,
            }),
        _ => None,
    };
    if twice {
        completeness = completeness.and(IncompleteReason::TargetDeclaredTwice);
    }
    let subject = targets
        .first()
        .and_then(|hit| snapshot.file(hit.file))
        .map_or(&pinned.answer.path, |f| &f.path);
    // A type of another language below the target leads to it through a file that names the target's
    // type or a type found below it; its own subtypes need not, so one such file is enough to
    // withdraw `complete` (IDX-34). So does one that names a type above one of these: it may declare the class
    // that lends an interface's method.
    //
    // Pinned by: `jfl-composition`'s
    // `tests/definitions/lent.rs::should_count_a_file_of_another_language_when_its_class_may_lend_to_an_interface`.
    let types = TypeNames::new(names.union(&above).map(|name| (&**name, false)));
    let mut files_unknown = false;
    completeness = if resolved && !roots.is_empty() {
        let others = snapshot.others();
        let files = others.mentioning(subject, &types, || deadline.passed());
        // Cut short, the files have shown nothing: the list is whole.
        files_unknown = files.is_none();
        super::with_others(completeness, files.unwrap_or_default())
    } else {
        super::other_languages(completeness, snapshot.others(), subject)
    };
    // A generated subclass is written from a file that declares or names the type or one below it. The
    // question is as open as the most open of its targets, a method's no more than its type.
    let open = targets
        .iter()
        .map(|&hit| {
            let owner = snapshot.decl(hit).and_then(|d| d.parent);
            let around = owner
                .filter(|_| methods.contains(&hit))
                .map_or(Open::View, |decl| {
                    generators::open(snapshot, Hit { decl, ..hit })
                });
            generators::open(snapshot, hit).min(around)
        })
        .max()
        .unwrap_or(Open::View);
    let known = roots.iter().chain(found.keys()).copied();
    // A local class below needs no look at its file: the file names the type above it, which is reached.
    let may_use = written || generators::may_extend(snapshot, open, known);
    let (completeness_now, beside) = generators::account(snapshot, completeness, may_use);
    completeness = completeness_now;
    if hits_missing || files_unknown || accessors_cut {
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
    // Nothing found of what the view does not declare: "none" would be a guess.
    let unknown = targets.is_empty() && exact.is_empty() && possible.is_empty();
    // Nothing found in Java, though something can extend the target: a file of another language may be seen to.
    // Only an empty list is asked about: an agent goes on from a hit, and reads "none" as the end.
    let extensible = roots
        .iter()
        .filter_map(|&hit| snapshot.decl(hit))
        .all(|d| d.kind != DeclKind::Annotation);
    let none = exact.is_empty() && possible.is_empty();
    let elsewhere = if none && resolved && !roots.is_empty() && open == Open::View && extensible {
        let types = TypeNames::new(names.iter().map(|name| (*name, false)));
        let method = methods.first().and_then(|&hit| {
            let f = snapshot.file(hit.file)?;
            Some(f.summary.str(snapshot.decl(hit)?.name))
        });
        let others = snapshot.others();
        // Cut short, the files have shown nothing, as above.
        others
            .extending(subject, &types, method, || deadline.passed())
            .unwrap_or_default()
    } else {
        0
    };
    let missed = match Missed::of(hits_missing, stale) {
        Missed::Nothing if unknown => Missed::NotDeclared,
        Missed::Nothing if elsewhere > 0 => Missed::OtherLanguages(elsewhere),
        missed => missed,
    };
    Listed {
        envelope: Envelope::new(EnvelopeParts {
            target: named,
            exact,
            possible,
            ..parts(pinned, encoding, completeness)
        })
        .not_covering(beside.filter(|_| open == Open::View)),
        missed,
    }
}

/// What a header site of `file` is proved bound to: the resolver's proof, admitted only when it
/// is a declaration of the site's name (the check `admit` makes for a definition), since a chain
/// edge proved to a type of another name would make a wrong `exact`.
///
/// Pinned by: `queries::tests::should_drop_a_header_proof_when_it_names_a_declaration_of_another_name`.
pub(super) fn header_proof(
    rules: &dyn NameResolver,
    lookup: &Lookup<'_>,
    file: u32,
    site: &ReferenceSite,
    syntax: &SiteSyntax,
) -> Option<Edge> {
    super::prove(rules, lookup, file, site, syntax)
        .map(|proof| (proof.hit, lookup.unconfirmed(proof.evidence)))
        .filter(|&(hit, _)| super::names_the_site(lookup, file, site, hit))
}

/// The text `range` of `text` spans, if it lies within it.
fn slice(text: &str, range: ByteRange) -> Option<&str> {
    let at = |o: jfl_domain::ByteOffset| usize::try_from(o.get()).ok();
    text.get(at(range.start())?..at(range.end())?)
}

/// The declarations an outcome lists as candidates of a target not proved, a constructor as its type:
/// at `new T()` the implementations asked for are `T`'s, and no constructor has any.
///
/// Pinned by: `jfl-lang-java`'s `tests/queries.rs::should_list_the_subtypes_when_an_unproved_creation_is_asked_for_implementations`.
fn outcome_types(snapshot: &Snapshot, outcome: &Outcome) -> Vec<Hit> {
    let hits = match outcome {
        Outcome::Exact(hit) => vec![*hit],
        Outcome::Overloads { all, .. } => all.clone(),
        Outcome::Unproved(hits, _) | Outcome::Receiver { hits, .. } => hits.clone(),
        Outcome::Outside | Outcome::Unknown => Vec::new(),
    };
    hits.into_iter()
        .map(|hit| match snapshot.decl(hit) {
            Some(d) if d.kind == DeclKind::Constructor => Hit {
                file: hit.file,
                decl: d.parent.unwrap_or(hit.decl),
            },
            _ => hit,
        })
        .collect()
}

/// A file's resolver and its reading of the file's code: a file of a language with no resolver
/// shows nothing plainly ([`Unplain`]).
///
/// Pinned by: `queries::tests::should_read_nothing_plainly_when_a_file_s_language_has_no_resolver`.
pub(super) fn reading<'r>(
    resolvers: &'r dyn NameResolvers,
    text: &FileText,
) -> (Option<&'r dyn NameResolver>, Box<dyn TypeUses>) {
    let rules = resolvers.resolver(text.language);
    let code = rules.map_or_else(
        || Box::new(Unplain) as Box<dyn TypeUses>,
        |rules| rules.type_uses(&text.text),
    );
    (rules, code)
}

/// The reading of a file whose language has no resolver: nothing is plain, so every use stays a
/// candidate and its file's local classes are unfollowed (`LocalClassesUnfollowed`).
struct Unplain;

impl TypeUses for Unplain {
    fn supertype_clause(&self, _: usize) -> Clause {
        Clause::Unsure
    }

    fn declared_names(&self) -> Option<Vec<ByteRange>> {
        None
    }

    fn opens_brace(&self, _: usize, _: usize) -> bool {
        true
    }
}

/// What every candidate file's proofs share.
struct Job<'a, S, D> {
    snapshot: &'a Snapshot,
    sources: &'a S,
    deadline: &'a D,
    bound: &'a Bound,
    found: &'a BTreeMap<Hit, Found>,
    names: &'a BTreeSet<&'a str>,
}

impl<S: Sources, D: Deadline> Job<'_, S, D> {
    /// Proves, for each found type of one file (`types`), the sites in its own header of each simple
    /// supertype name its clause writes (one parse for all of them), on its `text`; nothing when it was not
    /// read.
    async fn prove(&self, file: u32, text: Option<Arc<FileText>>, types: Vec<Hit>) -> Proved {
        let Self {
            snapshot,
            sources,
            deadline,
            bound,
            found,
            names,
        } = *self;
        let (Some(text), Some(f)) = (text, snapshot.file(file)) else {
            return Proved {
                proofs: Vec::new(),
                cut_proofs: Vec::new(),
            };
        };
        // Each found type's header sites of the simple names its clause writes.
        let mut asked: Vec<(Hit, String, ReferenceSite, ByteRange)> = Vec::new();
        for &hit in &types {
            let (Some(d), Some(entry)) = (snapshot.decl(hit), found.get(&hit)) else {
                continue;
            };
            let simple: BTreeSet<&str> = entry
                .written
                .iter()
                .map(String::as_str)
                .filter(|w| !w.contains('.') && names.contains(w))
                .collect();
            for site in f.summary.references() {
                let name = f.summary.str(site.name);
                if site.shape == RefShape::TypeUse
                    && simple.contains(name)
                    && site.range.start() >= d.name_range.end()
                    && site.range.end() <= d.range.end()
                {
                    asked.push((hit, name.to_owned(), *site, d.name_range));
                }
            }
        }
        let rules: Option<&dyn NameResolver> = bound.resolvers.resolver(text.language);
        let mut proofs = Vec::with_capacity(asked.len());
        // A proof the deadline cut short proves nothing: its type stays `possible`, saying so,
        // and the answer's completeness is unchanged (the references rule).
        let mut cut_proofs: Vec<Hit> = Vec::new();
        if !asked.is_empty() && deadline.passed() {
            cut_proofs.extend(asked.iter().map(|(hit, ..)| *hit));
        } else if !asked.is_empty() {
            let ranges = asked.iter().map(|(_, _, site, _)| site.range).collect();
            let facts = super::facts_of(sources, &f.summary, &text, ranges, deadline).await;
            for ((hit, name, site, header), facts) in asked.into_iter().zip(facts) {
                let syntax = match facts {
                    super::Facts::Read(syntax) => syntax,
                    super::Facts::Late => {
                        cut_proofs.push(hit);
                        continue;
                    }
                };
                // Only a site of the type's own header counts: one in its body (an initializer,
                // a member) is resolved in another scope. With no resolver no site is placed,
                // which proves as little as a header site proved to nothing.
                let in_header = rules
                    .zip(syntax.as_ref())
                    .is_some_and(|(r, s)| r.in_type_header(s, header));
                let proof = match syntax {
                    Some(syntax) if in_header => {
                        let lookup = Lookup::new(snapshot, Some(deadline));
                        let proved =
                            rules.and_then(|r| header_proof(r, &lookup, file, &site, &syntax));
                        if lookup.cut() {
                            cut_proofs.push(hit);
                            None
                        } else {
                            proved
                        }
                    }
                    _ => None,
                };
                // A site of the body proves nothing and withdraws nothing.
                if in_header {
                    proofs.push((hit, name, proof));
                }
            }
        }
        Proved { proofs, cut_proofs }
    }
}
